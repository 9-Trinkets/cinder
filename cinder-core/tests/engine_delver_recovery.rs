//! Test tier: integration
//! Slice 3 integration tests: fallen recoverable delvers, frictionless corpse
//! pickup across floor respawns, dynamic Reviver altar revival at 0 Gold,
//! permanent personal memory grounding, and exclusion of dead delvers from
//! deeper-floor cast lists until revived.

mod support;

use cinder_core::content::loader::load_named_pack;
use cinder_core::content::types::{ActorCapability, ContentPack, PanelDataSource};
use cinder_core::engine::dialogue::ScriptedDialogueGenerator;
use cinder_core::engine::dungeon::{
    build_floor_skeleton, collect_known_dungeon_npcs, materialize_floor,
    recovery::corpse_item_id_for_actor, register_generated_floor, return_to_surface_hub,
};
use cinder_core::engine::runtime::CinderRuntime;
use cinder_core::engine::state::WorldState;
use std::sync::Arc;
use support::scripted_dungeon_floor;

fn load_lyra() -> ContentPack {
    load_named_pack("lyra", Some("en")).expect("load lyra pack")
}

#[test]
fn fallen_delver_can_be_carried_to_seraphine_and_revived_with_personal_memory() {
    let pack = load_lyra();
    assert!(
        pack.actor("seraphine")
            .expect("seraphine")
            .has_capability(ActorCapability::Reviver),
        "Seraphine should have Reviver capability"
    );

    let mut state = WorldState::new(&pack);
    let skeleton = build_floor_skeleton(1, 42);
    let spec = scripted_dungeon_floor(&pack, 1);
    let floor = materialize_floor(&skeleton, &spec, &pack);

    let delver = floor
        .actors
        .iter()
        .find(|a| a.has_capability(ActorCapability::Recoverable))
        .expect("recoverable floor 1 delver")
        .clone();
    let mob = floor
        .actors
        .iter()
        .find(|a| a.attackable && !a.has_capability(ActorCapability::MajorEnemy))
        .expect("regular floor 1 mob")
        .clone();

    register_generated_floor(&mut state, &pack, floor);
    state.clock.turn_number = 1;
    state.current_room_id = mob.room_id.clone();
    state.set_actor_room(&delver.id, &mob.room_id);
    // Keep player invisible so mob targets the delver deterministically.
    state.combat.invisible_until_minute = Some(state.clock.current_time_minutes + 10);

    // Wound delver to 1 HP and delay their action so the mob kills them on the next tick.
    let delver_hp = state.actor_stat(&delver.id, "hp");
    let _ = state.adjust_actor_stat(&pack, &delver.id, "hp", -(delver_hp - 1));
    state
        .combat
        .next_hostile_strike_at
        .insert(delver.id.clone(), state.clock.current_time_minutes + 50);
    let gear_before = state.actor_equipment(&delver.id).clone();
    let inv_before = state.actor_inventory(&delver.id);

    let runtime = CinderRuntime::from_state(pack.clone(), state, false).expect("runtime");
    let death_tick = runtime.run_tick().expect("fatal mob tick");
    let after_death = runtime.export_state().expect("state after death");
    let corpse_id = corpse_item_id_for_actor(&delver.id);

    assert!(
        after_death.actor_is_defeated(&delver.id, "hp"),
        "delver should be defeated"
    );
    assert!(
        after_death
            .generated_world
            .fallen_delvers
            .contains_key(&corpse_id),
        "fallen delver record must be persisted"
    );
    assert!(
        after_death
            .loose_room_items(&mob.room_id)
            .iter()
            .any(|(id, count)| id == &corpse_id && *count == 1),
        "corpse item should lie loose in the death room"
    );
    assert_eq!(
        after_death.actor_equipment(&delver.id),
        &gear_before,
        "fallen delver must keep their equipment intact"
    );
    assert_eq!(
        after_death.actor_inventory(&delver.id),
        inv_before,
        "fallen delver must keep their inventory intact rather than dumping monster drops"
    );
    assert!(
        !collect_known_dungeon_npcs(runtime.content(), &after_death, 10)
            .iter()
            .any(|npc| npc.actor_id == delver.id),
        "unrevived fallen delver must not recur onto deeper floors"
    );
    let death_text = death_tick
        .lines
        .iter()
        .map(|l| l.text.as_str())
        .collect::<Vec<_>>()
        .join(" ");
    assert!(
        death_text.contains("Sanctum of Return") || death_text.contains("altar"),
        "expected corpse recovery cue on death, got: {death_text}"
    );

    // 2. Pick up the corpse frictionlessly via normal Take.
    let take_turn = runtime
        .run_turn(&format!("take {corpse_id}"))
        .expect("take corpse");
    let mut carried_state = runtime.export_state().expect("state after take");
    assert!(
        carried_state.has_item(&corpse_id),
        "player should carry the fallen delver's body in inventory"
    );
    let take_text = take_turn
        .lines
        .iter()
        .map(|l| l.text.as_str())
        .collect::<Vec<_>>()
        .join(" ");
    assert!(
        take_text.contains(&delver.name),
        "expected corpse item label in take narration, got: {take_text}"
    );

    // 3. Return to Surface Hub (triggers respawn_dungeon_floors) -> corpse persists!
    return_to_surface_hub(&mut carried_state, runtime.content(), None);
    assert!(
        carried_state.has_item(&corpse_id),
        "carried corpse must survive ascending to the Surface Hub"
    );
    assert!(
        carried_state
            .generated_world
            .fallen_delvers
            .contains_key(&corpse_id),
        "fallen delver record must survive floor respawn"
    );

    // 4. Walk to the Sanctum of Return -> Seraphine offers "Revive <Name>".
    carried_state.current_room_id = "revival_altar".to_string();
    let gold_before = carried_state.actor_stat("player", "gold");
    let sanctum_rt =
        CinderRuntime::from_state(pack.clone(), carried_state, false).expect("sanctum runtime");
    let actor_options = sanctum_rt
        .panel_options(&PanelDataSource::ActorInteractions)
        .expect("actor interactions");
    let expected_opt_id = format!("seraphine:revive_{}", delver.id);
    assert!(
        actor_options.iter().any(|opt| opt.id == expected_opt_id),
        "expected Seraphine to offer '{expected_opt_id}', got: {actor_options:#?}"
    );

    // 5. Execute revival: 0 Gold fee, corpse consumed, delver revived in Sanctum at full HP/MP.
    let revive_turn = sanctum_rt
        .run_turn(&format!("do {expected_opt_id}"))
        .expect("revive delver");
    let after_revive = sanctum_rt.export_state().expect("state after revive");
    assert_eq!(
        after_revive.actor_stat("player", "gold"),
        gold_before,
        "reviving a fallen delver at Seraphine's altar must cost 0 Gold to the player"
    );
    assert!(
        !after_revive.has_item(&corpse_id),
        "corpse item must be consumed on revival"
    );
    assert!(
        after_revive.generated_world.fallen_delvers.is_empty(),
        "fallen delver record must be cleared on revival"
    );
    assert_eq!(
        after_revive.actor_current_room_id(sanctum_rt.content(), &delver.id),
        "revival_altar",
        "revived delver must wake up in the Sanctum of Return"
    );
    assert_eq!(
        after_revive.actor_stat(&delver.id, "hp"),
        after_revive.effective_actor_stat_maximum(sanctum_rt.content(), &delver.id, "hp"),
        "revived delver must be restored to full HP"
    );
    assert_eq!(
        after_revive.actor_stat(&delver.id, "mp"),
        after_revive.effective_actor_stat_maximum(sanctum_rt.content(), &delver.id, "mp"),
        "revived delver must be restored to full MP"
    );
    assert_eq!(
        after_revive.actor_equipment(&delver.id),
        &gear_before,
        "revived delver must still have all gear equipped"
    );
    assert!(
        collect_known_dungeon_npcs(sanctum_rt.content(), &after_revive, 10)
            .iter()
            .any(|npc| npc.actor_id == delver.id),
        "revived delver is eligible to recur again"
    );
    let revive_text = revive_turn
        .lines
        .iter()
        .map(|l| l.text.as_str())
        .collect::<Vec<_>>()
        .join(" ");
    assert!(
        revive_text.contains(&delver.name) && revive_text.contains("Seraphine"),
        "expected revival narration naming delver and Seraphine, got: {revive_text}"
    );

    // 6. Talk to the revived delver right there -> grounded with permanent personal memory!
    //    Meanwhile Maren in the Exchange does NOT know that private memory.
    let dialogue = Arc::new(
        ScriptedDialogueGenerator::default()
            .with_reply(&delver.id, "I owe you my life for hauling me back here.")
            .with_reply("maren", "Need supplies?"),
    );
    let req_log = dialogue.request_log();
    let talk_rt = CinderRuntime::with_dialogue_generator(
        sanctum_rt.content().clone(),
        after_revive,
        dialogue,
    )
    .expect("talk runtime");
    talk_rt
        .run_turn(&format!("talk to {} Are you alright?", delver.id))
        .expect("talk to revived delver");

    let mut maren_state = talk_rt.export_state().expect("export state");
    maren_state.current_room_id = "guild_exchange".to_string();
    let maren_dialogue =
        Arc::new(ScriptedDialogueGenerator::default().with_reply("maren", "Need supplies?"));
    let maren_log = maren_dialogue.request_log();
    let maren_rt = CinderRuntime::with_dialogue_generator(
        talk_rt.content().clone(),
        maren_state,
        maren_dialogue,
    )
    .expect("maren runtime");
    maren_rt
        .run_turn("talk to maren Any news?")
        .expect("talk to maren");

    let delver_req = req_log.lock().unwrap();
    assert!(
        delver_req[0]
            .subtext_notes
            .iter()
            .any(|note| note.contains("recovered my body from Floor 1")),
        "expected personal rescue memory in revived delver prompt, got: {:?}",
        delver_req[0].subtext_notes
    );
    let maren_reqs = maren_log.lock().unwrap();
    assert!(
        !maren_reqs[0]
            .subtext_notes
            .iter()
            .any(|note| note.contains("recovered my body")),
        "private rescue memory must not leak to Maren"
    );
}

