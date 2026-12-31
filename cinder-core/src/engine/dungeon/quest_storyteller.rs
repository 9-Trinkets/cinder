//! Stage 4 Storyteller (`dungeon_quest_designer`): reads the Guild, the
//! campaign chronicle, and Floor `F` (its finished rooms, creatures, Guardian,
//! and optional NPC), reflects briefly on pacing, and freely chooses whether
//! 0, 1, or 2 quests belong on Floor `F` itself.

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
Each dungeon floor is a new chapter in an unfolding world. Read the Guild, its people, the
campaign chronicle, recent conversations, past quests, and the newly created floor—then ponder
as a storyteller whether 0, 1, or 2 quests naturally belong on this floor.
Leave the chapter with no new quests when the story wants quiet space. Introduce fresh threads
grounded in this floor's real biome, landmarks, creatures, or character—or continue a completed
quest into its next chapter, keeping that thread's voice, patron (or a connected figure), and
arc intact.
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
                bio,
            }
        })
        .collect()
}

/// Builds the Stage 4 Storyteller prompt for Floor `F`, inviting 0, 1, or 2
/// quests taking place directly on Floor `F`.
pub fn build_storyteller_prompt(
    request: &DungeonFloorRequest,
    pitch: &FloorPitchSpec,
    rooms: &[GeneratedRoomFlavor],
    encounters: &FloorEncounterSpec,
    npc: &GeneratedNpcFlavor,
) -> String {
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
    let has_floor_npc = !npc.name.trim().is_empty();
    let npc_summary = if !has_floor_npc {
        "None (solitary floor)".to_string()
    } else {
        format!(
            "{} — {} ({})",
            npc.name,
            npc.inspect_text,
            npc.persona_notes.join(" ")
        )
    };
    let delivery_line = if has_floor_npc {
        format!(
            "- \"deliver_parcel\": {} on Floor {} cannot leave the depths yet and asks you to pick up a letter, keepsake, or bundle from them and carry it up to the Guild Hall to pass along to family, a friend, or the Guild (fields: target_label, target_description, recipient_name=\"{}\", recipient_role_hint, delivery_note)\n",
            npc.name, request.floor_number, npc.name
        )
    } else {
        String::new()
    };
    let archetype_enum = if has_floor_npc {
        "investigate_site|deliver_parcel|retrieve_memento|avenge_foe|gather_flora|gather_monster_drop"
    } else {
        "investigate_site|retrieve_memento|avenge_foe|gather_flora|gather_monster_drop"
    };

    format!(
        "{setting_line}\n\
People at the Guild:\n{residents_section}\n\n\
Current Chapter (Floor {floor} — {floor_title}, {biome}):\n\
- Summary: {summary}\n\
- Landmarks: {landmarks}\n\
- Creatures: {creatures}\n\
- Guardian: {guardian}\n\
- Floor Character: {npc_summary}\n\n\
Campaign Chronicle & Player Conversations:\n{chronicle_section}\n\n\
Currently Active Quests:\n{open_section}\n\n\
Completed Quests (available to continue into a next chapter if a story naturally calls for it):\n{completed_section}\n\n\
Available Quest Primitives the engine can place directly on Floor {floor}:\n\
- \"investigate_site\": 2 marked sites on Floor {floor} to examine for lore (fields: sites: [{{label, inspect_text, clue}} x2])\n\
{delivery_line}- \"retrieve_memento\": a personal keepsake hidden in a cache/pack on Floor {floor} (fields: target_label, target_description, location_label, location_inspect, discovery_note)\n\
- \"avenge_foe\": a named elite creature prowling Floor {floor} that drops a trophy proof (fields: quarry_name, quarry_inspect, target_label, target_description)\n\
- \"gather_flora\" / \"gather_monster_drop\": 2-3 harvestable plants or monster drops on Floor {floor} (fields: target_label, target_description, required_count; plus location_label, location_inspect for gather_flora)\n\n\
Locale: {locale}\n\
Ponder the story so far and Floor {floor}, and decide whether 0, 1, or 2 new quests on Floor {floor} feel earned right now.\n\
If continuing a completed quest above, set follows_quest_id to its id and arc_title to the shared story arc title (keeping its existing arc title if it already has one). For a standalone quest, leave follows_quest_id and arc_title empty.\n\n\
Return ONLY a valid JSON object matching this schema:\n\
{{\n\
  \"storyteller_notes\": \"2-3 sentences reflecting on open threads, pacing, and why 0, 1, or 2 quests fit Floor {floor} right now\",\n\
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

/// Commits 0..=2 Storyteller quests targeting `target_floor` directly as
/// `Active` onto `WorldState`, placing any `DeliverParcel` item into the
/// player's satchel, auto-binding `patron_actor_id` when a patron matches a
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
        return "- (No specific named Guild figures defined; introduce grounded patrons as needed.)".to_string();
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
