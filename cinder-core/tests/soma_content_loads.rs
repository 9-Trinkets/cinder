use cinder_core::content::loader::load_named_pack;
use cinder_core::engine::runtime::CinderRuntime;
use cinder_core::engine::state::{GamePhase, WorldState};

#[test]
fn soma_pack_loads_and_validates_en() {
    let pack = load_named_pack("soma", Some("en"))
        .unwrap_or_else(|e| panic!("soma pack failed to load for en: {e}"));
    assert_eq!(pack.rooms.len(), 5, "soma: expected 5 rooms");
    assert_eq!(
        pack.actors.len(),
        6,
        "soma: expected player, pip, bumble, stalker, 2 mites"
    );
    assert_eq!(
        pack.items.len(),
        4,
        "soma: expected 4 items (zapper, shield, 2 husks)"
    );
    assert!(pack.item("solar_zapper").is_some());
    assert!(pack.item("force_shield").is_some());
    assert!(pack.item("slime_stalker_husk").is_some());
    assert!(pack.item("slime_mite_husk").is_some());
    assert_eq!(pack.skills.skills.len(), 7, "soma: expected 7 skills");
    assert!(pack.skill("strike").is_some());
    assert!(pack.skill("heal").is_some());
    assert!(pack.skill("intercept").is_some());
    assert!(pack.skill("wrench_strike").is_some());
    assert!(pack.skill("heavy_slam").is_some());
    assert_eq!(pack.opening.start_room_id, "watchtower_top");

    let player_party = pack.settings.player_party().expect("player party");
    assert_eq!(
        player_party.directives(),
        vec!["guard", "follow"],
        "party directives should only be guard and follow"
    );

    let state = WorldState::new(&pack);
    assert_eq!(
        state.effective_actor_stat(&pack, "player", "gate"),
        100,
        "player gate stat should default to 100"
    );
    assert_eq!(
        state.effective_actor_stat(&pack, "bot_pip", "hp"),
        12,
        "pip hp should default to 12"
    );
    assert_eq!(
        state.effective_actor_stat(&pack, "bot_bumble", "hp"),
        25,
        "bumble hp should default to 25"
    );
}

