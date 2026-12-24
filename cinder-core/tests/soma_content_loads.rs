use cinder_core::content::types::ContentPack;
use cinder_core::engine::runtime::CinderRuntime;
use cinder_core::engine::state::{GamePhase, WorldState, display_actor_name};
use cinder_core::loader::load_named_pack;

fn new_soma() -> (ContentPack, CinderRuntime) {
    let pack = load_named_pack("soma", Some("en")).expect("soma pack loads");
    let runtime = CinderRuntime::new(pack.clone(), false).expect("soma runtime initializes");
    (pack, runtime)
}

fn carried_count(state: &WorldState, item_id: &str) -> u32 {
    state
        .inventory
        .player_inventory
        .get(item_id)
        .copied()
        .unwrap_or(0)
}

fn finish_morning_prep(runtime: &CinderRuntime) {
    runtime.run_turn("do cadet_desk:water_seedling").unwrap();
    runtime.run_turn("go downstairs").unwrap();
    runtime.run_turn("do iron_gate:weld_gate").unwrap();
    runtime.run_turn("pull lever").unwrap();
    runtime.run_turn("go outside").unwrap();
    runtime.run_turn("go into the ditch").unwrap();
    runtime.run_turn("take all husks").unwrap();
    runtime.run_turn("go south").unwrap();
    runtime.run_turn("go inside").unwrap();
    runtime.run_turn("push lever").unwrap();
    runtime
        .run_turn("do reclamation_furnace:burn_all_husks")
        .unwrap();
}

#[test]
fn soma_pack_loads_and_validates_en() {
    let pack = load_named_pack("soma", Some("en")).expect("soma pack failed to load for en");
    assert_eq!(pack.rooms.len(), 7, "soma: expected 7 rooms");
    assert_eq!(pack.maps.len(), 2, "soma: expected 2 maps");
    assert_eq!(pack.actors.len(), 7, "soma: expected 7 actors");
    assert_eq!(pack.items.len(), 15, "soma: expected 15 items");
    assert_eq!(pack.waves.controllers().len(), 2, "soma: expected 2 waves");
    assert!(pack.sequence("protocol_zero_countdown").is_some());
}

#[test]
fn soma_act1_morning_prep_and_batch_furnace_starts_wave_1() {
    let (pack, runtime) = new_soma();

    let water = runtime.run_turn("do cadet_desk:water_seedling").unwrap();
    assert!(water.text().contains("melt"));

    runtime.run_turn("go downstairs").unwrap();
    let weld = runtime.run_turn("do iron_gate:weld_gate").unwrap();
    assert!(weld.text().contains("100%"));
    assert_eq!(
        runtime
            .export_state()
            .unwrap()
            .feature_integrity(&pack, "exterior_gate", "iron_gate"),
        100
    );

    runtime.run_turn("pull lever").unwrap();
    runtime.run_turn("go outside").unwrap();
    runtime.run_turn("go into the ditch").unwrap();
    let take = runtime.run_turn("take all husks").unwrap();
    assert!(take.text().contains("Slime Mite Husk ×2"));

    runtime.run_turn("go south").unwrap();
    runtime.run_turn("go inside").unwrap();
    runtime.run_turn("push lever").unwrap();

    // Carrying 2 identical husks must surface 1 batch option + 1 single option (no duplicate rows)
    let interact_opts = runtime
        .panel_options(&cinder_core::content::types::PanelDataSource::FeatureInteractions)
        .unwrap();
    let furnace_opts: Vec<_> = interact_opts
        .iter()
        .filter(|o| o.id.starts_with("reclamation_furnace:"))
        .collect();
    assert_eq!(
        furnace_opts.len(),
        2,
        "Expected 1 batch + 1 single furnace option for 2 identical husks, got: {furnace_opts:?}"
    );
    assert_eq!(furnace_opts[0].title, "Feed all husks into furnace");
    assert_eq!(furnace_opts[1].title, "Feed Slime Mite Husk into furnace");

    let burn = runtime
        .run_turn("do reclamation_furnace:burn_all_husks")
        .unwrap();
    assert!(burn.text().contains("You heave all 2 frozen husks"));

    let state = runtime.export_state().unwrap();
    assert_eq!(state.story_vars.get("mission_0_completed"), Some("true"));
    assert_eq!(carried_count(&state, "solar_spark_mine"), 2);
    assert_eq!(carried_count(&state, "bot_repair_kit"), 1);

    let wave1_hostiles: Vec<_> = state
        .actors
        .spawned_actors
        .keys()
        .filter(|id| !state.actor_is_defeated(id, "hp"))
        .collect();
    assert_eq!(wave1_hostiles.len(), 2, "Wave 1 spawns 2 Slime Sprouts");
}

