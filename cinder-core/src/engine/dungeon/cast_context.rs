//! Live `WorldState` cast extraction for Design Desk prompts (single source of
//! truth for active party companions, protected fallen delvers, and eligible
//! known dungeon NPCs).

use crate::content::types::ContentPack;
use crate::engine::state::{ActorStance, WorldState};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

/// Summary of a persistent dungeon NPC already present in the Labyrinth,
/// passed to the Character Writer so it can either relocate an existing
/// non-party character deeper onto this floor or introduce someone new.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct KnownDungeonNpc {
    pub actor_id: String,
    pub name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    pub last_floor: u32,
    #[serde(default)]
    pub profiles: Vec<String>,
    #[serde(default)]
    pub summary: String,
    #[serde(default)]
    pub interacted: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub interaction_summary: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub related_quests: Vec<String>,
}

/// Live summary of an active party companion derived directly from `WorldState`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PartyCompanionBrief {
    pub actor_id: String,
    pub name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    #[serde(default)]
    pub profiles: Vec<String>,
}

/// Collects active party companions directly from live `WorldState` so prompts
/// never rely solely on stale `WorldChronicle.cast` snapshots.
pub fn collect_party_companions(
    content: &ContentPack,
    state: &WorldState,
) -> Vec<PartyCompanionBrief> {
    let mut by_id: BTreeMap<String, PartyCompanionBrief> = BTreeMap::new();
    let all_actors = content.actors.iter().chain(
        state
            .generated_world
            .floors
            .values()
            .flat_map(|f| &f.actors),
    );
    for actor in all_actors {
        if actor.attackable
            || content.is_player_actor(&actor.id)
            || super::recovery::is_actor_currently_fallen(state, &actor.id)
        {
            continue;
        }
        if state.follows_player(&actor.id) || state.stance(&actor.id) == ActorStance::Allied {
            by_id.insert(
                actor.id.clone(),
                PartyCompanionBrief {
                    actor_id: actor.id.clone(),
                    name: actor.name.clone(),
                    title: actor.title.clone(),
                    profiles: actor.profiles.clone(),
                },
            );
        }
    }
    by_id.into_values().collect()
}

/// Collects actor IDs of all active party companions and currently fallen
/// delvers that must never be spawned or relocated onto a new floor.
pub fn collect_protected_actor_ids(content: &ContentPack, state: &WorldState) -> Vec<String> {
    let mut ids: BTreeSet<String> = BTreeSet::new();
    let all_actors = content.actors.iter().chain(
        state
            .generated_world
            .floors
            .values()
            .flat_map(|f| &f.actors),
    );
    for actor in all_actors {
        if !actor.attackable
            && !content.is_player_actor(&actor.id)
            && super::is_actor_protected_from_relocation(state, &actor.id)
        {
            ids.insert(actor.id.clone());
        }
    }
    for record in state.generated_world.fallen_delvers.values() {
        ids.insert(record.actor_id.clone());
    }
    ids.into_iter().collect()
}

/// Collects the most relevant persistent dungeon NPCs across all discovered
/// floors for prompt windowing, prioritizing NPCs the player actually talked
/// to, traded with, or helped, then most recently encountered floors.
pub fn collect_known_dungeon_npcs(
    content: &ContentPack,
    state: &WorldState,
    max_count: usize,
) -> Vec<KnownDungeonNpc> {
    let viewer_id = format!("viewer:{}", content.opening.id);
    let health_stat = &content.settings.combat.health_stat_id;
    let mut by_id: BTreeMap<String, KnownDungeonNpc> = BTreeMap::new();

    for (&floor_number, floor) in &state.generated_world.floors {
        for actor in floor.actors.iter().filter(|a| {
            !a.attackable
                && !content.is_player_actor(&a.id)
                && !a.is_offstage()
                && !state.actor_is_offstage(content, &a.id)
                && !state.actor_is_defeated(&a.id, health_stat)
                && !super::is_actor_protected_from_relocation(state, &a.id)
        }) {
            let live_floor = resolve_live_floor(state, &actor.id, &actor.room_id, floor_number);
            let interaction_summary = collect_npc_interaction_summary(state, &viewer_id, &actor.id);
            let interacted = interaction_summary.is_some()
                || player_interacted_with_npc(state, &viewer_id, &actor.id);
            let related_quests = collect_npc_related_quests(state, actor);
            let summary = build_npc_story_summary(state, actor);
            by_id.insert(
                actor.id.clone(),
                KnownDungeonNpc {
                    actor_id: actor.id.clone(),
                    name: actor.name.clone(),
                    title: actor.title.clone(),
                    last_floor: live_floor,
                    profiles: actor.profiles.clone(),
                    summary,
                    interacted,
                    interaction_summary,
                    related_quests,
                },
            );
        }
    }

    let mut list: Vec<KnownDungeonNpc> = by_id.into_values().collect();
    list.sort_by(|a, b| {
        b.interacted
            .cmp(&a.interacted)
            .then_with(|| b.last_floor.cmp(&a.last_floor))
            .then_with(|| a.name.cmp(&b.name))
    });
    list.truncate(max_count);
    list
}

