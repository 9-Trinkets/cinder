//! Stage 4 Storyteller (`dungeon_quest_designer`): reads the living world and
//! the chapter just created, reflects briefly on pacing and open threads, and
//! freely chooses whether 0, 1, or 2 Guild commissions naturally emerge for the
//! next floor below.

use super::chronicle_grounding::format_chronicle_section;
use super::design_desk::{FloorEncounterSpec, FloorPitchSpec};
use super::design_desk_prompts::format_surface_setting;
use super::quests::{GeneratedCommissionSpec, QuestStatus, commission_from_spec_with_history};
use super::spec::{
    DungeonFloorRequest, GeneratedNpcFlavor, GeneratedRoomFlavor, extract_json_object,
};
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
Each dungeon floor is a new chapter in an unfolding world. Read the surface town, its people,
the campaign chronicle, recent conversations, and past quests—then ponder as a storyteller
whether 0, 1, or 2 new Guild Commission Board contracts naturally grow out of the story for
the next floor below.
Leave the chapter with no new quests when the board already feels rich or the story wants quiet
space. Introduce fresh threads when the world invites them, or continue a completed quest into
its next chapter—keeping that thread's voice, patron (or a connected figure), and arc intact.
Draw patrons naturally from the real people living on the surface, recurring dungeon characters,
or occasionally a new townsfolk figure when the story genuinely calls for one.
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
                .first()
                .map(|s| s.trim())
                .filter(|s| !s.is_empty())
                .unwrap_or_else(|| actor.inspect_text.trim())
                .to_string();
            SurfaceResidentBrief {
                actor_id: actor.id.clone(),
                name: actor.name.clone(),
                bio,
            }
        })
        .collect()
}

