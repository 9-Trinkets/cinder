mod cast_context;
pub mod chronicle;
mod chronicle_facts;
mod chronicle_grounding;
pub mod design_desk;
mod design_desk_direction;
mod design_desk_prompts;
mod design_desk_quest_prompts;
#[cfg(test)]
#[path = "design_desk_tests.rs"]
mod design_desk_tests;
pub mod fallback;
pub mod generation_rolls;
mod item_blueprints;
pub mod materialize;
mod materialize_actors;
mod materialize_drops;
mod materialize_items;
mod materialize_npc_choices;
mod materialize_npcs;
mod materialize_rooms;
mod materialize_tactics;
mod materialize_tactics_builders;
pub mod npc_lifecycle;
mod profile_catalog;
mod quest_opportunities;
pub mod quest_storyteller;
pub mod quests;
mod quests_delivery;
mod quests_fallback;
mod quests_flow;
mod quests_interactions;
mod quests_materialize;
mod quests_materialize_actors;
mod quests_spec;
pub mod recovery;
pub mod skeleton;
pub mod spec;
#[cfg(test)]
#[path = "spec_tests.rs"]
mod spec_tests;
pub mod tactics;
pub mod telemetry;
pub mod types;

pub use cast_context::{
    KnownDungeonNpc, PartyCompanionBrief, collect_known_dungeon_npcs, collect_party_companions,
    collect_protected_actor_ids,
};
pub use chronicle::{
    CastUpdate, ChronicleDelta, ConversationDigest, FactionUpdate, RecurringCharacter, StoryArc,
    StoryArcUpdate, WorldChronicle, WorldFaction,
};
pub use chronicle_facts::{WorldFact, WorldFactKind, WorldFactUpdate, WorldFactVisibility};
pub use chronicle_grounding::collect_conversation_digests;
pub use design_desk::{
    DesignDeskRole, FloorEncounterSpec, FloorPitchSpec, FloorPropsSpec, FloorRoomsChunkSpec,
    ROOM_CHUNK_SIZE, assemble_floor_spec, run_design_desk_pipeline, split_room_chunks,
};
pub use design_desk_direction::{
    CharacterDirectionBrief, FloorNpcBrief, NpcFloorAction, NpcMovementDecision,
};
pub use design_desk_prompts::{
    build_character_writer_prompt, build_encounter_prompt, build_environment_chunk_prompt,
    build_lead_pitch_prompt,
};
pub use fallback::fallback_floor_spec;
pub use generation_rolls::{
    roll_introduce_new_npc, roll_npc_profile, roll_quest_archetypes, roll_quest_count,
    runtime_entropy_seed,
};
pub use item_blueprints::{GeneratedItemBlueprint, GeneratedItemTemplate};
pub use materialize::{materialize_floor, materialize_floor_with_context};
pub use materialize_npcs::has_recruitment_offer;
pub(crate) use materialize_npcs::{
    RECRUIT_INTERACTION_ID, dynamic_recruitment_interactions_for_actor,
};
pub use npc_lifecycle::apply_npc_movements;
pub use profile_catalog::ActorProfileBrief;
pub(crate) use quest_storyteller::commit_storyteller_commissions;
pub use quest_storyteller::{
    MAX_COMMISSIONS_PER_CHAPTER, StorytellerQuestDraft, SurfaceResidentBrief,
    build_storyteller_prompt, collect_surface_residents, parse_storyteller_response,
};
pub use quests::{
    GatherSource, GeneratedCommissionSpec, GeneratedQuarryFlavor, GeneratedQuest,
    QuestHistoryBrief, QuestLorePayoff, QuestObjective, QuestObligation, QuestReward,
    QuestSiteDraft, QuestSiteSpec, QuestStatus, build_quest_history_digest,
    build_quest_obligations, commission_from_spec, commission_from_spec_with_history,
    fallback_commission_for_next_floor, materialize_floor_quests,
};
pub use skeleton::{
    FloorRoomRole, FloorSkeleton, SkeletonExit, SkeletonRoom, build_floor_skeleton,
};
pub use spec::{
    AvailableItemBrief, DUNGEON_FLOOR_GM_SYSTEM_PROMPT, DungeonFloorRequest, GeneratedFloorSpec,
    GeneratedGuardianFlavor, GeneratedMonsterFlavor, GeneratedNpcFlavor, GeneratedRoomFlavor,
    GeneratedStoryChoice, PreviousFloorSummary, SkeletonRoomBrief, build_dungeon_floor_prompt,
    parse_floor_spec,
};
pub use tactics::{
    FloorTacticalPlan, ResolvedTacticalPlan, TacticalTag, ensure_solvable_resistance,
    floor_threat_budget, resolve_tactical_plan, tactical_catalog_prompt,
};
pub use telemetry::{CombatTelemetry, FloorDoctrineHistory, PlayerTacticalProfile};
pub use types::{
    FallenDelverRecord, GeneratedFloor, GeneratedWorld, PendingTransitionInfo, RecoveryBountyRecord,
};

