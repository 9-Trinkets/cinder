//! Applies GM lifecycle decisions (`stay`, `descend`, `leave`) for existing
//! non-party, living dungeon NPCs whenever a new floor is generated.

use super::design_desk_direction::{NpcFloorAction, NpcMovementDecision};
use super::quests::{QuestObjective, QuestStatus};
use super::types::GeneratedFloor;
use crate::content::types::{ActorDefinition, ContentPack};
use crate::engine::state::WorldState;

/// Applies validated `NpcMovementDecision`s onto `state` and `new_floor`.
///
/// - `Stay`: leaves the NPC on their current floor untouched.
/// - `Descend`: moves the NPC down exactly one floor (`current_floor + 1`),
///   either onto an existing intermediate floor or onto `new_floor`.
/// - `Leave`: takes the NPC offstage (removed from dungeon rooms while keeping
///   identity, memories, and chronicle history intact).
///
/// Protected actors (dead, fallen, or recruited by the player) are always
/// skipped, and NPCs holding an uncollected active `DeliverParcel` quest
/// cannot `Leave` (so active quests never softlock).
pub fn apply_npc_movements(
    state: &mut WorldState,
    content: &ContentPack,
    new_floor: &mut GeneratedFloor,
    decisions: &[NpcMovementDecision],
) {
    let health_stat = content.settings.combat.health_stat_id.as_str();
    for decision in decisions {
        let actor_id = decision.actor_id.trim();
        if actor_id.is_empty()
            || content.is_player_actor(actor_id)
            || super::is_actor_protected_from_relocation(state, actor_id)
            || state.actor_is_defeated(actor_id, health_stat)
        {
            continue;
        }
        let Some(current_floor) = find_active_npc_floor(state, content, actor_id) else {
            continue;
        };
        let reason = decision.reason.trim();
        match decision.action {
            NpcFloorAction::Stay => {}
            NpcFloorAction::Descend => {
                let dest_floor = current_floor.saturating_add(1);
                if dest_floor <= new_floor.floor_number {
                    descend_npc_one_floor(state, content, new_floor, actor_id, dest_floor, reason);
                }
            }
            NpcFloorAction::Leave => {
                if !holds_uncollected_parcel(state, actor_id) {
                    depart_npc_from_dungeon(state, actor_id, reason);
                }
            }
        }
    }
}

fn find_active_npc_floor(state: &WorldState, content: &ContentPack, actor_id: &str) -> Option<u32> {
    if state.actor_is_offstage(content, actor_id) {
        return None;
    }
    let mut owning_floor = None;
    let mut default_room = String::new();
    for (&floor_num, floor) in &state.generated_world.floors {
        if let Some(actor) = floor
            .actors
            .iter()
            .find(|a| a.id == actor_id && !a.attackable && !a.is_offstage())
        {
            owning_floor = Some(floor_num);
            default_room = actor.room_id.clone();
        }
    }
    let fallback = owning_floor?;
    let live_room = state.actor_room_id(actor_id, &default_room);
    state
        .generated_world
        .floors
        .iter()
        .find(|(_, floor)| floor.rooms.iter().any(|room| room.id == live_room))
        .map(|(&num, _)| num)
        .or(Some(fallback))
}

fn holds_uncollected_parcel(state: &WorldState, actor_id: &str) -> bool {
    state.generated_world.quests.iter().any(|quest| {
        if quest.status != QuestStatus::Active {
            return false;
        }
        matches!(
            &quest.objective,
            QuestObjective::DeliverParcel {
                parcel_item_id,
                recipient_actor_id: Some(rec_id),
                ..
            } if rec_id == actor_id && !state.has_item(parcel_item_id)
        )
    })
}

fn extract_npc_from_existing_floors(
    state: &mut WorldState,
    actor_id: &str,
) -> Option<ActorDefinition> {
    let mut extracted = None;
    for floor in state.generated_world.floors.values_mut() {
        let mut idx = 0;
        while idx < floor.actors.len() {
            if floor.actors[idx].id == actor_id {
                let removed = floor.actors.remove(idx);
                if !removed.is_offstage() || extracted.is_none() {
                    extracted = Some(removed);
                }
            } else {
                idx += 1;
            }
        }
    }
    extracted
}