#[test]
fn soma_mine_clears_wave_1_and_drops_supply_pod() {
    let (pack, runtime) = new_soma();
    finish_morning_prep(&runtime);

    runtime.run_turn("pull lever").unwrap();
    runtime.run_turn("go outside").unwrap();
    runtime.run_turn("go into the ditch").unwrap();
    let armed = runtime.run_turn("arm solar_spark_mine").unwrap();
    assert!(armed.text().contains("Solar Spark Mine"));

    runtime.run_turn("go south").unwrap();
    runtime.run_turn("go inside").unwrap();
    runtime.run_turn("push lever").unwrap();
    runtime.run_turn("go upstairs").unwrap();

    // Advance ticks so Wave 1 Slime Sprouts march into the ditch mine, then snipe any survivor
    let mut cleared = false;
    let mut saw_klaxon_quote = false;
    for _ in 0..12 {
        let tick_out = runtime.run_tick().unwrap();
        if tick_out.lines.iter().any(|l| {
            l.speaker.as_deref() == Some("Loudspeaker Klaxon") && l.text.contains("SECTOR CLEAR")
        }) {
            saw_klaxon_quote = true;
        }
        if runtime
            .export_state()
            .unwrap()
            .story_vars
            .get("wave_completed_wave_1")
            == Some("true")
        {
            cleared = true;
            break;
        }
        let snipe_out = runtime.run_turn("snipe slime sprout").unwrap();
        if snipe_out.lines.iter().any(|l| {
            l.speaker.as_deref() == Some("Loudspeaker Klaxon") && l.text.contains("SECTOR CLEAR")
        }) {
            saw_klaxon_quote = true;
        }
        let _ = runtime.run_tick();
        let _ = runtime.run_tick();
        if runtime
            .export_state()
            .unwrap()
            .story_vars
            .get("wave_completed_wave_1")
            == Some("true")
        {
            cleared = true;
            break;
        }
    }
    assert!(
        cleared,
        "Mine + roof sniping should wipe Wave 1 sprouts and complete wave_1"
    );
    assert!(
        saw_klaxon_quote,
        "Post-Wave 1 Loudspeaker Klaxon lines must render with speaker quote style"
    );

    let state = runtime.export_state().unwrap();
    assert_eq!(
        state
            .feature_state(&pack, "watchtower_top", "supply_drop_pod")
            .as_deref(),
        Some("dropped")
    );
    assert!(
        state
            .active_objective_stage_ids
            .contains(&"act2_scout_shelter".to_string())
    );

    let opened = runtime
        .run_turn("do supply_drop_pod:open_supply_pod")
        .unwrap();
    assert!(opened.text().contains("2 Solar Spark Mines"));
    assert_eq!(
        carried_count(&runtime.export_state().unwrap(), "solar_spark_mine"),
        3
    );
}

#[test]
fn soma_snipe_hits_hostiles_from_watchtower_top() {
    let (_pack, runtime) = new_soma();
    finish_morning_prep(&runtime);
    runtime.run_turn("go upstairs").unwrap();

    let snipe = runtime.run_turn("snipe slime sprout").unwrap();
    assert!(
        snipe.text().contains("Direct hit on Slime Sprout"),
        "expected snipe hit narration, got: {}",
        snipe.text()
    );
    let cd = runtime.run_turn("snipe slime sprout").unwrap();
    assert!(
        cd.text().contains("recharging"),
        "snipe should have a 1-turn cooldown, got: {}",
        cd.text()
    );
}

