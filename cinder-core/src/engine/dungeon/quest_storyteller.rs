//! Stage 4 Storyteller (`dungeon_quest_designer`): authors the assigned
//! commissions against the completed floor and campaign chronicle.

use super::chronicle_grounding::format_chronicle_section;
use super::design_desk::{FloorEncounterSpec, FloorPitchSpec};
use super::design_desk_direction::FloorNpcBrief;
use super::design_desk_prompts::{format_surface_residents, format_surface_setting};
use super::quests::{
    GeneratedCommissionSpec, QuestObjective, QuestStatus, commission_from_spec_with_history,
};
use super::quests_spec::deserialize_null_default;
use super::spec::{DungeonFloorRequest, GeneratedRoomFlavor, extract_json_object};
use crate::content::types::{ActorCapability, ContentPack};
use crate::engine::state::WorldState;
use serde::{Deserialize, Serialize};

pub const MAX_COMMISSIONS_PER_CHAPTER: usize = 2;

/// Short narrative summary of an authored surface NPC currently living in the
/// pack's surface town (dynamically discovered from `ContentPack`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SurfaceResidentBrief {
    pub actor_id: String,
    pub name: String,
    #[serde(default)]
    pub room_title: String,
    #[serde(default)]
    pub bio: String,
}

/// Output of the Stage 4 Storyteller: brief narrative reflection + 0..=2 quests.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct StorytellerQuestDraft {
    #[serde(default)]
    pub storyteller_notes: String,
    #[serde(default)]
    pub commissions: Vec<GeneratedCommissionSpec>,
}

pub(super) const STORYTELLER_SYSTEM_PROMPT: &str = "\
You are the Storyteller and Quest Writer for an atmospheric fantasy dungeon-crawler RPG.
Each dungeon floor is a new chapter in an unfolding world. You are given the Guild, its people,
the campaign chronicle, recent conversations, past quests, the newly created floor, and the exact
quest archetype(s) rolled for this chapter.
Match each assigned archetype in order. Use campaign dungeon lore and active arc ids/titles when
they fit, but make objectives playable with this floor's actual room features, creatures, and cast.
Reveal GM-only lore only as an earned discovery. Preserve continuity with completed quest chapters.
Treat completed outcomes as settled facts: advance their consequences or reveal a new objective,
never ask the player to recover the same object or imply the original task remains undone.
Draw patrons naturally from the real people at the Guild, recurring dungeon characters, or
occasionally a new figure when the story genuinely calls for one.
Keep all prose literary and grounded in the living world: never mention game numbers or mechanical
jargon (HP, MP, damage, level, EXP, Gold), write names in natural Title Case (never snake_case),
and refer to the guild simply as \"the Guild\" or \"the Adventurers' Guild\".
Respond ONLY with a single valid JSON object matching the exact schema requested.";

/// Dynamically collects all verbal, non-hostile authored surface actors from
/// `ContentPack` (excluding player and generated dungeon actors/rooms).
pub fn collect_surface_residents(
    content: &ContentPack,
    state: &WorldState,
) -> Vec<SurfaceResidentBrief> {
    content
        .actors
        .iter()
        .filter(|actor| {
            !content.is_player_actor(&actor.id)
                && !actor.attackable
                && !actor.has_capability(ActorCapability::Nonverbal)
                && !actor.has_capability(ActorCapability::DungeonDelver)
                && !is_generated_actor(state, &actor.id)
                && !actor.room_id.is_empty()
                && content.room(&actor.room_id).is_some()
                && !is_generated_room(state, &actor.room_id)
        })
        .map(|actor| {
            let bio = actor
                .prompt_context
                .character_notes
                .iter()
                .map(|s| s.trim())
                .find(|s| {
                    !s.is_empty()
                        && !s.starts_with("You ")
                        && !s.starts_with("Always ")
                        && !s.starts_with("Never ")
                })
                .unwrap_or_else(|| actor.inspect_text.trim())
                .to_string();
            SurfaceResidentBrief {
                actor_id: actor.id.clone(),
                name: actor.name.clone(),
                room_title: content
                    .room(&actor.room_id)
                    .map_or_else(String::new, |room| room.title.clone()),
                bio,
            }
        })
        .collect()
}

