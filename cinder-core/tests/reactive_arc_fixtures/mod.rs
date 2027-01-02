use cinder_core::content::loader::load_named_pack;
use cinder_core::content::types::ContentPack;
use cinder_core::engine::campaign::{CampaignCharter, CampaignRequest};
use cinder_core::engine::dialogue::{
    ConversationMemorySummaryRequest, DialogueGenerator, DialogueRequest, MenuIntentDecision,
    MenuIntentRequest,
};
use cinder_core::engine::dungeon::{
    DungeonFloorRequest, GeneratedCommissionSpec, GeneratedFloorSpec, QuestFinaleDraft,
    QuestSiteDraft,
};
use cinder_core::engine::generation::structured::DraftError;
use cinder_core::engine::runtime::CinderRuntime;
use cinder_core::engine::state::TurnOutcome;
use cinder_core::engine::test_fixtures::sample_dungeon_floor;
use serde_json::json;
use std::sync::{Arc, Mutex};

pub(super) fn load_lyra_pack() -> ContentPack {
    load_named_pack("lyra", Some("en")).expect("load lyra pack")
}

pub(super) fn sample_campaign_charter() -> CampaignCharter {
    let kinds = [
        "people",
        "deity",
        "faith",
        "realm",
        "organization",
        "history",
        "dungeon",
        "creature",
        "dungeon",
    ];
    let cast = ["Arven", "Dirin", "Mireth"].map(|name| {
        json!({
            "id": name.to_lowercase(), "name": name, "role": "Surveyor",
            "goal": "Trace the old roads", "connection": "Mapped the outer halls",
        })
    });
    let arcs = [
        (
            "arc_personal",
            "The Missing Surveyor",
            "Arven's lantern vanished near the floodgate.",
        ),
        (
            "arc_faction",
            "Guild Ledger Dispute",
            "Two merchants contest an older supply charter.",
        ),
        (
            "arc_mystery",
            "The Bell Foundry",
            "Subterranean bells echo whenever floodwater rises.",
        ),
    ]
    .map(|(id, title, premise)| json!({"id": id, "title": title, "premise": premise}));
    serde_json::from_value(json!({
        "title": "Roads Below",
        "opening": "The Guild has returned with a fragment of a map.",
        "lore": kinds.iter().enumerate().map(|(n, kind)| json!({
            "id": format!("source_{n}"), "kind": kind,
            "statement": if n == 8 { "An abandoned bell foundry signaled changes in floodwater." } else { "The lower roads used to bear survey marks." },
            "topics": [if n == 8 { "bell foundry" } else { "lower roads" }],
            "visibility": if n == 8 { "gm_only" } else { "public" },
        })).collect::<Vec<_>>(),
        "cast": cast,
        "arcs": arcs,
    }))
    .unwrap()
}

pub(super) enum Scenario {
    HiddenChamber,
    Rescue,
    WarningDelivery,
}

pub(super) struct ReactiveDialogue {
    pub(super) scenario: Scenario,
    pub(super) seen_requests: Mutex<Vec<DungeonFloorRequest>>,
    pub(super) seen_dialogue: Mutex<Vec<String>>,
}

impl ReactiveDialogue {
    pub(super) fn new(scenario: Scenario) -> Self {
        Self {
            scenario,
            seen_requests: Mutex::new(Vec::new()),
            seen_dialogue: Mutex::new(Vec::new()),
        }
    }
}

impl DialogueGenerator for ReactiveDialogue {
    fn generate(&self, request: &DialogueRequest) -> Result<String, String> {
        self.seen_dialogue
            .lock()
            .unwrap()
            .push(format!("{request:?}"));
        Ok("Thank you—I will alert the Guild at once.".into())
    }

    fn clarify_menu_intent(&self, _: &MenuIntentRequest) -> Result<MenuIntentDecision, String> {
        Err("unused".into())
    }

    fn summarize_conversation_memory(
        &self,
        _: &ConversationMemorySummaryRequest,
    ) -> Result<String, String> {
        Ok(String::new())
    }

    fn generate_campaign(
        &self,
        _: &CampaignRequest,
        _: Option<&str>,
    ) -> Result<CampaignCharter, DraftError> {
        Ok(sample_campaign_charter())
    }