#[test]
fn soma_tour_and_gate_lever_mechanics() {
    let pack = load_named_pack("soma", Some("en")).expect("soma loads");
    let state = WorldState::new(&pack);
    let runtime = CinderRuntime::from_state(pack, state, false).expect("runtime initializes");

    // 1. Initial room is watchtower_top
    assert_eq!(runtime.current_room_id().unwrap(), "watchtower_top");

    // 2. Look around top
    let outcome = runtime.run_turn("look").expect("look succeeds");
    assert!(outcome.text().contains("Watchtower 7"));

    // 3. Inspect gun mount and loudspeaker
    let outcome = runtime.run_turn("x mount").expect("x mount succeeds");
    assert!(outcome.text().contains("brass stand"));

    let outcome = runtime.run_turn("x speaker").expect("x speaker succeeds");
    assert!(outcome.text().contains("smiling yellow sun"));

    // 4. Go downstairs to gatehouse_lower
    let outcome = runtime
        .run_turn("go downstairs")
        .expect("go downstairs succeeds");
    assert_eq!(runtime.current_room_id().unwrap(), "gatehouse_lower");
    assert!(outcome.text().contains("Downstairs"));

    // 5. Inspect bot stalls, Pip, and Bumble
    let outcome = runtime.run_turn("x stalls").expect("x stalls succeeds");
    assert!(outcome.text().contains("metal stalls"));

    let outcome = runtime.run_turn("x pip").expect("x pip succeeds");
    assert!(outcome.text().contains("canary-yellow"));

    let outcome = runtime.run_turn("x bumble").expect("x bumble succeeds");
    assert!(outcome.text().contains("bulldozer"));

    let outcome = runtime.run_turn("x furnace").expect("x furnace succeeds");
    assert!(outcome.text().contains("FEED THE SUN"));

    // 6. Inspect gate lever (initially closed) and gate itself
    let outcome = runtime.run_turn("x lever").expect("x lever succeeds");
    assert!(outcome.text().contains("CLOSED position"));

    let outcome = runtime.run_turn("x gate").expect("x gate succeeds");
    assert!(outcome.text().contains("lowered shut"));

    // Check feature interactions in gatehouse_lower
    let feature_opts = runtime
        .panel_options(&cinder_core::content::types::PanelDataSource::FeatureInteractions)
        .expect("feature panel options");
    let titles: Vec<&str> = feature_opts.iter().map(|o| o.title.as_str()).collect();
    assert!(
        titles.contains(&"Pull lever to open gate"),
        "options should contain 'Pull lever to open gate': {titles:?}"
    );
    assert!(
        titles.contains(&"Order Pip to weld the gate"),
        "options should contain 'Order Pip to weld the gate': {titles:?}"
    );

    // 7. Verify gate is closed: trying to go outside fails
    let outcome = runtime.run_turn("go outside").expect("turn executes");
    assert_eq!(runtime.current_room_id().unwrap(), "gatehouse_lower");
    assert!(
        outcome.text().contains("can't go")
            || outcome.text().contains("cannot go")
            || outcome
                .text()
                .contains("You can't go to outside from here.")
    );

    // 8. Pull lever to open the gate via action / interaction
    let outcome = runtime.run_turn("open gate").expect("open gate succeeds");
    assert!(outcome.text().contains("iron gate slowly lifts open"));

    // 9. Now go outside succeeds!
    let outcome = runtime.run_turn("go outside").expect("go outside succeeds");
    assert_eq!(runtime.current_room_id().unwrap(), "exterior_gate");
    assert!(outcome.text().contains("Outside the Gate"));

    // 10. Inspect portcullis from outside (shows raised)
    let outcome = runtime.run_turn("x gate").expect("x gate succeeds");
    assert!(outcome.text().contains("raised up"));

    // 11. Walk into the ditch and out to the mist
    runtime.run_turn("go into the ditch").expect("go ditch");
    assert_eq!(runtime.current_room_id().unwrap(), "exterior_ditch");

    runtime.run_turn("go into the mist").expect("go mist");
    assert_eq!(runtime.current_room_id().unwrap(), "exterior_mist");

    let outcome = runtime.run_turn("x ground").expect("x ground");
    assert!(outcome.text().contains("frozen dirt"));

    let outcome = runtime.run_turn("x stalker").expect("x stalker");
    assert!(outcome.text().contains("Alpha Slime Stalker"));

    // 12. Walk back inside through the open gate
    runtime
        .run_turn("go back to the ditch")
        .expect("go back ditch");
    runtime
        .run_turn("go toward the wall")
        .expect("go back gate");
    runtime.run_turn("go inside").expect("go back inside");
    assert_eq!(runtime.current_room_id().unwrap(), "gatehouse_lower");

    // 13. Push the lever to close the gate
    let outcome = runtime.run_turn("close gate").expect("close gate succeeds");
    assert!(outcome.text().contains("iron gate crashes down"));

    // 14. Verify gate is closed again
    let outcome = runtime.run_turn("x lever").expect("x lever");
    assert!(outcome.text().contains("CLOSED position"));

    // 15. Go back upstairs to the battlement
    runtime.run_turn("go upstairs").expect("go upstairs");
    assert_eq!(runtime.current_room_id().unwrap(), "watchtower_top");
}