#[test]
fn soma_bumble_comfort_scene_and_repair_kit_heal() {
    let (pack, runtime) = new_soma();
    runtime.run_turn("go downstairs").unwrap();

    let mut state = runtime.export_state().unwrap();
    let _ = state.adjust_actor_stat(&pack, "bot_bumble", "hp", -15);
    state.add_item("bot_repair_kit");
    let runtime = CinderRuntime::from_state(pack, state, false).unwrap();

    runtime.run_turn("go upstairs").unwrap();
    let scene = runtime.run_turn("go downstairs").unwrap();
    let text = scene.text();
    assert!(text.contains("Sam... hold on, please..."), "got: {text}");
    assert!(text.contains("I'm alright, Toby..."), "got: {text}");
    assert!(text.contains("scrambled frequency bleed"), "got: {text}");

    let heal = runtime.run_turn("give bot_repair_kit to bumble").unwrap();
    assert!(
        heal.text().contains("+25 HP")
            || runtime
                .export_state()
                .unwrap()
                .actor_stat("bot_bumble", "hp")
                >= 25,
        "expected repair kit to restore Bumble HP, got: {}",
        heal.text()
    );
}

#[test]
fn soma_protocol_zero_triggers_on_open_gatehouse_breach() {
    let (_pack, runtime) = new_soma();
    finish_morning_prep(&runtime);

    runtime.run_turn("pull lever").unwrap();
    let mut breached = false;
    for _ in 0..16 {
        let out = runtime.run_tick().unwrap();
        let st = runtime.export_state().unwrap();
        if out.text().contains("PROTOCOL ZERO ENGAGED")
            || st.phase == GamePhase::GameEnded
            || st.actor_stat("player", "hp") <= 0
        {
            breached = true;
            break;
        }
    }
    assert!(
        breached,
        "Hostile entering open gatehouse_lower must trigger Protocol Zero"
    );
}