/// Builds the Stage 4 Storyteller prompt for Floor `F`, instructing the writer
/// to author exactly `assigned_archetypes.len()` quest(s) matching the rolled
/// archetypes in order.
pub fn build_storyteller_prompt(
    request: &DungeonFloorRequest,
    pitch: &FloorPitchSpec,
    rooms: &[GeneratedRoomFlavor],
    encounters: &FloorEncounterSpec,
    floor_npcs: &[FloorNpcBrief],
    assigned_archetypes: &[String],
) -> String {
    let setting_line = format_surface_setting(request);
    let residents_section = format_surface_residents(&request.surface_residents);
    let chronicle_section = format_chronicle_section(request);
    let (open_section, completed_section) = format_quest_board_sections(request);
    let notable_features = rooms
        .iter()
        .filter(|r| !r.landmark_name.trim().is_empty())
        .take(4)
        .map(|r| format!("{} ({})", r.title, r.landmark_name))
        .collect::<Vec<_>>();
    let creatures = encounters
        .monsters
        .iter()
        .map(|m| m.name.as_str())
        .collect::<Vec<_>>();
    let npc_summary = format_floor_npcs_summary(floor_npcs);
    let primitive_specs =
        format_assigned_primitives(request.floor_number, floor_npcs, assigned_archetypes);
    let archetype_list = assigned_archetypes.join(", ");
    let archetype_enum = assigned_archetypes.join("|");
    let count = assigned_archetypes.len();
    let planned_brief = request
        .planned_arc_beat
        .as_ref()
        .map_or_else(String::new, |beat| format!("{}\n", beat.floor_brief()));

    format!(
        "{setting_line}\n\
People at the Guild:\n{residents_section}\n\n\
Current Chapter (Floor {floor} — {floor_title}, {biome}):\n\
- Summary: {summary}\n\
- Notable room features (context only): {notable_features}\n\
- Creatures: {creatures}\n\
- Guardian: {guardian}\n\
- Floor Character(s): {npc_summary}\n\n\
Campaign Chronicle & Player Conversations:\n{chronicle_section}\n\n\
Currently Active Quests:\n{open_section}\n\n\
Completed Quests (available to continue into a next chapter if a story naturally calls for it):\n{completed_section}\n\n\
Assigned Quest Slot(s) for Floor {floor} (author EXACTLY {count} quest(s) using these exact archetypes in order: [{archetype_list}]):\n\
{primitive_specs}\n{planned_brief}\n\
Locale: {locale}\n\
If continuing a completed quest above, set follows_quest_id to its id and arc_title to the shared story arc title (keeping its existing arc title if it already has one). For a standalone quest, leave follows_quest_id and arc_title empty.\n\n\
Return ONLY a valid JSON object matching this schema:\n\
{{\n\
  \"storyteller_notes\": \"1-2 sentences reflecting on how these quest(s) connect to Floor {floor} and open threads\",\n\
  \"commissions\": [\n\
    {{\n\
      \"archetype\": \"{archetype_enum}\",\n\
      \"title\": \"Short evocative title\",\n\
      \"patron_name\": \"Name of Guild figure, recurring character, or concise patron\",\n\
      \"story\": \"2-3 sentences grounded in the living world\",\n\
      \"follows_quest_id\": \"\",\n\
      \"arc_title\": \"\",\n\
      \"target_label\": \"\",\n\
      \"target_description\": \"\",\n\
      \"memento_equipment\": null,\n\
      \"parcel_label\": \"\",\n\
      \"parcel_description\": \"\",\n\
      \"delivery_destination_actor_id\": \"\",\n\
      \"location_label\": \"\",\n\
      \"location_inspect\": \"\",\n\
      \"discovery_note\": \"\",\n\
      \"quarry_name\": \"\",\n\
      \"quarry_inspect\": \"\",\n\
      \"sites\": [],\n\
      \"sender_name\": \"\",\n\
      \"sender_role_hint\": \"\",\n\
      \"delivery_note\": \"\",\n\
      \"required_count\": 0,\n\
      \"lore_fact_id\": \"stable_snake_case_id\",\n\
      \"lore_topics\": [\"topic 1\", \"topic 2\"],\n\
      \"lore_statement\": \"One durable world-lore sentence revealed upon completion.\"\n\
    }}\n\
  ]\n\
}}",
        floor = request.floor_number,
        floor_title = pitch.title,
        biome = pitch.biome,
        summary = pitch.summary,
        notable_features = if notable_features.is_empty() {
            "none".to_string()
        } else {
            notable_features.join(", ")
        },
        creatures = if creatures.is_empty() {
            "none".to_string()
        } else {
            creatures.join(", ")
        },
        guardian = encounters.guardian.name,
        locale = request.locale,
    )
}