#[test]
fn soma_alien_wave_advances_toward_gate() {
    let pack = load_named_pack("soma", Some("en")).expect("soma loads");
    let runtime = CinderRuntime::new(pack, false).expect("runtime starts");

    let state = runtime.export_state().expect("state");
    assert_eq!(
        state.actor_room_id("slime_stalker", "exterior_mist"),
        "exterior_mist"
    );
    assert_eq!(
        state.actor_room_id("slime_mite_1", "exterior_mist"),
        "exterior_mist"
    );
    assert_eq!(
        state.actor_room_id("slime_mite_2", "exterior_mist"),
        "exterior_mist"
    );

    // Player takes their first turn (e.g. looking around), setting turn_number to 1
    runtime.run_turn("look").expect("initial look");

    // First tick: aliens advance from exterior_mist to exterior_ditch
    let _tick1 = runtime.run_tick().expect("tick 1 succeeds");
    let state = runtime.export_state().expect("state");
    assert_eq!(
        state.actor_room_id("slime_stalker", "exterior_mist"),
        "exterior_ditch"
    );
    assert_eq!(
        state.actor_room_id("slime_mite_1", "exterior_mist"),
        "exterior_ditch"
    );
    assert_eq!(
        state.actor_room_id("slime_mite_2", "exterior_mist"),
        "exterior_ditch"
    );

    // Second tick: aliens advance from exterior_ditch to exterior_gate
    let _tick2 = runtime.run_tick().expect("tick 2 succeeds");
    let state = runtime.export_state().expect("state");
    assert_eq!(
        state.actor_room_id("slime_stalker", "exterior_mist"),
        "exterior_gate"
    );
    assert_eq!(
        state.actor_room_id("slime_mite_1", "exterior_mist"),
        "exterior_gate"
    );
    assert_eq!(
        state.actor_room_id("slime_mite_2", "exterior_mist"),
        "exterior_gate"
    );

    // Third tick: aliens remain at exterior_gate because gate is closed
    let _tick3 = runtime.run_tick().expect("tick 3 succeeds");
    let state = runtime.export_state().expect("state");
    assert_eq!(
        state.actor_room_id("slime_stalker", "exterior_mist"),
        "exterior_gate"
    );
}

#[test]
fn soma_combat_narration_renders() {
    let pack = load_named_pack("soma", Some("en")).expect("soma loads");
    let runtime = CinderRuntime::new(pack, false).expect("runtime starts");

    // Move player downstairs, open gate, and walk outside to the mist where the stalker is
    runtime.run_turn("go downstairs").expect("downstairs");
    runtime.run_turn("open gate").expect("open gate");
    runtime.run_turn("go outside").expect("outside");
    runtime.run_turn("go into the ditch").expect("ditch");
    runtime.run_turn("go into the mist").expect("mist");

    // Run tick: stalker strikes the player in the same room
    let tick = runtime.run_tick().expect("tick executes");
    let text = tick
        .lines
        .iter()
        .map(|l| l.text.as_str())
        .collect::<Vec<_>>()
        .join(" ");
    assert!(
        text.contains("Warning!") && text.contains("strikes you!"),
        "battle narration should appear in narrative text: {text}"
    );
}

