//! Test tier: integration

use cinder_core::content::loader::load_named_pack;
use cinder_core::engine::campaign::{CampaignCharter, CampaignRequest};
use cinder_core::engine::dialogue::{
    ConversationMemorySummaryRequest, DialogueGenerator, DialogueRequest, MenuIntentDecision,
    MenuIntentRequest,
};
use cinder_core::engine::dungeon::{
    DesignDeskRole, DungeonFloorRequest, GeneratedFloorSpec, WorldFactVisibility,
    fallback_floor_spec, run_design_desk_pipeline,
};
use cinder_core::engine::runtime::CinderRuntime;
use cinder_core::engine::state::WorldState;
use serde_json::json;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

struct Designer {
    charter: Option<CampaignCharter>,
    openings: AtomicUsize,
    floors: Mutex<Vec<DungeonFloorRequest>>,
}

impl Designer {
    fn new(charter: Option<CampaignCharter>) -> Self {
        Self {
            charter,
            openings: AtomicUsize::new(0),
            floors: Mutex::default(),
        }
    }
}

impl DialogueGenerator for Designer {
    fn generate(&self, _: &DialogueRequest) -> Result<String, String> {
        Err("no dialogue in this scenario".into())
    }

    fn clarify_menu_intent(&self, _: &MenuIntentRequest) -> Result<MenuIntentDecision, String> {
        Err("no menu ambiguity in this scenario".into())
    }

    fn summarize_conversation_memory(
        &self,
        _: &ConversationMemorySummaryRequest,
    ) -> Result<String, String> {
        Err("no conversations in this scenario".into())
    }

    fn generate_campaign(&self, request: &CampaignRequest) -> Result<CampaignCharter, String> {
        assert!(
            request
                .surface_places
                .iter()
                .any(|room| room.contains("Hearth"))
        );
        assert!(request.guild_template.contains("Spellblade"));
        self.openings.fetch_add(1, Ordering::SeqCst);
        self.charter.clone().ok_or_else(|| "offline".into())
    }

    fn generate_dungeon_floor(
        &self,
        request: &DungeonFloorRequest,
    ) -> Result<GeneratedFloorSpec, String> {
        self.floors.lock().unwrap().push(request.clone());
        let mut request = request.clone();
        request.generation_config.new_npc_chance_numerator = 1;
        request.generation_config.new_npc_chance_denominator = 1;
        request.generation_config.quest_count_weights = [0, 1, 0];
        request.generation_config.quest_archetype_weights = [
            ("investigate_site", 0),
            ("deliver_parcel", 0),
            ("retrieve_memento", 100),
            ("avenge_foe", 0),
            ("gather_flora", 0),
            ("gather_monster_drop", 0),
        ]
        .into_iter()
        .map(|(kind, weight)| (kind.to_string(), weight))
        .collect();
        let fallback = fallback_floor_spec(&request)?;
        run_design_desk_pipeline(&request, &|role, prompt, _| {
            let response = match role {
                DesignDeskRole::LeadDesigner => json!({
                    "title": fallback.title, "biome": fallback.biome, "summary": fallback.summary,
                    "tactical_plan": fallback.tactical_plan,
                    "chronicle_delta": {
                        "arc_updates": [{"id": "scout_lantern", "title": "Wrong title", "stage": "investigated"}],
                        "fact_updates": [{"id": "campaign_buried_towns", "statement": "Reveal the secret", "visibility": "public"}]
                    }
                }),
                DesignDeskRole::EnvironmentDesigner => {
                    let rooms: Vec<_> = fallback
                        .rooms
                        .iter()
                        .filter(|room| {
                            prompt.contains(&format!("\"slot_id\": \"{}\"", room.slot_id))
                        })
                        .collect();
                    json!({ "rooms": rooms })
                }
                DesignDeskRole::EncounterDesigner => {
                    assert!(prompt.contains("Salt-moths gather"));
                    json!({ "monsters": fallback.monsters, "guardian": fallback.guardian })
                }
                DesignDeskRole::CharacterWriter => {
                    assert!(!prompt.contains("three towns erased"));
                    if request.floor_number == 1 {
                        assert!(prompt.contains("[npc_campaign_nesra] Nesra"));
                        json!({"actor_id":"npc_campaign_nesra","name":"Drifted Name","inspect_text":"An attentive scout.","greeting":"Have you seen a survey lamp?"})
                    } else {
                        assert!(!prompt.contains("[npc_campaign_nesra] Nesra: Guild flood scout"));
                        json!({"actor_id":null,"name":"Jedra","inspect_text":"A new delver.","greeting":"I only just arrived."})
                    }
                }
                DesignDeskRole::QuestDesigner => {
                    assert!(prompt.contains("three towns erased"));
                    assert!(prompt.contains("[scout_lantern] The Scout's Lantern"));
                    if request.floor_number == 1 {
                        json!({"commissions":[{
                            "title":"A Lantern in the Brine", "archetype":"retrieve_memento",
                            "story":"Recover the survey lantern that draws salt-moths.",
                            "target_label":"Survey Lantern", "arc_id":"scout_lantern", "arc_title":"Wrong title"
                        }]})
                    } else {
                        json!({"commissions":[]})
                    }
                }
            };
            Ok(response.to_string())
        })
    }
}