#[test]
fn wandering_delver_can_venture_into_guardian_room_and_fall_in_battle() {
    let pack = load_lyra();
    let mut state = WorldState::new(&pack);
    let skeleton = build_floor_skeleton(1, 42);
    let spec = scripted_dungeon_floor(&pack, 1);
    let mut floor = materialize_floor(&skeleton, &spec, &pack);

    let delver_id = floor
        .actors
        .iter()
        .find(|a| a.has_capability(ActorCapability::DungeonDelver))
        .expect("floor 1 delver")
        .id
        .clone();
    let guardian_room = floor.guardian_room_id.clone();
    let entrance_room = floor.entrance_room_id.clone();

    // Pick a room adjacent to the guardian room and keep only its exit into the
    // guardian room so the delver deterministically attempts to enter it.
    let adjacent_room = floor
        .rooms
        .iter()
        .find(|r| r.id == guardian_room)
        .and_then(|r| r.exits.first())
        .map(|e| e.room_id.clone())
        .expect("adjacent room");
    if let Some(adj) = floor.rooms.iter_mut().find(|r| r.id == adjacent_room) {
        adj.exits.retain(|e| e.room_id == guardian_room);
    }
    // Remove regular mobs from adjacent_room so the delver isn't paused before walking in.
    floor
        .actors
        .retain(|a| a.room_id != adjacent_room || !a.attackable);

    register_generated_floor(&mut state, &pack, floor);
    state.current_room_id = entrance_room;
    state.set_actor_room(&delver_id, &adjacent_room);
    state.clock.turn_number = 1;

    let runtime = CinderRuntime::from_state(pack, state, false).expect("runtime");
    let mut entered_guardian_room = false;
    let mut fell_in_battle = false;

    for _ in 0..30 {
        runtime.run_tick().expect("tick");
        let st = runtime.export_state().expect("state");
        if st.actor_current_room_id(runtime.content(), &delver_id) == guardian_room {
            entered_guardian_room = true;
        }
        if st.actor_is_defeated(&delver_id, "hp") {
            fell_in_battle = true;
            break;
        }
    }

    assert!(
        entered_guardian_room,
        "armed DungeonDelver should be allowed to venture into the Floor Guardian's room"
    );
    assert!(
        fell_in_battle,
        "solo Floor 1 delver confronting the Floor Guardian should be able to fall in battle"
    );
    let final_state = runtime.export_state().expect("final state");
    let corpse_id = corpse_item_id_for_actor(&delver_id);
    assert!(
        final_state
            .generated_world
            .fallen_delvers
            .contains_key(&corpse_id),
        "delver who fell to the Floor Guardian must leave a recoverable corpse"
    );
}