#[test]
fn soma_player_attack_and_party_reactions_work() {
    let pack = load_named_pack("soma", Some("en")).expect("soma loads");
    let runtime = CinderRuntime::new(pack, false).expect("runtime starts");

    // 1. Move to gatehouse_lower
    runtime.run_turn("go downstairs").expect("downstairs");

    // 2. Order Pip and Bumble to follow Soma
    let pip_follow = runtime
        .run_turn("order pip follow")
        .expect("order pip follow");
    assert!(pip_follow.text().contains("Pip"));
    let bumble_follow = runtime
        .run_turn("order bumble follow")
        .expect("order bumble follow");
    assert!(bumble_follow.text().contains("Bumble"));

    // 3. Open gate and walk out to mist
    runtime.run_turn("open gate").expect("open gate");
    runtime.run_turn("go outside").expect("outside");
    runtime.run_turn("go into the ditch").expect("ditch");
    runtime.run_turn("go into the mist").expect("mist");

    // Verify bots followed Soma to exterior_mist
    let state = runtime.export_state().expect("state");
    assert_eq!(state.actor_room_id("bot_pip", ""), "exterior_mist");
    assert_eq!(state.actor_room_id("bot_bumble", ""), "exterior_mist");

    // 4. Soma attacks the stalker using the action bar / player command
    let attack_outcome = runtime.run_turn("attack stalker").expect("attack succeeds");
    let attack_text = attack_outcome.text();
    assert!(
        attack_text.contains("Direct hit on Alpha Slime Stalker"),
        "attack should hit stalker: {attack_text}"
    );
    assert!(
        attack_text.contains("strikes alongside you"),
        "following bot should strike alongside Soma: {attack_text}"
    );

    // 5. Hostile turn / tick: stalker attacks Soma
    let tick = runtime.run_tick().expect("hostile tick");
    let tick_text = tick
        .lines
        .iter()
        .map(|l| l.text.as_str())
        .collect::<Vec<_>>()
        .join(" ");

    // Under follow, when player is attacked or takes damage, bots counterattack or intercept
    assert!(
        tick_text.contains("counter-attacks") || tick_text.contains("intercepts"),
        "party reactions (counterattack/intercept) should trigger: {tick_text}"
    );
}

#[test]
fn soma_pip_healer_repairs_wounded_ally() {
    let pack = load_named_pack("soma", Some("en")).expect("soma loads");
    let runtime = CinderRuntime::new(pack, false).expect("runtime starts");

    // Move downstairs and have Pip follow Soma
    runtime.run_turn("go downstairs").expect("downstairs");
    runtime
        .run_turn("order pip follow")
        .expect("order pip follow");

    // Open gate and step out to mist with Pip
    runtime.run_turn("open gate").expect("open gate");
    runtime.run_turn("go outside").expect("outside");
    runtime.run_turn("go into the ditch").expect("ditch");
    runtime.run_turn("go into the mist").expect("mist");

    // Slime strikes Soma in mist, causing Soma to take damage
    let tick = runtime.run_tick().expect("hostile tick");
    let tick_text = tick
        .lines
        .iter()
        .map(|l| l.text.as_str())
        .collect::<Vec<_>>()
        .join(" ");

    // Since Soma is wounded and Pip is a healer in the room,
    // Pip's healer reaction (`combat.party_support`) triggers after hostile damage.
    assert!(
        tick_text.contains("performs rapid repairs on"),
        "Pip should heal wounded ally: {tick_text}"
    );
}

#[test]
fn soma_bumble_tanks_and_counters_when_guarding() {
    let pack = load_named_pack("soma", Some("en")).expect("soma loads");
    let runtime = CinderRuntime::new(pack, false).expect("runtime starts");

    // Move downstairs where Bumble is stationed under guard
    runtime.run_turn("go downstairs").expect("downstairs");

    // Order Bumble to follow into mist, then guard there
    runtime
        .run_turn("order bumble follow")
        .expect("bumble follow");
    runtime.run_turn("open gate").expect("open gate");
    runtime.run_turn("go outside").expect("outside");
    runtime.run_turn("go into the ditch").expect("ditch");
    runtime.run_turn("go into the mist").expect("mist");

    // Station Bumble to guard exterior_mist
    runtime
        .run_turn("order bumble guard")
        .expect("bumble guard");

    // Stalker attacks: hostiles prioritize attacking the guard holding the room
    let tick = runtime.run_tick().expect("hostile tick");
    let tick_text = tick
        .lines
        .iter()
        .map(|l| l.text.as_str())
        .collect::<Vec<_>>()
        .join(" ");

    // Bumble draws the hostile strike and retaliates with Heavy Slam
    assert!(
        tick_text.contains("lashes out at Bumble"),
        "hostile should target guarding Bumble: {tick_text}"
    );
    assert!(
        tick_text.contains("Bumble counter-attacks, striking Alpha Slime Stalker"),
        "Bumble should counterattack attacker: {tick_text}"
    );
}