    fn generate_dungeon_floor(
        &self,
        request: &DungeonFloorRequest,
    ) -> Result<GeneratedFloorSpec, String> {
        self.seen_requests.lock().unwrap().push(request.clone());
        let mut floor = sample_dungeon_floor(request);
        floor.next_floor_commissions.clear();
        match self.scenario {
            Scenario::HiddenChamber => build_hidden_chamber_floor(request, &mut floor),
            Scenario::Rescue => build_rescue_floor(request, &mut floor),
            Scenario::WarningDelivery => build_warning_floor(request, &mut floor),
        }
        Ok(floor)
    }
}

fn build_hidden_chamber_floor(request: &DungeonFloorRequest, floor: &mut GeneratedFloorSpec) {
    match request.floor_number {
        1 => floor.next_floor_commissions.push(GeneratedCommissionSpec {
            archetype: "investigate_site".into(),
            title: "Floodgate Brass Marks".into(),
            patron_name: "Elda".into(),
            story: "Survey plates on Floor 1 carry numbers from the vanished foundry.".into(),
            arc_id: "arc_mystery".into(),
            arc_title: "The Bell Foundry".into(),
            arc_stage: "investigated".into(),
            sites: vec![QuestSiteDraft {
                label: "Brass Survey Plate".into(),
                inspect_text: "Stamped numerals line the damp masonry.".into(),
                clue: "The numerals point toward a sealed bell vault below.".into(),
            }],
            lore_fact_id: "foundry_plates".into(),
            lore_statement: "Brass survey plates map an old floodgate beneath the Labyrinth."
                .into(),
            ..Default::default()
        }),
        2 => floor.next_floor_commissions.push(GeneratedCommissionSpec {
            archetype: "retrieve_memento".into(),
            title: "Forgotten Satchel".into(),
            patron_name: "Elda".into(),
            story: "A scouting satchel lies forgotten on Floor 2.".into(),
            target_label: "Torn Field Book".into(),
            target_description: "Water-stained field notes.".into(),
            location_label: "Shattered Crate".into(),
            location_inspect: "Splintered timber along the wall.".into(),
            ..Default::default()
        }),
        3 => {
            let prev_id = request
                .existing_quests
                .iter()
                .find(|q| q.arc_id.as_deref() == Some("arc_mystery"))
                .map(|q| q.quest_id.clone())
                .unwrap_or_default();
            floor.next_floor_commissions.push(GeneratedCommissionSpec {
                archetype: "investigate_site".into(),
                title: "The Foundry Threshold".into(),
                patron_name: "Elda".into(),
                story: "A bronze sluice arch seals the drowned foundry chamber.".into(),
                arc_id: "arc_mystery".into(),
                arc_title: "The Bell Foundry".into(),
                arc_stage: "resolved".into(),
                follows_quest_id: prev_id,
                sites: vec![QuestSiteDraft {
                    label: "Sluice Archway".into(),
                    inspect_text: "Counterweights hang beside an engraved wheel.".into(),
                    clue: "Matching the survey plate numerals releases the counterweight.".into(),
                }],
                lore_fact_id: "foundry_unsealed".into(),
                lore_statement: "The bell foundry chamber stood dry behind the sluice.".into(),
                finale: Some(QuestFinaleDraft {
                    kind: "unlock_chamber".into(),
                    room_title: "Drowned Bell Chamber".into(),
                    room_description: "Bronze bells hang above a silent basin of clear water."
                        .into(),
                    anticipation: "Counterweights groan as the masonry parts.".into(),
                    revelation:
                        "The foundry rang to warn delvers before the lower shafts flooded.".into(),
                    artifact: Some(
                        serde_json::from_value(json!({
                            "name": "Foundry Tuning Seal",
                            "description": "A resonant bronze chime cast for flood wardens.",
                            "template": "accessory"
                        }))
                        .unwrap(),
                    ),
                    resolution_summary:
                        "Unsealed the Drowned Bell Chamber and uncovered the foundry's warning system."
                            .into(),
                    ..Default::default()
                }),
                ..Default::default()
            });
        }
        _ => {}
    }
}