/// Builds the Stage 4 Storyteller prompt for Chapter `F`, inviting 0, 1, or 2
/// commissions targeting Floor `F + 1`.
pub fn build_storyteller_prompt(
    request: &DungeonFloorRequest,
    pitch: &FloorPitchSpec,
    rooms: &[GeneratedRoomFlavor],
    encounters: &FloorEncounterSpec,
    npc: &GeneratedNpcFlavor,
) -> String {
    let next_floor = request.floor_number.saturating_add(1);
    let setting_line = format_surface_setting(request);
    let residents_section = format_surface_residents(&request.surface_residents);
    let chronicle_section = format_chronicle_section(request);
    let (open_section, completed_section) = format_quest_board_sections(request);
    let landmarks = rooms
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
    let npc_summary = if npc.name.trim().is_empty() {
        "None (solitary chapter)".to_string()
    } else {
        format!(
            "{} — {} ({})",
            npc.name,
            npc.inspect_text,
            npc.persona_notes.join(" ")
        )
    };

    format!(
        "{setting_line}\n\
People Living on the Surface:\n{residents_section}\n\n\
Chapter Just Created: Floor {floor} — {floor_title} ({biome})\n\
- Summary: {summary}\n\
- Landmarks: {landmarks}\n\
- Creatures: {creatures}\n\
- Guardian: {guardian} (guards the stairs down—by the time an adventurer reaches Floor {next_floor}, {guardian} will already have been defeated)\n\
- Floor Character: {npc_summary}\n\n\
Campaign Chronicle & Player Conversations:\n{chronicle_section}\n\n\
Currently Open / Active on the Guild Commission Board:\n{open_section}\n\n\
Completed Commissions (available to continue into a next chapter if a story naturally calls for it):\n{completed_section}\n\n\
Available Quest Primitives the engine can place on Floor {next_floor}:\n\
- \"investigate_site\": 2 marked sites on Floor {next_floor} to examine for lore (fields: sites: [{{label, inspect_text, clue}} x2])\n\
- \"deliver_parcel\": a sealed parcel carried from the surface to a named NPC on Floor {next_floor} (fields: target_label, target_description, recipient_name, recipient_role_hint, delivery_note)\n\
- \"retrieve_memento\": a personal keepsake hidden in a cache/pack on Floor {next_floor} (fields: target_label, target_description, location_label, location_inspect, discovery_note)\n\
- \"avenge_foe\": a named elite creature prowling Floor {next_floor} that drops a trophy proof (fields: quarry_name, quarry_inspect, target_label, target_description)\n\
- \"gather_flora\" / \"gather_monster_drop\": 2-3 harvestable plants or monster drops on Floor {next_floor} (fields: target_label, target_description, required_count; plus location_label, location_inspect for gather_flora)\n\n\
Locale: {locale}\n\
Ponder the story so far and decide whether 0, 1, or 2 new commissions for Floor {next_floor} feel earned right now.\n\
If continuing a completed commission above, set follows_quest_id to its id and arc_title to the shared story arc title (keeping its existing arc title if it already has one). For a standalone commission, leave follows_quest_id and arc_title empty.\n\n\
Return ONLY a valid JSON object matching this schema:\n\
{{\n\
  \"storyteller_notes\": \"2-3 sentences reflecting on open threads, pacing, and why 0, 1, or 2 commissions fit right now\",\n\
  \"commissions\": [\n\
    {{\n\
      \"archetype\": \"investigate_site|deliver_parcel|retrieve_memento|avenge_foe|gather_flora|gather_monster_drop\",\n\
      \"title\": \"Short evocative title\",\n\
      \"patron_name\": \"Name of surface resident, recurring character, or concise townsfolk figure\",\n\
      \"story\": \"2-3 sentences grounded in the living world\",\n\
      \"follows_quest_id\": \"\",\n\
      \"arc_title\": \"\",\n\
      \"target_label\": \"\",\n\
      \"target_description\": \"\",\n\
      \"location_label\": \"\",\n\
      \"location_inspect\": \"\",\n\
      \"discovery_note\": \"\",\n\
      \"quarry_name\": \"\",\n\
      \"quarry_inspect\": \"\",\n\
      \"sites\": [],\n\
      \"recipient_name\": \"\",\n\
      \"recipient_role_hint\": \"\",\n\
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
        landmarks = if landmarks.is_empty() {
            "none".to_string()
        } else {
            landmarks.join(", ")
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

/// Parses Stage 4's JSON into `StorytellerQuestDraft` (0..=2 commissions).
pub fn parse_storyteller_response(raw: &str) -> Result<StorytellerQuestDraft, String> {
    let slice = extract_json_object(raw, "quest storyteller")?;
    #[derive(Deserialize)]
    struct RawResponse {
        #[serde(default)]
        storyteller_notes: String,
        #[serde(default)]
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

/// Commits 0..=2 Storyteller commissions targeting `target_floor` onto
/// `WorldState`, automatically binding `patron_actor_id` when a patron matches
/// an authored surface resident and keeping linked Part 1 / Part 2 arc titles
/// consistent.
pub(crate) fn commit_storyteller_commissions(
    state: &mut WorldState,
    content: &ContentPack,
    target_floor: u32,
    specs: &[GeneratedCommissionSpec],
) {
    if target_floor == 0 || state.generated_world.floors.contains_key(&target_floor) {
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
            continue;
        };
        if state
            .generated_world
            .quests
            .iter()
            .any(|existing| existing.id == quest.id)
        {
            continue;
        }
        // Automatically bind patron_actor_id when patron_name matches a real surface resident.
        if let Some(resident) = match_surface_resident(&residents, &quest.patron_name) {
            quest.patron_actor_id = Some(resident.actor_id.clone());
        }
        // If this commission directly continues a completed quest that had no
        // arc metadata yet, retroactively stamp Part 1 onto the parent so both
        // chapters share identical arc_id and arc_title.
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

fn format_surface_residents(residents: &[SurfaceResidentBrief]) -> String {
    if residents.is_empty() {
        return "- (No specific named surface residents defined; introduce grounded townsfolk as needed.)".to_string();
    }
    residents
        .iter()
        .map(|r| {
            if r.bio.is_empty() {
                format!("- {}", r.name)
            } else {
                format!("- {} — {}", r.name, r.bio)
            }
        })
        .collect::<Vec<_>>()
        .join("\n")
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
        let story_part = if q.story.trim().is_empty() {
            String::new()
        } else {
            format!(" — {}", q.story.trim())
        };
        if q.status == QuestStatus::Completed.as_str() {
            let lore_part = q
                .lore_statement
                .as_deref()
                .map(|l| format!(" Discovered: {l}"))
                .unwrap_or_default();
            completed.push(format!(
                "- id=\"{}\" (Floor {} · {}){arc_part}: \"{}\" (Patron: {}){story_part}{lore_part}",
                q.quest_id, q.target_floor, q.archetype, q.title, q.patron_name
            ));
        } else {
            open.push(format!(
                "- Floor {} ({} · {}){arc_part}: \"{}\" (Patron: {}){story_part}",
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
