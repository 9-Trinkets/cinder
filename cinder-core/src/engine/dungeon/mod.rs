pub mod fallback;
pub mod materialize;
mod materialize_rooms;
pub mod skeleton;
pub mod spec;
pub mod types;

pub use fallback::fallback_floor_spec;
pub use materialize::materialize_floor;
pub use skeleton::{
    FloorRoomRole, FloorSkeleton, SkeletonExit, SkeletonRoom, build_floor_skeleton,
};
pub use spec::{
    DUNGEON_FLOOR_GM_SYSTEM_PROMPT, DungeonFloorRequest, GeneratedFloorSpec,
    GeneratedGuardianFlavor, GeneratedMonsterFlavor, GeneratedNpcFlavor, GeneratedRoomFlavor,
    PreviousFloorSummary, SkeletonRoomBrief, build_dungeon_floor_prompt, parse_floor_spec,
};
pub use types::{GeneratedFloor, GeneratedWorld, PendingTransitionInfo};

use crate::content::types::{ContentPack, ItemStorageTarget};
use crate::engine::narrative::NarrativeLines;
use crate::engine::state::{ActorRelationship, ActorStance, WorldState, resolve_inventory_specs};

/// Registers a newly generated floor into live `WorldState`: seeds actor
/// stats, relationships, inventories, room/feature items, and discovery vars.
pub fn register_generated_floor(
    state: &mut WorldState,
    content: &ContentPack,
    floor: GeneratedFloor,
) {
    let floor_number = floor.floor_number;
    for actor in &floor.actors {
        seed_generated_actor(state, content, actor);
    }
    for room in &floor.rooms {
        for (item_id, count) in &room.items {
            for _ in 0..*count {
                state.add_item_to_storage(item_id, ItemStorageTarget::CurrentRoom, &room.id);
            }
        }
        for feature in &room.features {
            if !feature.items.is_empty() {
                state.set_feature_items(&room.id, &feature.id, &feature.items);
            }
        }
    }
    state
        .story_vars
        .set_unchecked(&format!("floor_{floor_number}_discovered"), "true");
    let prev_deepest = state
        .story_vars
        .get("deepest_floor")
        .and_then(|v| v.parse::<u32>().ok())
        .unwrap_or(0);
    if floor_number > prev_deepest {
        state
            .story_vars
            .set_unchecked("deepest_floor", &floor_number.to_string());
    }
    state.generated_world.floors.insert(floor_number, floor);
}

/// Moves the player into an already-generated floor or queues an uncharted
/// floor for AI generation behind the transition window.
pub fn descend_to_floor(
    state: &mut WorldState,
    content: &ContentPack,
    floor_number: Option<u32>,
    lines: Option<&mut NarrativeLines>,
) {
    let target_floor = floor_number.unwrap_or_else(|| state.generated_world.next_floor_number());
    if let Some(floor) = state.generated_world.floors.get(&target_floor).cloned() {
        enter_existing_floor(state, content, &floor, lines);
    } else {
        state.pending_floor_generation = Some(target_floor);
        if let Some(lines) = lines {
            let floor_str = target_floor.to_string();
            let line = content
                .render_message("dungeon.descending", &[("floor", floor_str.as_str())])
                .unwrap_or_else(|| {
                    format!("You descend toward the uncharted depths of Floor {target_floor}...")
                });
            lines.narration(line);
        }
    }
}

/// Moves the player into `floor`'s Safe Landing entrance room and narrates arrival.
pub fn enter_existing_floor(
    state: &mut WorldState,
    content: &ContentPack,
    floor: &GeneratedFloor,
    lines: Option<&mut NarrativeLines>,
) {
    let player_id = content.settings.combat.player_actor_id.clone();
    state.current_room_id = floor.entrance_room_id.clone();
    state.mark_actor_room_visited(&player_id, &floor.entrance_room_id);
    state.set_actor_room(&player_id, &floor.entrance_room_id);
    state.pending_floor_generation = None;
    state
        .story_vars
        .set_unchecked("current_floor", &floor.floor_number.to_string());
    if let Some(lines) = lines {
        let floor_str = floor.floor_number.to_string();
        let line = content
            .render_message(
                "dungeon.enter_floor",
                &[
                    ("floor", floor_str.as_str()),
                    ("title", floor.title.as_str()),
                    ("biome", floor.biome.as_str()),
                ],
            )
            .unwrap_or_else(|| format!("Floor {} — {}", floor.floor_number, floor.title));
        lines.narration(line);
        if let Some(room) = content.room(&floor.entrance_room_id)
            && !room.summary.is_empty()
        {
            lines.narration(room.summary.clone());
        }
    }
}