use crate::content::types::{ContentPack, ItemStorageTarget};
use crate::engine::narrative::NarrativeLines;
use crate::engine::state::{ActorRelationship, ActorStance, WorldState, resolve_inventory_specs};

/// Removes any non-hostile NPC from a newly materialized floor if that actor ID
/// already belongs to an active party companion or currently fallen delver,
/// preventing accidental relocation or overwrite of companions traveling with
/// the player.
pub fn strip_protected_actors_from_floor(
    floor: &mut GeneratedFloor,
    state: &WorldState,
    content: &ContentPack,
) {
    floor.actors.retain(|actor| {
        if actor.attackable || content.is_player_actor(&actor.id) {
            return true;
        }
        !is_actor_protected_from_relocation(state, &actor.id)
    });
}

pub(crate) fn is_actor_protected_from_relocation(state: &WorldState, actor_id: &str) -> bool {
    state.follows_player(actor_id)
        || state.stance(actor_id) == ActorStance::Allied
        || recovery::is_actor_currently_fallen(state, actor_id)
}

/// Registers a newly generated floor into live `WorldState`: seeds actor
/// stats, relationships, inventories, room/feature items, and discovery vars.
pub fn register_generated_floor(
    state: &mut WorldState,
    content: &ContentPack,
    mut floor: GeneratedFloor,
) {
    strip_protected_actors_from_floor(&mut floor, state, content);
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
    for party in &floor.parties {
        state
            .parties
            .entry(party.id.clone())
            .or_insert_with(|| crate::engine::state::Party {
                id: party.id.clone(),
                controller: party.controller,
                leader: party.leader.clone(),
                members: party.members.iter().cloned().collect(),
            });
    }
    if !floor.doctrine_name.is_empty() {
        state.generated_world.telemetry.record_floor_doctrine(
            floor_number,
            floor.doctrine_name.clone(),
            floor.tactical_motifs.clone(),
        );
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
/// floor for AI generation behind the transition window. Floor `0` returns to
/// the Surface Hub and respawns regular dungeon monsters.
pub fn descend_to_floor(
    state: &mut WorldState,
    content: &ContentPack,
    floor_number: Option<u32>,
    lines: Option<&mut NarrativeLines>,
) {
    if floor_number == Some(0) {
        return_to_surface_hub(state, content, lines);
        return;
    }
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

/// Returns the player to the configured Surface Hub room, respawns regular
/// dungeon monsters, and emits a full room observation card.
pub fn return_to_surface_hub(
    state: &mut WorldState,
    content: &ContentPack,
    lines: Option<&mut NarrativeLines>,
) {
    let hub_room_id = content
        .settings
        .dungeon
        .as_ref()
        .map(|d| d.hub_room_id.clone())
        .unwrap_or_else(|| content.opening.start_room_id.clone());
    let player_id = content.settings.combat.player_actor_id.clone();
    let from_room_id = state.current_room_id.clone();
    respawn_dungeon_floors(state, content);
    state.current_room_id = hub_room_id.clone();
    state.mark_actor_room_visited(&player_id, &hub_room_id);
    state.set_actor_room(&player_id, &hub_room_id);
    move_present_followers_to_room(state, content, &from_room_id, &hub_room_id);
    state.pending_floor_generation = None;
    state.story_vars.set_unchecked("current_floor", "0");
    if let Some(lines) = lines
        && let Some(obs) = crate::engine::reducer::render_room_observation(
            content,
            state,
            &hub_room_id,
            crate::engine::events::ObservationMode::Summary,
        )
    {
        lines.extend_lines(obs.0);
    }
}

/// Moves the player into `floor`'s Safe Landing entrance room and emits a
/// proper `Heading` + full room observation card (including features & exits).
pub fn enter_existing_floor(
    state: &mut WorldState,
    content: &ContentPack,
    floor: &GeneratedFloor,
    lines: Option<&mut NarrativeLines>,
) {
    let player_id = content.settings.combat.player_actor_id.clone();
    let from_room_id = state.current_room_id.clone();
    state.current_room_id = floor.entrance_room_id.clone();
    state.mark_actor_room_visited(&player_id, &floor.entrance_room_id);
    state.set_actor_room(&player_id, &floor.entrance_room_id);
    move_present_followers_to_room(state, content, &from_room_id, &floor.entrance_room_id);
    state.pending_floor_generation = None;
    state
        .story_vars
        .set_unchecked("current_floor", &floor.floor_number.to_string());
    if let Some(lines) = lines {
        let floor_str = floor.floor_number.to_string();
        let heading = content
            .render_message(
                "dungeon.enter_floor",
                &[
                    ("floor", floor_str.as_str()),
                    ("title", floor.title.as_str()),
                    ("biome", floor.biome.as_str()),
                ],
            )
            .unwrap_or_else(|| format!("Floor {} — {}", floor.floor_number, floor.title));
        if let Some(mut obs) = crate::engine::reducer::render_room_observation(
            content,
            state,
            &floor.entrance_room_id,
            crate::engine::events::ObservationMode::Summary,
        ) {
            if let Some(first) = obs.0.first_mut()
                && first.kind == crate::engine::narrative::NarrativeLineKind::Heading
            {
                first.text = heading;
            }
            lines.extend_lines(obs.0);
        } else {
            lines.heading(heading);
        }
    }
}

/// Brings every living, non-offstage, non-imprisoned companion currently
/// following the player in `from_room_id` along through dungeon floor stairs
/// or return waystones into `to_room_id`.
fn move_present_followers_to_room(
    state: &mut WorldState,
    content: &ContentPack,
    from_room_id: &str,
    to_room_id: &str,
) {
    if from_room_id == to_room_id {
        return;
    }
    let player_id = &content.settings.combat.player_actor_id;
    let health_stat = &content.settings.combat.health_stat_id;
    let follower_ids: Vec<String> = state
        .relations
        .relationships
        .iter()
        .filter(|(actor_id, rel)| actor_id.as_str() != player_id && rel.follows_player)
        .map(|(actor_id, _)| actor_id.clone())
        .collect();
    for follower_id in follower_ids {
        if state.actor_is_offstage(content, &follower_id)
            || state.actor_is_defeated(&follower_id, health_stat)
            || state.actor_is_imprisoned(content, &follower_id)
        {
            continue;
        }
        if state.actor_current_room_id(content, &follower_id) == from_room_id {
            state.set_actor_room(&follower_id, to_room_id);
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
    if actor.is_offstage() {
        return;
    }
    let is_existing = state.combat.actor_stats.contains_key(&actor.id);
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
    if is_existing {
        state.set_actor_room(&actor.id, &actor.room_id);
    } else if let Some(rel) = actor.initial_relationship {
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
    if !actor.initial_equipment.is_empty() {
        state
            .inventory
            .actor_equipment
            .insert(actor.id.clone(), actor.initial_equipment.clone());
        // Top up resource pools (HP/MP) to include starting equipment bonuses.
        for stat_key in [&content.settings.combat.health_stat_id, "mp"] {
            if content.stats.actor.contains_key(stat_key) {
                let effective_max =
                    state.effective_actor_stat_maximum(content, &actor.id, stat_key);
                state
                    .combat
                    .actor_stats
                    .entry(actor.id.clone())
                    .or_default()
                    .insert(stat_key.to_string(), effective_max);
            }
        }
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
    state.combat.telegraphed_attacks.remove(&actor.id);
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