#[test]
fn revival_generates_grounded_llm_reaction_that_tracks_repeat_rescues() {
    let pack = load_lyra();
    let mut state = WorldState::new(&pack);
    let skeleton = build_floor_skeleton(1, 42);
    let spec = scripted_dungeon_floor(&pack, 1);
    let floor = materialize_floor(&skeleton, &spec, &pack);
    let delver = floor
        .actors
        .iter()
        .find(|a| a.has_capability(ActorCapability::Recoverable))
        .expect("recoverable delver")
        .clone();
    register_generated_floor(&mut state, &pack, floor);
    let corpse_id = corpse_item_id_for_actor(&delver.id);

    // 1st revival: simulate carrying the delver's corpse to Seraphine.
    state.current_room_id = "revival_altar".to_string();
    state.add_item(&corpse_id);
    state.generated_world.fallen_delvers.insert(
        corpse_id.clone(),
        cinder_core::engine::dungeon::FallenDelverRecord {
            actor_id: delver.id.clone(),
            actor_name: delver.name.clone(),
            corpse_item_id: corpse_id.clone(),
            floor_number: 2,
            death_room_id: "floor_2_encounter_1".to_string(),
            was_allied: true,
        },
    );

    let dialogue1 = Arc::new(ScriptedDialogueGenerator::default().with_reply(
        &delver.id,
        "Wait—I'm breathing? You hauled me out of Floor 2!",
    ));
    let log1 = dialogue1.request_log();
    let rt1 = CinderRuntime::with_dialogue_generator(pack.clone(), state, dialogue1).expect("rt1");
    let turn1 = rt1
        .run_turn(&format!("do seraphine:revive_{}", delver.id))
        .expect("first revival");
    let t1_text = turn1
        .lines
        .iter()
        .map(|l| l.text.as_str())
        .collect::<Vec<_>>()
        .join(" ");
    assert!(
        t1_text.contains("You hauled me out of Floor 2!"),
        "expected LLM-generated spontaneous revival speech, got: {t1_text}"
    );
    let reqs1 = log1.lock().unwrap();
    assert_eq!(reqs1.len(), 1);
    assert!(
        reqs1[0]
            .current_beat_notes
            .iter()
            .any(|note| note.contains("Floor 2") && !note.contains("rescue #2")),
        "first revival prompt should describe first rescue on Floor 2: {:?}",
        reqs1[0].current_beat_notes
    );

    // 2nd revival of the SAME NPC: prompt explicitly tracks rescue #2 and includes prior conversation!
    let mut state2 = rt1.export_state().expect("state2");
    assert_eq!(
        state2.stance(&delver.id),
        cinder_core::engine::state::ActorStance::Allied,
        "revived party companion must remain allied in the player's party"
    );
    assert!(
        state2.follows_player(&delver.id),
        "revived party companion must resume following the player"
    );
    assert_eq!(
        state2
            .generated_world
            .delver_revival_counts
            .get(&delver.id)
            .copied(),
        Some(1)
    );
    state2.add_item(&corpse_id);
    state2.generated_world.fallen_delvers.insert(
        corpse_id.clone(),
        cinder_core::engine::dungeon::FallenDelverRecord {
            actor_id: delver.id.clone(),
            actor_name: delver.name.clone(),
            corpse_item_id: corpse_id.clone(),
            floor_number: 4,
            death_room_id: "floor_4_guardian".to_string(),
            was_allied: true,
        },
    );

    let dialogue2 = Arc::new(ScriptedDialogueGenerator::default().with_reply(
        &delver.id,
        "Twice now?! I really need to stop picking fights with Guardians...",
    ));
    let log2 = dialogue2.request_log();
    let rt2 = CinderRuntime::with_dialogue_generator(rt1.content().clone(), state2, dialogue2)
        .expect("rt2");
    let turn2 = rt2
        .run_turn(&format!("do seraphine:revive_{}", delver.id))
        .expect("second revival");
    let t2_text = turn2
        .lines
        .iter()
        .map(|l| l.text.as_str())
        .collect::<Vec<_>>()
        .join(" ");
    assert!(
        t2_text.contains("Twice now?!"),
        "expected unique second-revival reaction, got: {t2_text}"
    );
    let reqs2 = log2.lock().unwrap();
    assert_eq!(reqs2.len(), 1);
    assert!(
        reqs2[0]
            .current_beat_notes
            .iter()
            .any(|note| note.contains("Floor 4") && note.contains("rescue #2")),
        "second revival prompt must tell the NPC this is rescue #2 on Floor 4: {:?}",
        reqs2[0].current_beat_notes
    );
    assert!(
        reqs2[0]
            .recent_memory
            .iter()
            .any(|line| line.text.contains("You hauled me out of Floor 2!")),
        "first revival reaction must be saved in conversation memory: {:?}",
        reqs2[0].recent_memory
    );
}