fn descend_npc_one_floor(
    state: &mut WorldState,
    content: &ContentPack,
    new_floor: &mut GeneratedFloor,
    actor_id: &str,
    dest_floor: u32,
    reason: &str,
) {
    let Some(mut actor) = extract_npc_from_existing_floors(state, actor_id) else {
        return;
    };
    let dest_room_id = if dest_floor == new_floor.floor_number {
        pick_npc_room_on_floor(new_floor)
    } else if let Some(existing_dest) = state.generated_world.floors.get(&dest_floor) {
        pick_npc_room_on_floor(existing_dest)
    } else {
        return;
    };

    actor.room_id = dest_room_id.clone();
    actor.level = actor.level.max(dest_floor);
    actor.initial_stats.clear();
    actor.initial_equipment.clear();
    content.apply_actor_profiles(&mut actor);
    let floor_tag = format!("floor_{dest_floor}");
    if !actor.tags.iter().any(|tag| tag == &floor_tag) {
        actor.tags.push(floor_tag);
    }
    if !reason.is_empty() {
        let note = format!("Descended to Floor {dest_floor}: {reason}");
        if !actor
            .prompt_context
            .character_notes
            .iter()
            .any(|n| n == &note)
        {
            actor.prompt_context.character_notes.push(note);
        }
    }

    if dest_floor == new_floor.floor_number {
        new_floor.actors.retain(|a| a.id != actor_id);
        new_floor.actors.push(actor);
    } else if let Some(existing_dest) = state.generated_world.floors.get_mut(&dest_floor) {
        existing_dest.actors.retain(|a| a.id != actor_id);
        existing_dest.actors.push(actor);
    }

    state.set_actor_room(actor_id, &dest_room_id);
    let next_level = state.actor_level(actor_id).max(dest_floor);
    state
        .combat
        .actor_level
        .insert(actor_id.to_string(), next_level);

    // Keep any uncollected delivery quest pointing to the NPC's new floor.
    let player_inventory = &state.inventory.player_inventory;
    for quest in &mut state.generated_world.quests {
        if quest.status != QuestStatus::Active {
            continue;
        }
        if let QuestObjective::DeliverParcel {
            parcel_item_id,
            recipient_actor_id: Some(rec_id),
            ..
        } = &quest.objective
            && rec_id == actor_id
            && player_inventory.get(parcel_item_id).copied().unwrap_or(0) == 0
        {
            quest.target_floor = dest_floor;
        }
    }

    update_cast_lifecycle_note(
        state,
        actor_id,
        "delving",
        dest_floor,
        if reason.is_empty() {
            format!("Descended to Floor {dest_floor}.")
        } else {
            format!("Descended to Floor {dest_floor}: {reason}")
        },
    );
}

fn depart_npc_from_dungeon(state: &mut WorldState, actor_id: &str, reason: &str) {
    let Some(mut actor) = extract_npc_from_existing_floors(state, actor_id) else {
        return;
    };
    actor.room_id.clear();
    if let Some((_, first_floor)) = state.generated_world.floors.iter_mut().next() {
        first_floor.actors.push(actor);
    }
    state.actors.actor_room_overrides.remove(actor_id);
    let note = if reason.is_empty() {
        "Left the Labyrinth and returned to the surface.".to_string()
    } else {
        format!("Left the Labyrinth: {reason}")
    };
    let last_floor = state
        .generated_world
        .floors
        .keys()
        .next_back()
        .copied()
        .unwrap_or(1);
    update_cast_lifecycle_note(state, actor_id, "surface", last_floor, note);
}

fn pick_npc_room_on_floor(floor: &GeneratedFloor) -> String {
    let occupied_by_npc = |room_id: &str| {
        floor
            .actors
            .iter()
            .any(|a| !a.attackable && !a.is_offstage() && a.room_id == room_id)
    };
    if let Some(room) = floor.rooms.iter().find(|r| {
        r.safe
            && r.id != floor.entrance_room_id
            && r.id != floor.guardian_room_id
            && !occupied_by_npc(&r.id)
    }) {
        return room.id.clone();
    }
    if let Some(room) = floor.rooms.iter().find(|r| {
        r.id != floor.entrance_room_id && r.id != floor.guardian_room_id && !occupied_by_npc(&r.id)
    }) {
        return room.id.clone();
    }
    floor
        .rooms
        .iter()
        .find(|r| r.id != floor.guardian_room_id)
        .map(|r| r.id.clone())
        .unwrap_or_else(|| floor.entrance_room_id.clone())
}