fn format_floor_npcs_summary(floor_npcs: &[FloorNpcBrief]) -> String {
    if floor_npcs.is_empty() {
        return "None (solitary floor)".to_string();
    }
    floor_npcs
        .iter()
        .map(|npc| {
            let display = match npc
                .title
                .as_deref()
                .map(str::trim)
                .filter(|t| !t.is_empty())
            {
                Some(title) => format!("{}, {}", npc.name, title),
                None => npc.name.clone(),
            };
            if npc.notes.is_empty() {
                format!("{display} — {}", npc.inspect_text)
            } else {
                format!("{display} — {} ({})", npc.inspect_text, npc.notes.join(" "))
            }
        })
        .collect::<Vec<_>>()
        .join(" | ")
}

fn format_assigned_primitives(
    floor: u32,
    floor_npcs: &[FloorNpcBrief],
    assigned_archetypes: &[String],
) -> String {
    let npc_names = floor_npcs
        .iter()
        .map(|n| n.name.as_str())
        .collect::<Vec<_>>()
        .join(" or ");
    assigned_archetypes
        .iter()
        .enumerate()
        .map(|(idx, arch)| {
            let slot = idx + 1;
            let spec = match arch.as_str() {
                "investigate_site" => format!(
                    "\"investigate_site\": 2 marked sites on Floor {floor} to examine for lore (fields: sites: [{{label, inspect_text, clue}} x2])"
                ),
                "deliver_parcel" => format!(
                    "\"deliver_parcel\": collect a physical object from a Floor {floor} NPC and deliver it to the surface. Set sender_name to an exact name from [{npc_names}], or name a new dungeon sender if the list is empty. Use parcel_label and parcel_description for the object carried, never a place or person; leave target_label empty. Use delivery_destination_actor_id for an exact Guild resident id listed above (its location is fixed), or leave empty for the Guild Hall registrar. Preserve any planned warning and named recipient; make story and delivery_note agree with that route."
                ),
                "retrieve_memento" => format!(
                    "\"retrieve_memento\": recover a personal keepsake from a cache on Floor {floor} (fields: target_label, target_description, location_label, location_inspect, discovery_note). If the keepsake is usable and the adventurer may keep it, set memento_equipment to weapon, armor, or accessory; otherwise use null. Never make a previously recovered memento the target again."
                ),
                "avenge_foe" => format!(
                    "\"avenge_foe\": an elite creature prowling Floor {floor}. Use quarry_name and quarry_inspect for the creature. Use target_label and target_description for a distinct physical trophy dropped by that creature, never its name alone. For example: quarry_name \"Ash Wyrm\", target_label \"Ash Wyrm Scale\". Name that same trophy as proof in the story."
                ),
                "gather_flora" => format!(
                    "\"gather_flora\": collect 2-3 specimens on Floor {floor}. Use target_label for the short name of the plant, without directions or landmarks, and target_description for the collected specimen. The same name labels the harvestable feature. Set required_count to 2 or 3. In location_inspect, describe the living growth and its surroundings. Leave location_label empty."
                ),
                "gather_monster_drop" => format!(
                    "\"gather_monster_drop\": 2-3 drops collected from creatures on Floor {floor} (fields: target_label, target_description, required_count)"
                ),
                other => format!("\"{other}\": floor quest on Floor {floor}"),
            };
            format!("{slot}. {spec}")
        })
        .collect::<Vec<_>>()
        .join("\n")
}

