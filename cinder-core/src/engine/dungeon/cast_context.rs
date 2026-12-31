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
    let mut by_id: BTreeMap<String, KnownDungeonNpc> = BTreeMap::new();

    for (&floor_number, floor) in &state.generated_world.floors {
        for actor in floor.actors.iter().filter(|a| {
            !a.attackable
                && !content.is_player_actor(&a.id)
                && !super::is_actor_protected_from_relocation(state, &a.id)
        }) {
            let interacted = player_interacted_with_npc(state, &viewer_id, &actor.id);
            let summary = state
                .generated_world
                .chronicle
                .cast
                .iter()
                .find(|c| c.id == actor.id)
                .map(|c| c.goal.clone())
                .filter(|g| !g.trim().is_empty())
                .unwrap_or_else(|| actor.inspect_text.clone());
            by_id.insert(
                actor.id.clone(),
                KnownDungeonNpc {
                    actor_id: actor.id.clone(),
                    name: actor.name.clone(),
                    title: actor.title.clone(),
                    last_floor: floor_number,
                    profiles: actor.profiles.clone(),
                    summary,
                    interacted,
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
