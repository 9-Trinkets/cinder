//! Lead Designer creative direction types, specialist role catalog, and Stage 3 gating.

use super::cast_context::KnownDungeonNpc;
use super::design_desk::FloorPitchSpec;
use super::generation_rolls::roll_introduce_new_npc;
use super::profile_catalog::ActorProfileBrief;
use super::spec::{DungeonFloorRequest, GeneratedNpcFlavor};
use crate::content::types::ActorCapability;
use serde::{Deserialize, Serialize};

/// Specialist roles collaborating in the Design Desk pipeline.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DesignDeskRole {
    LeadDesigner,
    EnvironmentDesigner,
    EncounterDesigner,
    CharacterWriter,
    QuestDesigner,
}

impl DesignDeskRole {
    pub const ALL: [Self; 5] = [
        Self::LeadDesigner,
        Self::EnvironmentDesigner,
        Self::EncounterDesigner,
        Self::CharacterWriter,
        Self::QuestDesigner,
    ];

    pub const fn role_name(self) -> &'static str {
        match self {
            Self::LeadDesigner => "dungeon_lead_designer",
            Self::EnvironmentDesigner => "dungeon_environment_designer",
            Self::EncounterDesigner => "dungeon_encounter_designer",
            Self::CharacterWriter => "dungeon_character_writer",
            Self::QuestDesigner => "dungeon_quest_designer",
        }
    }

    pub const fn label(self) -> &'static str {
        match self {
            Self::LeadDesigner => "lead designer",
            Self::EnvironmentDesigner => "environment designer",
            Self::EncounterDesigner => "encounter designer",
            Self::CharacterWriter => "character writer",
            Self::QuestDesigner => "quest storyteller",
        }
    }

    pub const fn system_prompt(self) -> &'static str {
        match self {
            Self::LeadDesigner => super::design_desk_prompts::LEAD_DESIGNER_SYSTEM_PROMPT,
            Self::EnvironmentDesigner => {
                super::design_desk_prompts::ENVIRONMENT_DESIGNER_SYSTEM_PROMPT
            }
            Self::EncounterDesigner => super::design_desk_prompts::ENCOUNTER_DESIGNER_SYSTEM_PROMPT,
            Self::CharacterWriter => super::design_desk_prompts::CHARACTER_WRITER_SYSTEM_PROMPT,
            Self::QuestDesigner => super::quest_storyteller::STORYTELLER_SYSTEM_PROMPT,
        }
    }
}

/// Movement action chosen by the GM for an existing non-party dungeon NPC
/// when a new floor is generated.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum NpcFloorAction {
    Stay,
    Descend,
    Leave,
}

/// One GM lifecycle decision for an existing non-party, living dungeon NPC.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct NpcMovementDecision {
    pub actor_id: String,
    pub action: NpcFloorAction,
    #[serde(default)]
    pub reason: String,
}

/// Compact summary of any NPC who will inhabit the newly generated floor
/// (either freshly introduced or descending from `floor_number - 1`), passed
/// to Stage 4 Storyteller so `deliver_parcel` and story hooks see all floor NPCs.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FloorNpcBrief {
    pub name: String,
    pub title: Option<String>,
    pub inspect_text: String,
    pub notes: Vec<String>,
}

impl FloorNpcBrief {
    pub fn from_generated(npc: &GeneratedNpcFlavor) -> Option<Self> {
        let name = npc.name.trim();
        if name.is_empty() {
            return None;
        }
        Some(Self {
            name: name.to_string(),
            title: npc.title.clone(),
            inspect_text: npc.inspect_text.clone(),
            notes: npc.persona_notes.clone(),
        })
    }

    pub fn from_descending(npc: &KnownDungeonNpc, reason: &str) -> Self {
        let mut notes = Vec::new();
        if !reason.trim().is_empty() {
            notes.push(reason.trim().to_string());
        }
        Self {
            name: npc.name.clone(),
            title: npc.title.clone(),
            inspect_text: npc.summary.clone(),
            notes,
        }
    }
}