/// Parses Stage 4's JSON into `StorytellerQuestDraft` (0..=2 commissions).
pub fn parse_storyteller_response(raw: &str) -> Result<StorytellerQuestDraft, String> {
    let slice = extract_json_object(raw, "quest storyteller")?;
    #[derive(Deserialize)]
    struct RawResponse {
        #[serde(default, deserialize_with = "deserialize_null_default")]
        storyteller_notes: String,
        #[serde(default, deserialize_with = "deserialize_null_default")]
        commissions: Vec<GeneratedCommissionSpec>,
        #[serde(default)]
        commission: Option<GeneratedCommissionSpec>,
    }
    let parsed: RawResponse =
        serde_json::from_str(slice).map_err(|e| format!("invalid storyteller JSON: {e}"))?;
    let mut commissions = parsed.commissions;
    if commissions.is_empty()
        && let Some(single) = parsed.commission
    {
        commissions.push(single);
    }
    commissions.truncate(MAX_COMMISSIONS_PER_CHAPTER);
    Ok(StorytellerQuestDraft {
        storyteller_notes: parsed.storyteller_notes,
        commissions,
    })
}

/// Normalizes Stage 4 commissions against the rolled `assigned_archetypes` so
/// missing or slightly misspelled archetype labels never drop a valid quest.
pub(super) fn align_storyteller_archetypes(
    draft: &mut StorytellerQuestDraft,
    assigned_archetypes: &[String],
) {
    draft.commissions.truncate(assigned_archetypes.len());
    for (idx, commission) in draft.commissions.iter_mut().enumerate() {
        let arch = commission.archetype.trim().to_ascii_lowercase();
        let recognized = matches!(
            arch.as_str(),
            "retrieve_memento"
                | "memento"
                | "avenge_foe"
                | "vendetta"
                | "investigate_site"
                | "investigation"
                | "deliver_parcel"
                | "delivery"
                | "gather_monster_drop"
                | "gather_flora"
                | "gathering"
        );
        if !recognized && let Some(expected) = assigned_archetypes.get(idx) {
            commission.archetype = expected.clone();
        }
    }
}

/// Commits 0..=2 Storyteller quests targeting `target_floor` directly as
/// `Active` onto `WorldState`, auto-binding `patron_actor_id` when a patron matches a
/// real Guild NPC, and keeping linked Part 1 / Part 2 arc titles consistent.
pub(crate) fn commit_storyteller_commissions(
    state: &mut WorldState,
    content: &ContentPack,
    target_floor: u32,
    specs: &[GeneratedCommissionSpec],
) {
    if target_floor == 0 {
        return;
    }
    let residents = collect_surface_residents(content, state);
    for spec in specs.iter().take(MAX_COMMISSIONS_PER_CHAPTER) {
        let Some(mut quest) = commission_from_spec_with_history(
            spec,
            target_floor,
            content,
            &state.generated_world.quests,
        ) else {
            eprintln!(
                "[cinder] floor {target_floor} commission dropped (archetype={:?}, title={:?})",
                spec.archetype, spec.title
            );
            continue;
        };
        if let QuestObjective::DeliverParcel {
            destination: Some(destination),
            ..
        } = &quest.objective
            && !residents
                .iter()
                .any(|actor| actor.actor_id == destination.actor_id)
        {
            continue;
        }
        if state
            .generated_world
            .quests
            .iter()
            .any(|existing| existing.id == quest.id)
        {
            continue;
        }
        if let Some(arc) = state
            .generated_world
            .chronicle
            .arcs
            .iter()
            .find(|arc| Some(arc.id.as_str()) == quest.arc_id.as_deref())
        {
            quest.arc_title = Some(arc.title.clone());
        }
        quest.status = QuestStatus::Active;
        if let Some(resident) = match_surface_resident(&residents, &quest.patron_name) {
            quest.patron_actor_id = Some(resident.actor_id.clone());
        }
        if let Some(parent_id) = quest.follows_quest_id.as_deref()
            && let Some(parent) = state
                .generated_world
                .quests
                .iter_mut()
                .find(|q| q.id == parent_id)
        {
            if parent.arc_id.is_none() {
                parent.arc_id = quest.arc_id.clone();
            }
            if parent.arc_title.is_none() {
                parent.arc_title = quest.arc_title.clone();
            }
            if parent.chain_step.is_none() {
                parent.chain_step = Some(1);
            }
            if quest.patron_actor_id.is_none()
                && parent.patron_name.eq_ignore_ascii_case(&quest.patron_name)
            {
                quest.patron_actor_id = parent.patron_actor_id.clone();
            }
        }
        state.emit_gameplay_event(
            crate::engine::gameplay_events::GameplayEventKind::QuestAssigned {
                quest_id: quest.id.clone(),
                quest_type: super::quests::quest_kind_str(&quest),
                automatic: true,
            },
        );
        state.generated_world.quests.push(quest);
    }
}