fn build_rescue_floor(request: &DungeonFloorRequest, floor: &mut GeneratedFloorSpec) {
    if request.floor_number != 1 {
        return;
    }
    let profile = request
        .rescue_profiles
        .first()
        .cloned()
        .unwrap_or_else(|| "delver_spellblade".into());
    floor.next_floor_commissions.push(GeneratedCommissionSpec {
        archetype: "revive_delver".into(),
        title: "Bring Arven Home".into(),
        patron_name: "Elda".into(),
        story: "Arven never returned from mapping Floor 1.".into(),
        arc_id: "arc_personal".into(),
        arc_title: "The Missing Surveyor".into(),
        arc_stage: "resolved".into(),
        target_label: "Neral".into(),
        lore_fact_id: "neral_account".into(),
        lore_statement: "Neral confirmed a hidden service stair below Floor 1.".into(),
        rescue: Some(
            serde_json::from_value(json!({
                "appearance": "A wiry scout clutching a cracked lantern.",
                "background": "Followed the surveyor plates down Floor 1 alone.",
                "persona": "Plainspoken and brisk.",
                "profile_id": profile,
                "recruitment_line": "I owe you my breath—point the way.",
                "revival_speech": "The floodgate jammed behind me, but a service stair runs beneath it."
            }))
            .unwrap(),
        ),
        finale: Some(QuestFinaleDraft {
            kind: "resolution".into(),
            scene: "The Sanctum falls quiet as Neral sketches the service stair for your next descent."
                .into(),
            resolution_summary: "Revived Neral at the Sanctum and learned of the service stair."
                .into(),
            ..Default::default()
        }),
        ..Default::default()
    });
}

fn build_warning_floor(request: &DungeonFloorRequest, floor: &mut GeneratedFloorSpec) {
    if request.floor_number != 1 {
        return;
    }
    floor.npc.name = "Kestrel".into();
    floor.npc.actor_id = None;
    let resident_id = request
        .surface_residents
        .first()
        .map(|r| r.actor_id.clone())
        .unwrap_or_default();
    floor.next_floor_commissions.push(GeneratedCommissionSpec {
        archetype: "deliver_parcel".into(),
        title: "Seal Warning Dispatch".into(),
        patron_name: "Elda".into(),
        story: "Kestrel wrote an urgent warning about rising brine.".into(),
        arc_id: "arc_faction".into(),
        arc_title: "Guild Ledger Dispute".into(),
        arc_stage: "resolved".into(),
        parcel_label: "Brine Warning Ledger".into(),
        parcel_description: "A wax-sealed sheet warning of corroded sluices.".into(),
        recipient_name: "Kestrel".into(),
        delivery_destination_actor_id: resident_id,
        delivery_note: "Tell the Guild the lower sluices are failing.".into(),
        lore_fact_id: "brine_warning".into(),
        lore_statement: "Corroded sluice pins threaten every supply caravan below Floor 2.".into(),
        finale: Some(QuestFinaleDraft {
            kind: "resolution".into(),
            scene: "The Guild seals the ledger and flags the lower supply routes.".into(),
            resolution_summary: "Delivered Kestrel's brine warning to the surface Guild.".into(),
            ..Default::default()
        }),
        ..Default::default()
    });
}

pub(super) fn descend(runtime: &mut CinderRuntime, dialogue: &Arc<ReactiveDialogue>, floor: u32) {
    let mut state = runtime.export_state().unwrap();
    state.pending_floor_generation = Some(floor);
    *runtime =
        CinderRuntime::with_dialogue_generator(runtime.content().clone(), state, dialogue.clone())
            .unwrap();
    runtime.generate_pending_floor().unwrap();
}

pub(super) fn interact_feature(
    runtime: &mut CinderRuntime,
    dialogue: &Arc<ReactiveDialogue>,
    floor: u32,
    feature_id: &str,
) -> TurnOutcome {
    let room_id = runtime
        .export_state()
        .unwrap()
        .generated_world
        .floors
        .get(&floor)
        .unwrap()
        .rooms
        .iter()
        .find(|room| room.features.iter().any(|f| f.id == feature_id))
        .unwrap()
        .id
        .clone();
    let label = runtime
        .content()
        .room(&room_id)
        .unwrap()
        .features
        .iter()
        .find(|f| f.id == feature_id)
        .unwrap()
        .interactions[0]
        .label
        .clone();
    let mut state = runtime.export_state().unwrap();
    state.current_room_id = room_id;
    *runtime =
        CinderRuntime::with_dialogue_generator(runtime.content().clone(), state, dialogue.clone())
            .unwrap();
    runtime.run_turn(&label).unwrap()
}