/// Creative direction from Stage 1 (`LeadDesigner`) guiding the optional fresh
/// floor NPC when the engine's new-NPC roll succeeds.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct CharacterDirectionBrief {
    #[serde(default)]
    pub include_npc: bool,
    #[serde(default)]
    pub guidance: String,
}

/// Optional reactive story thread spotlight selected by Stage 1 (`LeadDesigner`)
/// so Stages 2–4 weave the floor's rooms, encounters, NPCs, and quests around
/// one living Chronicle thread.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct FloorStoryFocus {
    #[serde(
        default,
        deserialize_with = "super::quests_spec::deserialize_null_default"
    )]
    pub arc_id: String,
    #[serde(
        default,
        deserialize_with = "super::quests_spec::deserialize_null_default"
    )]
    pub beat_goal: String,
    #[serde(default)]
    pub is_climax: bool,
}

impl FloorStoryFocus {
    pub fn is_active(&self) -> bool {
        !self.arc_id.trim().is_empty() && !self.beat_goal.trim().is_empty()
    }
}

pub(super) fn should_introduce_new_npc(request: &DungeonFloorRequest) -> bool {
    if request
        .quest_obligations
        .iter()
        .any(|ob| ob.archetype == "deliver_parcel")
    {
        return true;
    }
    roll_introduce_new_npc(&request.generation_config, request.roll_seed)
}

pub(super) fn descending_npcs_for_floor<'a>(
    request: &'a DungeonFloorRequest,
    decisions: &'a [NpcMovementDecision],
) -> Vec<(&'a KnownDungeonNpc, &'a str)> {
    request
        .known_npcs
        .iter()
        .filter_map(|npc| {
            let decision = decisions
                .iter()
                .find(|d| d.actor_id == npc.actor_id && d.action == NpcFloorAction::Descend)?;
            (npc.last_floor.saturating_add(1) == request.floor_number)
                .then_some((npc, decision.reason.as_str()))
        })
        .collect()
}

pub(super) fn eligible_npc_profiles(request: &DungeonFloorRequest) -> Vec<&ActorProfileBrief> {
    request
        .actor_profiles
        .iter()
        .filter(|profile| {
            profile.combat_role.is_none()
                && profile.capabilities.iter().any(|capability| {
                    matches!(
                        capability,
                        ActorCapability::DungeonDelver | ActorCapability::Merchant
                    )
                })
        })
        .collect()
}

pub(super) fn should_run_character_writer(
    request: &DungeonFloorRequest,
    _pitch: &FloorPitchSpec,
    introduce_new_npc: bool,
) -> bool {
    if introduce_new_npc {
        return true;
    }
    request
        .quest_obligations
        .iter()
        .any(|ob| ob.archetype == "deliver_parcel")
}

pub(super) fn parse_npc_flavor(
    request: &DungeonFloorRequest,
    raw: &str,
) -> Result<GeneratedNpcFlavor, String> {
    let slice = super::spec::extract_json_object(raw, "character writer")?;
    #[derive(Deserialize)]
    struct WrappedNpc {
        npc: GeneratedNpcFlavor,
    }
    let npc = serde_json::from_str::<GeneratedNpcFlavor>(slice)
        .or_else(|_| serde_json::from_str::<WrappedNpc>(slice).map(|w| w.npc))
        .map_err(|e| format!("invalid NPC JSON: {e}"))?;
    if npc.name.trim().is_empty() {
        return Err("character writer must include a non-empty NPC name".to_string());
    }
    resolve_campaign_debut(request, npc)
}

fn resolve_campaign_debut(
    request: &DungeonFloorRequest,
    mut npc: GeneratedNpcFlavor,
) -> Result<GeneratedNpcFlavor, String> {
    if let Some(id) = npc.actor_id.as_deref().map(str::trim)
        && id.starts_with("npc_campaign_")
    {
        let actor = request
            .available_campaign_cast
            .iter()
            .find(|actor| actor.actor_id() == id)
            .ok_or("character writer selected an unavailable campaign character")?;
        npc.actor_id = Some(actor.actor_id());
        npc.name = actor.name.clone();
        npc.persona_notes.insert(
            0,
            format!(
                "Established role: {}. Goal: {}. Connection: {}.",
                actor.role, actor.goal, actor.connection
            ),
        );
    } else if request
        .available_campaign_cast
        .iter()
        .any(|actor| same_name(&actor.name, &npc.name))
    {
        return Err("character writer must use the exact id to debut a campaign character".into());
    } else if request.known_npcs.iter().any(|actor| {
        actor.actor_id.starts_with("npc_campaign_") && same_name(&actor.name, &npc.name)
    }) {
        return Err("character writer cannot debut a campaign character already in play".into());
    }
    Ok(npc)
}