#[test]
fn opening_charter_survives_reload_and_grounds_independent_floor_designers() {
    let pack = load_named_pack("lyra", Some("en")).unwrap();
    let mut drafted = pack.settings.dungeon.as_ref().unwrap().fallback_campaigns[0].clone();
    drafted.opening = "A chartered expedition is missing below the Guild.".into();
    let designer = Arc::new(Designer::new(Some(drafted.clone())));
    let runtime =
        CinderRuntime::new_game_with_dialogue_generator(pack.clone(), designer.clone(), 1).unwrap();
    assert_eq!(designer.openings.load(Ordering::SeqCst), 1);
    assert!(designer.floors.lock().unwrap().is_empty());
    assert_eq!(
        runtime.current_intro_lines().unwrap()[0].text,
        drafted.opening
    );
    let state = runtime.export_state().unwrap();
    assert!(state.generated_world.floors.is_empty());
    assert_eq!(state.generated_world.campaign.as_ref(), Some(&drafted));
    let serialized = serde_json::to_string(&state).unwrap();
    let mut state: WorldState = serde_json::from_str(&serialized).unwrap();
    state.pending_floor_generation = Some(1);
    let mut runtime =
        CinderRuntime::with_dialogue_generator(pack.clone(), state, designer.clone()).unwrap();
    runtime.generate_pending_floor().unwrap();
    assert_eq!(
        runtime.content().actor("npc_campaign_nesra").unwrap().name,
        "Nesra"
    );
    let mut state = runtime.export_state().unwrap();
    assert_eq!(state.generated_world.campaign.as_ref(), Some(&drafted));
    assert_eq!(
        state.generated_world.chronicle.arcs[0].stage,
        "investigated"
    );
    assert_eq!(
        state.generated_world.chronicle.arcs[0].title,
        "The Scout's Lantern"
    );
    assert!(state.generated_world.quests.iter().any(|quest| {
        quest.title == "A Lantern in the Brine"
            && quest.arc_title.as_deref() == Some("The Scout's Lantern")
    }));
    assert!(state.generated_world.chronicle.facts.iter().any(|fact| {
        fact.id == "campaign_buried_towns" && fact.visibility == WorldFactVisibility::GmOnly
    }));
    state.pending_floor_generation = Some(2);
    let mut runtime =
        CinderRuntime::with_dialogue_generator(pack, state, designer.clone()).unwrap();
    runtime.generate_pending_floor().unwrap();
    assert!(runtime.content().actor("npc_jedra").is_some());
    let requests = designer.floors.lock().unwrap();
    assert_eq!(requests.len(), 2);
    assert!(
        requests[1]
            .available_campaign_cast
            .iter()
            .all(|actor| actor.name != "Nesra")
    );
    assert_eq!(designer.openings.load(Ordering::SeqCst), 1);
}

#[test]
fn invalid_or_offline_campaign_uses_seeded_fallback_without_affecting_old_saves() {
    let pack = load_named_pack("lyra", Some("en")).unwrap();
    let old_state = WorldState::new(&pack);
    let mut invalid = pack.settings.dungeon.as_ref().unwrap().fallback_campaigns[0].clone();
    invalid.lore.clear();
    for (seed, draft, title) in [
        (0, None, "The Salt Below"),
        (1, Some(invalid), "The Ashen Orchard"),
    ] {
        let designer = Arc::new(Designer::new(draft));
        let runtime =
            CinderRuntime::new_game_with_dialogue_generator(pack.clone(), designer, seed).unwrap();
        assert_eq!(
            runtime
                .export_state()
                .unwrap()
                .generated_world
                .campaign
                .unwrap()
                .title,
            title
        );
    }
    let designer = Arc::new(Designer::new(None));
    let runtime =
        CinderRuntime::with_dialogue_generator(pack, old_state, designer.clone()).unwrap();
    assert!(
        runtime
            .export_state()
            .unwrap()
            .generated_world
            .campaign
            .is_none()
    );
    assert_eq!(designer.openings.load(Ordering::SeqCst), 0);
}