/// Respawns regular (non-boss) dungeon monsters and refreshes floor healing
/// springs across all discovered floors, keeping opened chests, unlocked doors,
/// and defeated Floor Guardians cleared.
pub fn respawn_dungeon_floors(state: &mut WorldState, content: &ContentPack) {
    let floors: Vec<GeneratedFloor> = state.generated_world.floors.values().cloned().collect();
    for floor in &floors {
        for actor_id in &floor.respawnable_actor_ids {
            if let Some(actor) = floor.actors.iter().find(|a| &a.id == actor_id) {
                respawn_actor(state, content, actor);
            }
        }
        for spring_key in &floor.spring_feature_keys {
            state
                .feature_states
                .insert(spring_key.clone(), "full".to_string());
        }
    }
}

fn seed_generated_actor(
    state: &mut WorldState,
    content: &ContentPack,
    actor: &crate::content::types::ActorDefinition,
) {
    let mut stats = content
        .stats
        .actor
        .iter()
        .map(|(k, def)| (k.clone(), def.default))
        .collect::<std::collections::BTreeMap<_, _>>();
    for (k, v) in &actor.initial_stats {
        if let Some(def) = content.stats.actor.get(k) {
            stats.insert(k.clone(), def.clamp(*v));
        }
    }
    state
        .combat
        .actor_stats
        .insert(actor.id.clone(), stats.clone());
    state
        .combat
        .initial_actor_stats
        .insert(actor.id.clone(), stats);
    state
        .combat
        .actor_level
        .insert(actor.id.clone(), actor.level.max(1));
    for skill in &actor.skills {
        state.grant_actor_skill(&actor.id, skill.id());
    }
    if let Some(rel) = actor.initial_relationship {
        state.set_relationship(&actor.id, rel);
    } else if actor.initial_hostile {
        state.set_relationship(
            &actor.id,
            ActorRelationship {
                stance: ActorStance::Hostile,
                follows_player: false,
            },
        );
    }
    let specs = if !actor.initial_inventory.is_empty() {
        &actor.initial_inventory
    } else {
        &actor.drops
    };
    if !specs.is_empty() {
        let resolved = resolve_inventory_specs(specs);
        if !resolved.is_empty() {
            state
                .inventory
                .actor_inventories
                .insert(actor.id.clone(), resolved);
        }
    }
}

fn respawn_actor(
    state: &mut WorldState,
    content: &ContentPack,
    actor: &crate::content::types::ActorDefinition,
) {
    let mut stats = content
        .stats
        .actor
        .iter()
        .map(|(k, def)| (k.clone(), def.default))
        .collect::<std::collections::BTreeMap<_, _>>();
    for (k, v) in &actor.initial_stats {
        if let Some(def) = content.stats.actor.get(k) {
            stats.insert(k.clone(), def.clamp(*v));
        }
    }
    state.combat.actor_stats.insert(actor.id.clone(), stats);
    state.actors.actor_room_overrides.remove(&actor.id);
    state.combat.next_hostile_strike_at.remove(&actor.id);
    state.set_relationship(
        &actor.id,
        ActorRelationship {
            stance: ActorStance::Hostile,
            follows_player: false,
        },
    );
    if !actor.drops.is_empty() {
        let resolved = resolve_inventory_specs(&actor.drops);
        if !resolved.is_empty() {
            state
                .inventory
                .actor_inventories
                .insert(actor.id.clone(), resolved);
        }
    }
}