fn same_name(first: &str, second: &str) -> bool {
    first.trim().to_lowercase() == second.trim().to_lowercase()
}

pub(super) fn sanitize_protected_npc(
    request: &DungeonFloorRequest,
    npc: GeneratedNpcFlavor,
) -> GeneratedNpcFlavor {
    let trimmed_name = npc.name.trim();
    if trimmed_name.is_empty() {
        return npc;
    }
    let given_name = trimmed_name
        .split(',')
        .next()
        .unwrap_or(trimmed_name)
        .trim();
    let slug = format!(
        "npc_{}",
        given_name
            .to_ascii_lowercase()
            .chars()
            .map(|c| if c.is_ascii_alphanumeric() { c } else { '_' })
            .collect::<String>()
            .trim_matches('_')
    );
    let requested_id = npc
        .actor_id
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty());
    let matches_protected = request
        .protected_actor_ids
        .iter()
        .any(|id| requested_id.is_some_and(|req_id| req_id == id) || id == &slug)
        || request.party_companions.iter().any(|comp| {
            requested_id.is_some_and(|req_id| req_id == comp.actor_id)
                || comp.actor_id == slug
                || comp.name.eq_ignore_ascii_case(given_name)
        });
    if matches_protected {
        eprintln!(
            "[cinder] floor {} character writer tried to spawn protected companion/fallen actor {:?} (actor_id={:?}); dropping floor NPC before storyteller",
            request.floor_number, npc.name, npc.actor_id
        );
        return GeneratedNpcFlavor::default();
    }
    npc
}