#[test]
fn soma_full_chapter_1_playthrough_act1_to_act4_escape_ending() {
    let (pack, runtime) = new_soma();

    // --- ACT 1: Morning Prep -> Wave 1 ---
    finish_morning_prep(&runtime);
    assert!(
        !runtime.consume_pending_paced_reveal().unwrap(),
        "Combat wave starts must never be paced"
    );
    runtime.run_turn("go upstairs").unwrap();
    for _ in 0..12 {
        if runtime
            .export_state()
            .unwrap()
            .story_vars
            .get("wave_completed_wave_1")
            == Some("true")
        {
            break;
        }
        let _ = runtime.run_turn("snipe slime sprout");
        let _ = runtime.run_tick();
        let _ = runtime.run_tick();
    }
    assert_eq!(
        runtime
            .export_state()
            .unwrap()
            .story_vars
            .get("wave_completed_wave_1"),
        Some("true")
    );
    assert!(
        runtime.consume_pending_paced_reveal().unwrap(),
        "Safe post-Wave-1 debrief (act2_scout_shelter) must be paced"
    );

    // --- ACT 2: Supply Pod -> Mine Ditch -> Crack #1 -> Shelter Diary -> Wave 2 ---
    runtime
        .run_turn("do supply_drop_pod:open_supply_pod")
        .unwrap();
    runtime.run_turn("go downstairs").unwrap();
    runtime.run_turn("pull lever").unwrap();
    runtime.run_turn("go outside").unwrap();
    let _ = runtime.run_turn("x husk");
    runtime.run_turn("go into the ditch").unwrap();
    let _ = runtime.run_turn("x husk");
    runtime.run_turn("arm solar_spark_mine").unwrap();
    runtime.run_turn("go into the mist").unwrap();
    let _ = runtime.run_turn("x husk");

    assert_eq!(
        runtime
            .export_state()
            .unwrap()
            .story_vars
            .get("clue_husk_found"),
        Some("true"),
        "Inspecting a fallen Wave 1 husk along the approach should trigger Crack #1"
    );

    runtime.run_turn("go west").unwrap();
    assert_eq!(
        runtime.export_state().unwrap().current_room_id,
        "makeshift_shelter"
    );
    runtime.run_turn("x coat").unwrap();
    runtime.run_turn("take diary").unwrap();
    assert_eq!(
        runtime
            .export_state()
            .unwrap()
            .story_vars
            .get("shelter_investigated"),
        Some("true")
    );

    // Return to Watchtower 7 -> triggers Wave 2!
    runtime.run_turn("go east").unwrap();
    runtime.run_turn("go south").unwrap();
    runtime.run_turn("go south").unwrap();
    runtime.run_turn("go inside").unwrap();
    assert_eq!(
        runtime
            .export_state()
            .unwrap()
            .story_vars
            .get("wave_2_triggered"),
        Some("true")
    );
    assert!(
        !runtime.consume_pending_paced_reveal().unwrap(),
        "Wave 2 combat start must never be paced"
    );
    runtime.run_turn("push lever").unwrap();
    runtime.run_turn("go upstairs").unwrap();

    // Advance ticks and snipe Wave 2 (1 mine in ditch + roof sniping clears all 3)
    for _ in 0..16 {
        let _ = runtime.run_tick();
        if runtime
            .export_state()
            .unwrap()
            .story_vars
            .get("wave_completed_wave_2")
            == Some("true")
        {
            break;
        }
        let _ = runtime.run_turn("snipe slime stalker");
        let _ = runtime.run_turn("snipe slime sprout");
        let _ = runtime.run_tick();
        let _ = runtime.run_tick();
        if runtime
            .export_state()
            .unwrap()
            .story_vars
            .get("wave_completed_wave_2")
            == Some("true")
        {
            break;
        }
    }
    assert_eq!(
        runtime
            .export_state()
            .unwrap()
            .story_vars
            .get("wave_completed_wave_2"),
        Some("true"),
        "Armed mine in ditch should clear Wave 2 and unlock Signal Clearing"
    );
    assert!(
        runtime.consume_pending_paced_reveal().unwrap(),
        "Safe post-Wave-2 directive (act3_signal_clearing) must be paced"
    );

    // --- ACT 3: Signal Clearing -> Resistance Scientist Shutoff & Blackout ---
    runtime.run_turn("go downstairs").unwrap();
    runtime.run_turn("pull lever").unwrap();
    runtime.run_turn("go outside").unwrap();
    runtime.run_turn("go into the ditch").unwrap();
    runtime.run_turn("go into the mist").unwrap();
    runtime.run_turn("go north").unwrap();
    assert_eq!(
        runtime.export_state().unwrap().current_room_id,
        "signal_clearing"
    );

    let shutoff = runtime
        .run_turn("do rogue_beacon:confront_scientist")
        .unwrap();
    let shutoff_text = shutoff.text();
    assert!(shutoff_text.contains("Kenji and Keiko"), "{shutoff_text}");
    assert!(
        runtime.consume_pending_paced_reveal().unwrap(),
        "Act 3 Scientist confrontation + blackout must be paced"
    );

    let blackout_movie = runtime
        .consume_pending_projector_sequence()
        .unwrap()
        .expect("loyalty_chip_blackout movie must be queued on shutoff");
    assert_eq!(blackout_movie.id, "loyalty_chip_blackout");
    assert_eq!(blackout_movie.frames.len(), 2);
    assert!(pack.opening.paced, "Soma opening intro must be paced");

    let post_movie_lines = runtime.consume_pending_projector_narrative_lines().unwrap();
    assert!(
        post_movie_lines
            .iter()
            .any(|l| l.contains("Scientist is already gone")),
        "Post-blackout lines should reveal the Scientist is gone: {post_movie_lines:?}"
    );
    let parsed_note = post_movie_lines
        .iter()
        .map(cinder_core::engine::narrative::NarrativeLine::from_authored_text)
        .find(|l| l.kind == cinder_core::engine::narrative::NarrativeLineKind::Note)
        .expect("Folded Note must parse as NarrativeLineKind::Note");
    assert_eq!(parsed_note.speaker.as_deref(), Some("Folded Note"));

    let awakened = runtime.export_state().unwrap();
    assert_eq!(awakened.story_vars.get("soma_awakened"), Some("true"));
    assert_eq!(carried_count(&awakened, "scientist_note"), 1);
    assert_eq!(
        awakened
            .actors
            .actor_room_overrides
            .get("resistance_scientist")
            .map(String::as_str),
        Some("")
    );
    assert_eq!(
        display_actor_name(&awakened, pack.actor("bot_pip").unwrap()),
        "Toby"
    );
    assert_eq!(
        display_actor_name(&awakened, pack.actor("bot_bumble").unwrap()),
        "Sam"
    );

    // --- ACT 4: Lonely Walk Back -> Unmasking & Countdown -> Free & Escape ---
    runtime.run_turn("go south").unwrap();
    let ditch_walk = runtime.run_turn("go south").unwrap();
    assert!(
        ditch_walk.text().contains("killing ditch")
            || ditch_walk.text().contains("patched winter coats"),
        "Expected unfiltered ditch description, got: {}",
        ditch_walk.text()
    );
    runtime.run_turn("go south").unwrap();
    let unmask = runtime.run_turn("go inside").unwrap();
    assert!(
        unmask.text().contains("My name is Toby")
            && unmask.text().contains("I'm Sam")
            && unmask.text().contains("PROTOCOL ZERO INITIATED"),
        "Expected unmasking & Protocol Zero arming, got: {}",
        unmask.text()
    );
    assert!(
        runtime.consume_pending_paced_reveal().unwrap(),
        "Act 4 Toby & Sam unmasking must be paced"
    );
    assert_eq!(
        runtime
            .export_state()
            .unwrap()
            .story_vars
            .get("protocol_zero_armed"),
        Some("true")
    );

    runtime.run_turn("do gear_locker:take_collar_key").unwrap();
    let freed = runtime.run_turn("do bot_stalls:unlock_collars").unwrap();
    assert!(freed.text().contains("We're loose!"), "{}", freed.text());
    assert_eq!(
        runtime
            .export_state()
            .unwrap()
            .story_vars
            .get("prisoners_freed"),
        Some("true")
    );

    let escape = runtime.run_turn("go outside").unwrap();
    assert!(
        escape.text().contains("You did good, Soma"),
        "{}",
        escape.text()
    );
    assert!(
        !escape.text().contains("PROTOCOL ZERO"),
        "Protocol Zero klaxon must not speak after Watchtower 7 explodes: {}",
        escape.text()
    );
    assert!(
        runtime.consume_pending_paced_reveal().unwrap(),
        "Chapter 1 ending must be paced"
    );
    let final_state = runtime.export_state().unwrap();
    assert_eq!(final_state.story_vars.get("soma_escaped"), Some("true"));
    assert_eq!(final_state.phase, GamePhase::GameEnded);
}