fn resolve_live_floor(
    state: &WorldState,
    actor_id: &str,
    default_room: &str,
    fallback_floor: u32,
) -> u32 {
    let current_room = state.actor_room_id(actor_id, default_room);
    state
        .generated_world
        .floors
        .iter()
        .find(|(_, floor)| floor.rooms.iter().any(|room| room.id == current_room))
        .map(|(&num, _)| num)
        .unwrap_or(fallback_floor)
}

fn build_npc_story_summary(
    state: &WorldState,
    actor: &crate::content::types::ActorDefinition,
) -> String {
    if let Some(member) = state
        .generated_world
        .chronicle
        .cast
        .iter()
        .find(|c| c.id == actor.id)
        && !member.goal.trim().is_empty()
    {
        return member.goal.trim().to_string();
    }
    actor
        .prompt_context
        .character_notes
        .iter()
        .map(String::as_str)
        .map(str::trim)
        .find(|note| {
            !note.is_empty()
                && !note.starts_with("Opening conversational context:")
                && !note.starts_with("You are known by the title")
        })
        .map(ToOwned::to_owned)
        .unwrap_or_else(|| actor.inspect_text.clone())
}

fn collect_npc_interaction_summary(
    state: &WorldState,
    viewer_id: &str,
    actor_id: &str,
) -> Option<String> {
    let mut snippets = Vec::new();
    if let Some(memories) = state
        .generated_world
        .chronicle
        .personal_memories
        .get(actor_id)
    {
        for memory in memories.iter().rev().take(2) {
            let trimmed = memory.trim();
            if !trimmed.is_empty() {
                snippets.push(trimmed.to_string());
            }
        }
    }
    for (key, summary_state) in &state.conversation_summaries {
        let Some(trimmed) = summary_state
            .summary
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
        else {
            continue;
        };
        if conversation_matches(key, viewer_id, actor_id) {
            snippets.push(trimmed.to_string());
            break;
        }
    }
    if snippets.is_empty() {
        for (key, lines) in &state.conversation_memory {
            if !conversation_matches(key, viewer_id, actor_id) {
                continue;
            }
            let recent: Vec<String> = lines
                .iter()
                .rev()
                .take(2)
                .map(|l| format!("{}: {}", l.speaker_name, l.text.trim()))
                .collect::<Vec<_>>()
                .into_iter()
                .rev()
                .collect();
            if !recent.is_empty() {
                snippets.push(recent.join(" / "));
                break;
            }
        }
    }
    (!snippets.is_empty()).then(|| snippets.join("; "))
}

fn conversation_matches(key: &str, viewer_id: &str, actor_id: &str) -> bool {
    WorldState::conversation_participants(key).is_some_and(|(a, b)| {
        (a == viewer_id && b == actor_id) || (b == viewer_id && a == actor_id)
    })
}

fn collect_npc_related_quests(
    state: &WorldState,
    actor: &crate::content::types::ActorDefinition,
) -> Vec<String> {
    let mut related = Vec::new();
    for quest in &state.generated_world.quests {
        let is_recipient = super::quests_interactions::is_delivery_recipient(quest, actor);
        let is_patron = quest.patron_actor_id.as_deref() == Some(actor.id.as_str())
            || quest.patron_name.eq_ignore_ascii_case(&actor.name);
        if !is_recipient && !is_patron {
            continue;
        }
        let detail = match &quest.objective {
            super::quests::QuestObjective::DeliverParcel { parcel_item_id, .. }
                if is_recipient
                    && quest.status == super::quests::QuestStatus::Active
                    && !state.has_item(parcel_item_id) =>
            {
                " (holding uncollected parcel for player)"
            }
            _ => "",
        };
        related.push(format!(
            "[{}] \"{}\" (Floor {}){}",
            quest.status.as_str(),
            quest.title,
            quest.target_floor,
            detail
        ));
    }
    related
}

fn player_interacted_with_npc(state: &WorldState, viewer_id: &str, actor_id: &str) -> bool {
    if state
        .generated_world
        .chronicle
        .personal_memories
        .get(actor_id)
        .is_some_and(|m| !m.is_empty())
    {
        return true;
    }
    state
        .conversation_memory
        .keys()
        .chain(state.conversation_summaries.keys())
        .any(|key| {
            WorldState::conversation_participants(key).is_some_and(|(a, b)| {
                (a == viewer_id && b == actor_id) || (b == viewer_id && a == actor_id)
            })
        })
}