pub(super) fn log_design_desk_outcome(
    floor_number: u32,
    introduce_new_npc: bool,
    assigned_npc_profile: Option<&str>,
    assigned_archetypes: &[String],
    npc: &GeneratedNpcFlavor,
    draft: &super::quest_storyteller::StorytellerQuestDraft,
) {
    let titles: Vec<&str> = draft.commissions.iter().map(|c| c.title.as_str()).collect();
    eprintln!(
        "[cinder] floor {floor_number} rolls: new_npc={introduce_new_npc} (profile={assigned_npc_profile:?}), archetypes={assigned_archetypes:?} | spawned_npc={}, commissions={titles:?}, notes={:?}",
        !npc.name.trim().is_empty(),
        draft.storyteller_notes.trim(),
    );
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::dungeon::cast_context::PartyCompanionBrief;
    use crate::engine::dungeon::design_desk::FloorEncounterSpec;
    use crate::engine::dungeon::quest_storyteller::{
        SurfaceResidentBrief, build_storyteller_prompt,
    };
    use crate::engine::dungeon::skeleton::build_floor_skeleton;
    use crate::engine::test_fixtures::minimal_dungeon_floor;

    #[test]
    fn stage_context_budgets_isolate_surface_to_storyteller_and_drop_protected_companions() {
        let skeleton = build_floor_skeleton(2, 17);
        let request = DungeonFloorRequest::from_skeleton(&skeleton, 2, "en", "Lyra", vec![])
            .with_surface_context(
                vec![
                    "Adventurers' Guild Hall".to_string(),
                    "The Provisioner's Exchange".to_string(),
                ],
                vec![SurfaceResidentBrief {
                    actor_id: "maren".to_string(),
                    name: "Maren".to_string(),
                    room_title: "The Provisioner's Exchange".to_string(),
                    bio: "Guild Provisioner running the Provisioner's Exchange.".to_string(),
                }],
            )
            .with_party_context(
                vec![PartyCompanionBrief {
                    actor_id: "npc_kaelen".to_string(),
                    name: "Kaelen".to_string(),
                    title: Some("the Cartographer".to_string()),
                    profiles: vec!["delver_vanguard".to_string()],
                }],
                vec!["npc_kaelen".to_string()],
            );

        let lead = super::super::design_desk_prompts::build_lead_pitch_prompt(&request, true, None);
        assert!(!lead.contains("Provisioner's Exchange") && !lead.contains("World: Lyra"));
        assert!(
            !lead.contains("reuse recurring cast") && lead.contains("Current Party Companions")
        );

        let fb = minimal_dungeon_floor(&request);
        let pitch = FloorPitchSpec {
            title: fb.title,
            biome: fb.biome,
            summary: fb.summary,
            tactical_plan: fb.tactical_plan,
            chronicle_delta: fb.chronicle_delta,
            character_direction: None,
            story_focus: None,
            npc_movements: Vec::new(),
        };
        let enc = FloorEncounterSpec {
            monsters: fb.monsters,
            guardian: fb.guardian,
            quest_quarries: Vec::new(),
        };
        let char_prompt = super::super::design_desk_prompts::build_character_writer_prompt(
            &request,
            &pitch,
            &fb.rooms,
            &enc,
            &[],
            None,
        );
        assert!(!char_prompt.contains("Provisioner's Exchange"));
        assert!(char_prompt.contains("Current Party Companions"));
        assert!(!char_prompt.contains("Other Known Characters:"));

        let mut bad_npc = fb.npc.clone();
        bad_npc.actor_id = Some("npc_kaelen".to_string());
        bad_npc.name = "Kaelen".to_string();
        let sanitized = sanitize_protected_npc(&request, bad_npc);
        assert!(sanitized.name.is_empty());

        let floor_npcs: Vec<FloorNpcBrief> = FloorNpcBrief::from_generated(&sanitized)
            .into_iter()
            .collect();
        let story = build_storyteller_prompt(
            &request,
            &pitch,
            &fb.rooms,
            &enc,
            &floor_npcs,
            &["avenge_foe".to_string()],
        );
        assert!(
            story.contains("Adventurers' Guild Hall")
                && story.contains("[maren] Maren at The Provisioner's Exchange")
        );
        assert!(story.contains("None (solitary floor)") && !story.contains("deliver_parcel"));
        assert!(story.contains("avenge_foe") && !story.contains("investigate_site"));
    }

    #[test]
    fn storyteller_parser_accepts_null_unused_fields_and_aligns_archetype() {
        let raw = r#"{
            "storyteller_notes": null,
            "commissions": [{
                "archetype": "gather_monster_drops",
                "title": "Ashen Talons",
                "patron_name": null,
                "story": "Hunters seek talons from the prowlers below.",
                "follows_quest_id": null,
                "arc_title": null,
                "target_label": "Ashen Talon",
                "target_description": "A brittle scorched claw.",
                "location_label": null,
                "location_inspect": null,
                "discovery_note": null,
                "quarry_name": null,
                "quarry_inspect": null,
                "sites": null,
                "sender_name": null,
                "sender_role_hint": null,
                "delivery_note": null,
                "required_count": null,
                "lore_fact_id": null,
                "lore_topics": null,
                "lore_statement": null
            }]
        }"#;
        let mut draft = crate::engine::dungeon::quest_storyteller::parse_storyteller_response(raw)
            .expect("null unused fields must parse cleanly");
        crate::engine::dungeon::quest_storyteller::align_storyteller_archetypes(
            &mut draft,
            &["gather_monster_drop".to_string()],
            false,
        );
        assert_eq!(draft.commissions.len(), 1);
        assert_eq!(draft.commissions[0].archetype, "gather_monster_drop");
        let pack = crate::content::loader::load_named_pack("lyra", None).expect("lyra");
        let quest = crate::engine::dungeon::commission_from_spec(&draft.commissions[0], 3, &pack)
            .expect("commission builds with fallback patron");
        assert_eq!(quest.patron_name, "The Guild");
    }
}