fn match_surface_resident<'a>(
    residents: &'a [SurfaceResidentBrief],
    patron_name: &str,
) -> Option<&'a SurfaceResidentBrief> {
    let lower = patron_name.trim().to_ascii_lowercase();
    if lower.is_empty() {
        return None;
    }
    residents.iter().find(|r| {
        let name = r.name.to_ascii_lowercase();
        lower == name
            || lower.ends_with(&format!(" {name}"))
            || lower.starts_with(&format!("{name} "))
    })
}

fn format_quest_board_sections(request: &DungeonFloorRequest) -> (String, String) {
    let mut open = Vec::new();
    let mut completed = Vec::new();
    for q in &request.existing_quests {
        let arc_part = q
            .arc_title
            .as_deref()
            .map(|arc| match q.chain_step {
                Some(step) => format!(" [Arc: {arc}, Part {step}]"),
                None => format!(" [Arc: {arc}]"),
            })
            .unwrap_or_default();
        let brief = (!q.story.trim().is_empty())
            .then(|| format!(" Original brief: {}", q.story.trim()))
            .unwrap_or_default();
        if q.status == QuestStatus::Completed.as_str() {
            let outcome = q
                .completion_outcome
                .as_deref()
                .unwrap_or("Commission fulfilled.");
            let lore_part = q
                .lore_statement
                .as_deref()
                .map(|l| format!(" Discovered: {l}"))
                .unwrap_or_default();
            completed.push(format!(
                "- id=\"{}\" (Floor {} · {}){arc_part}: \"{}\" (Patron: {}). Outcome: {outcome}{lore_part}{brief}",
                q.quest_id, q.target_floor, q.archetype, q.title, q.patron_name
            ));
        } else {
            open.push(format!(
                "- Floor {} ({} · {}){arc_part}: \"{}\" (Patron: {}).{brief}",
                q.target_floor, q.archetype, q.status, q.title, q.patron_name
            ));
        }
    }
    let open_str = if open.is_empty() {
        "- None right now.".to_string()
    } else {
        open.join("\n")
    };
    let completed_str = if completed.is_empty() {
        "- None completed yet.".to_string()
    } else {
        completed.join("\n")
    };
    (open_str, completed_str)
}

fn is_generated_room(state: &WorldState, room_id: &str) -> bool {
    state
        .generated_world
        .floors
        .values()
        .any(|f| f.rooms.iter().any(|r| r.id == room_id))
}

fn is_generated_actor(state: &WorldState, actor_id: &str) -> bool {
    state
        .generated_world
        .floors
        .values()
        .any(|f| f.actors.iter().any(|a| a.id == actor_id))
}