#[test]
fn soma_equipment_stats_and_unequip_drop_attack_and_defense() {
    let pack = load_named_pack("soma", Some("en")).expect("soma loads");
    let runtime = CinderRuntime::new(pack.clone(), false).expect("runtime starts");

    // 1. Verify Soma starts with solar_zapper in weapon slot and force_shield in off-hand slot
    let state = runtime.export_state().expect("state");
    assert_eq!(
        state.inventory.equipment.get("weapon").map(String::as_str),
        Some("solar_zapper")
    );
    assert_eq!(
        state
            .inventory
            .equipment
            .get("off-hand")
            .map(String::as_str),
        Some("force_shield")
    );

    // Initial attack with zapper: strength (1) + weapon bonus (5) = 6
    assert_eq!(state.actor_combat_attack(&pack, "player"), 6);
    // Initial defense with force shield: endurance (0) + off-hand bonus (4) = 4
    assert_eq!(state.actor_combat_defense(&pack, "player"), 4);

    // 2. Unequip zapper: attack drops significantly from 6 to 1!
    let unequip_zapper = runtime.run_turn("unequip zapper").expect("unequip zapper");
    assert!(unequip_zapper.text().contains("Solar Zapper"));
    let state = runtime.export_state().expect("state");
    assert_eq!(state.actor_combat_attack(&pack, "player"), 1);
    assert_eq!(state.inventory.equipment.get("weapon"), None);
    assert_eq!(state.item_count("solar_zapper"), 1);

    // 3. Unequip shield: defense drops significantly from 4 to 0!
    let unequip_shield = runtime.run_turn("unequip shield").expect("unequip shield");
    assert!(unequip_shield.text().contains("Force Shield"));
    let state = runtime.export_state().expect("state");
    assert_eq!(state.actor_combat_defense(&pack, "player"), 0);
    assert_eq!(state.inventory.equipment.get("off-hand"), None);
    assert_eq!(state.item_count("force_shield"), 1);

    // 4. Re-equip both: stats restore back to 6 and 4
    let equip_zapper = runtime.run_turn("equip zapper").expect("equip zapper");
    assert!(equip_zapper.text().contains("Solar Zapper"));
    let equip_shield = runtime.run_turn("equip shield").expect("equip shield");
    assert!(equip_shield.text().contains("Force Shield"));

    let state = runtime.export_state().expect("state");
    assert_eq!(state.actor_combat_attack(&pack, "player"), 6);
    assert_eq!(state.actor_combat_defense(&pack, "player"), 4);
}

#[test]
fn soma_aliens_breach_gatehouse_when_gate_open_and_detonate_failsafe() {
    let pack = load_named_pack("soma", Some("en")).expect("soma loads");
    let runtime = CinderRuntime::new(pack, false).expect("runtime starts");

    // 1. Initial look so turn > 0
    runtime.run_turn("look").expect("initial look");

    // 2. Advance alien wave to exterior_gate (2 ticks: mist -> ditch -> gate)
    runtime.run_tick().expect("tick 1 to ditch");
    runtime.run_tick().expect("tick 2 to gate");

    let state = runtime.export_state().expect("state");
    assert_eq!(
        state.actor_room_id("slime_stalker", "exterior_mist"),
        "exterior_gate"
    );

    // 3. Soma goes downstairs and opens the gate
    runtime.run_turn("go downstairs").expect("downstairs");
    let open_gate = runtime.run_turn("open gate").expect("open gate");
    assert!(open_gate.text().contains("lifts open"));

    // 4. Tick occurs: alien moves from exterior_gate into gatehouse_lower through the open gate
    let tick = runtime.run_tick().expect("tick into gatehouse");
    let tick_text = tick
        .lines
        .iter()
        .map(|l| l.text.as_str())
        .collect::<Vec<_>>()
        .join(" ");

    // The fail-safe breach detonation message triggers immediately!
    assert!(
        tick_text.contains("PERIMETER BREACH DETECTED. ZERO-TOLERANCE PROTOCOL ENGAGED"),
        "fail-safe detonation should be announced: {tick_text}"
    );

    let state = runtime.export_state().expect("state");
    assert_eq!(
        state.phase,
        GamePhase::GameEnded,
        "Zero-Tolerance purge ends the game"
    );
}