fn update_cast_lifecycle_note(
    state: &mut WorldState,
    actor_id: &str,
    status: &str,
    floor_number: u32,
    note: String,
) {
    if let Some(member) = state
        .generated_world
        .chronicle
        .cast
        .iter_mut()
        .find(|c| c.id == actor_id)
    {
        member.status = status.to_string();
        member.last_floor = floor_number;
        if !note.trim().is_empty() && !member.persona_notes.iter().any(|n| n == &note) {
            member.persona_notes.push(note);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::content::loader::load_named_pack;
    use crate::engine::dungeon::{
        DungeonFloorRequest, build_floor_skeleton, collect_known_dungeon_npcs, fallback_floor_spec,
        materialize_floor, register_generated_floor,
    };

    fn make_floor_with_npc(
        pack: &ContentPack,
        floor_number: u32,
        npc_name: &str,
    ) -> GeneratedFloor {
        let skeleton = build_floor_skeleton(floor_number, 100 + u64::from(floor_number));
        let dungeon = pack.settings.dungeon.as_ref().expect("dungeon settings");
        let req = DungeonFloorRequest::from_skeleton(&skeleton, floor_number, "en", "Lyra", vec![])
            .with_fallback_content(dungeon.fallback_themes.clone(), None);
        let mut spec = fallback_floor_spec(&req).expect("fallback spec");
        spec.npc.name = npc_name.to_string();
        spec.npc.actor_id = None;
        materialize_floor(&skeleton, &spec, pack)
    }

    #[test]
    fn existing_npc_can_stay_descend_one_level_or_leave_dungeon() {
        let mut pack = load_named_pack("lyra", None).expect("lyra");
        let mut state = WorldState::new(&pack);

        let f1 = make_floor_with_npc(&pack, 1, "Sylvaen");
        let sylvaen_id = f1.actors.iter().find(|a| !a.attackable).unwrap().id.clone();
        register_generated_floor(&mut state, &pack, f1);

        let f2 = make_floor_with_npc(&pack, 2, "Isera");
        let isera_id = f2.actors.iter().find(|a| !a.attackable).unwrap().id.clone();
        register_generated_floor(&mut state, &pack, f2);
        state.generated_world.apply_to(&mut pack);

        // Generate Floor 3: Sylvaen (F1) descends to F2; Isera (F2) descends to F3.
        let mut f3 = make_floor_with_npc(&pack, 3, "Voren");
        let decisions = vec![
            NpcMovementDecision {
                actor_id: sylvaen_id.clone(),
                action: NpcFloorAction::Descend,
                reason: "Following fresh chalk marks down to Floor 2.".to_string(),
            },
            NpcMovementDecision {
                actor_id: isera_id.clone(),
                action: NpcFloorAction::Descend,
                reason: "Drawn toward the resonant vaults of Floor 3.".to_string(),
            },
        ];
        apply_npc_movements(&mut state, &pack, &mut f3, &decisions);
        register_generated_floor(&mut state, &pack, f3);
        state.generated_world.apply_to(&mut pack);

        assert!(
            state.generated_world.floors[&2]
                .actors
                .iter()
                .any(|a| a.id == sylvaen_id),
            "Sylvaen should move from Floor 1 to Floor 2"
        );
        assert!(
            !state.generated_world.floors[&1]
                .actors
                .iter()
                .any(|a| a.id == sylvaen_id)
        );
        assert!(
            state.generated_world.floors[&3]
                .actors
                .iter()
                .any(|a| a.id == isera_id),
            "Isera should move from Floor 2 to Floor 3"
        );
        assert!(state.actor_room_id(&isera_id, "").starts_with("floor_3_"));

        // Generate Floor 4: Sylvaen leaves the dungeon; Isera stays on Floor 3.
        let mut f4 = make_floor_with_npc(&pack, 4, "");
        apply_npc_movements(
            &mut state,
            &pack,
            &mut f4,
            &[
                NpcMovementDecision {
                    actor_id: sylvaen_id.clone(),
                    action: NpcFloorAction::Leave,
                    reason: "Finished her survey and returned to the surface.".to_string(),
                },
                NpcMovementDecision {
                    actor_id: isera_id.clone(),
                    action: NpcFloorAction::Stay,
                    reason: "Still studying the Floor 3 vaults.".to_string(),
                },
            ],
        );
        register_generated_floor(&mut state, &pack, f4);
        state.generated_world.apply_to(&mut pack);

        assert!(
            state.actor_is_offstage(&pack, &sylvaen_id),
            "departed NPC must be offstage"
        );
        assert!(!state.actor_is_offstage(&pack, &isera_id));
        let active_known = collect_known_dungeon_npcs(&pack, &state, 16);
        assert!(!active_known.iter().any(|n| n.actor_id == sylvaen_id));
        assert!(
            active_known
                .iter()
                .any(|n| n.actor_id == isera_id && n.last_floor == 3)
        );
    }

    #[test]
    fn recruited_or_dead_npcs_are_never_moved_by_lifecycle_decisions() {
        let mut pack = load_named_pack("lyra", None).expect("lyra");
        let mut state = WorldState::new(&pack);

        let f1 = make_floor_with_npc(&pack, 1, "Bram");
        let bram_id = f1.actors.iter().find(|a| !a.attackable).unwrap().id.clone();
        register_generated_floor(&mut state, &pack, f1);
        state.generated_world.apply_to(&mut pack);

        // Recruit Bram into the player's party.
        state.set_follows_player(&bram_id, true);

        let mut f2 = make_floor_with_npc(&pack, 2, "");
        apply_npc_movements(
            &mut state,
            &pack,
            &mut f2,
            &[NpcMovementDecision {
                actor_id: bram_id.clone(),
                action: NpcFloorAction::Leave,
                reason: "Hallucinated leave".to_string(),
            }],
        );
        assert!(!state.actor_is_offstage(&pack, &bram_id));
        assert!(
            state.generated_world.floors[&1]
                .actors
                .iter()
                .any(|a| a.id == bram_id && !a.is_offstage())
        );
    }
}