#[test]
fn soma_act4_protocol_zero_countdown_detonates_if_player_stalls() {
    let (pack, runtime) = new_soma();
    let mut state = runtime.export_state().unwrap();
    state
        .story_vars
        .set_unchecked("wave_completed_wave_2", "true");
    state.active_objective_stage_ids = vec!["act3_signal_clearing".into()];
    state.current_room_id = "signal_clearing".into();
    let _ = state.set_feature_state(&pack, "gatehouse_lower", "gate_lever", "open");
    let runtime = CinderRuntime::from_state(pack, state, false).unwrap();

    runtime
        .run_turn("do rogue_beacon:confront_scientist")
        .unwrap();
    runtime.run_turn("go south").unwrap();
    runtime.run_turn("go south").unwrap();
    runtime.run_turn("go south").unwrap();
    runtime.run_turn("go inside").unwrap();

    // Stall for 8 advancing turns inside gatehouse without escaping -> Protocol Zero detonates
    let mut detonated = false;
    for i in 0..8 {
        let cmd = if i % 2 == 0 {
            "push lever"
        } else {
            "pull lever"
        };
        let out = runtime.run_turn(cmd).unwrap();
        let st = runtime.export_state().unwrap();
        if out.text().contains("PURGING WATCHTOWER 7") || st.actor_stat("player", "hp") <= 0 {
            detonated = true;
            break;
        }
    }
    assert!(
        detonated,
        "Stalling through the Protocol Zero countdown must detonate Watchtower 7"
    );
}

#[test]
fn soma_equipment_stats_and_clock_behavior() {
    let (pack, runtime) = new_soma();
    let state = runtime.export_state().unwrap();

    assert_eq!(state.actor_combat_attack(&pack, "player"), 6);
    assert_eq!(state.actor_combat_defense(&pack, "player"), 4);

    let start_secs = state.clock.current_time_seconds;
    runtime.run_turn("look").unwrap();
    runtime.run_turn("go downstairs").unwrap();
    assert_eq!(
        runtime.export_state().unwrap().clock.current_time_seconds,
        start_secs
    );
}