#[test]
fn soma_hostiles_batter_closed_gate_and_collapse_it() {
    let pack = load_named_pack("soma", Some("en")).expect("soma loads");
    let runtime = CinderRuntime::new(pack.clone(), false).expect("runtime starts");

    // Initial look
    runtime.run_turn("look").expect("look");

    // Tick 1: aliens move from exterior_mist to exterior_ditch. Gate remains at 100%.
    runtime.run_tick().expect("tick 1 to ditch");
    let state = runtime.export_state().expect("state");
    assert_eq!(state.actor_stat("player", "gate"), 100);

    // Tick 2: aliens arrive at exterior_gate. Gate remains at 100%.
    runtime.run_tick().expect("tick 2 to gate");
    let state = runtime.export_state().expect("state");
    assert_eq!(state.actor_stat("player", "gate"), 100);

    // Tick 3: 3 hostiles batter the closed gate (stalker str 3 + 2 mites str 2 = 7 damage -> 93%)
    let tick3 = runtime.run_tick().expect("tick 3 batter");
    let tick3_text = tick3
        .lines
        .iter()
        .map(|l| l.text.as_str())
        .collect::<Vec<_>>()
        .join(" ");
    assert!(
        tick3_text.contains("bio-threats batter the exterior bars! (Gate Integrity: 93%)"),
        "gate battering narrated on tick 3: {tick3_text}"
    );
    let state = runtime.export_state().expect("state");
    assert_eq!(state.actor_stat("player", "gate"), 93);

    // Tick 4: 3 hostiles batter the closed gate again (7 damage -> 86%)
    let tick4 = runtime.run_tick().expect("tick 4 batter");
    let tick4_text = tick4
        .lines
        .iter()
        .map(|l| l.text.as_str())
        .collect::<Vec<_>>()
        .join(" ");
    assert!(
        tick4_text.contains("bio-threats batter the exterior bars! (Gate Integrity: 86%)"),
        "gate battering continues on tick 4: {tick4_text}"
    );

    let state = runtime.export_state().expect("state");
    assert_eq!(state.actor_stat("player", "gate"), 86);

    // Now test catastrophic collapse: lower gate durability close to zero (86 - 81 = 5)
    let mut manual_state = runtime.export_state().expect("state");
    manual_state
        .adjust_actor_stat(&pack, "player", "gate", -81)
        .expect("adjust gate to 5");
    let runtime_damaged =
        CinderRuntime::from_state(pack, manual_state, false).expect("runtime damaged");

    // Hostiles strike again, dealing 7 damage which exceeds remaining 5 HP!
    let breach_tick = runtime_damaged.run_tick().expect("breach tick");
    let breach_text = breach_tick
        .lines
        .iter()
        .map(|l| l.text.as_str())
        .collect::<Vec<_>>()
        .join(" ");

    assert!(
        breach_text.contains("CRUNCH! The iron gate's hydraulic pistons buckle"),
        "gate destruction narrated: {breach_text}"
    );
    assert!(
        breach_text.contains("ZERO-TOLERANCE PROTOCOL ENGAGED"),
        "breach fail-safe triggers on gate destruction: {breach_text}"
    );

    let final_state = runtime_damaged.export_state().expect("final state");
    assert_eq!(final_state.actor_stat("player", "gate"), 0);
    assert_eq!(final_state.phase, GamePhase::GameEnded);
}
