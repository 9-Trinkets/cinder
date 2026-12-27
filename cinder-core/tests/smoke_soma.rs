//! Test tier: smoke
//!
//! Critical-path playthrough smoke tests for the `soma` content pack
//! (Act 1 through Act 4 escape ending + Protocol Zero stall failure).

use cinder_core::content::types::ContentPack;
use cinder_core::engine::runtime::CinderRuntime;
use cinder_core::engine::state::{GamePhase, display_actor_name};
use cinder_core::loader::load_named_pack;

fn new_soma() -> (ContentPack, CinderRuntime) {
    let pack = load_named_pack("soma", Some("en")).expect("soma pack loads");
    let runtime = CinderRuntime::new(pack.clone(), false).expect("soma runtime initializes");
    (pack, runtime)
}

fn finish_morning_prep(runtime: &CinderRuntime) {
    for cmd in [
        "do cadet_desk:water_seedling",
        "go downstairs",
        "do iron_gate:weld_gate",
        "pull lever",
        "go outside",
        "go into the ditch",
        "take all husks",
        "go south",
        "go inside",
        "push lever",
        "do reclamation_furnace:burn_all_husks",
    ] {
        runtime.run_turn(cmd).unwrap();
    }
}

fn clear_wave(runtime: &CinderRuntime, story_var: &str, targets: &[&str], max_loops: usize) {
    for _ in 0..max_loops {
        let _ = runtime.run_tick();
        if runtime.export_state().unwrap().story_vars.get(story_var) == Some("true") {
            return;
        }
        for target in targets {
            let _ = runtime.run_turn(&format!("snipe {target}"));
        }
        let _ = runtime.run_tick();
        let _ = runtime.run_tick();
        if runtime.export_state().unwrap().story_vars.get(story_var) == Some("true") {
            return;
        }
    }
}

#[test]
fn soma_full_chapter_1_playthrough_act1_to_act4_escape_ending() {
    let (pack, runtime) = new_soma();

    // Act 1: Morning prep -> Wave 1.
    finish_morning_prep(&runtime);
    assert!(!runtime.consume_pending_paced_reveal().unwrap());
    runtime.run_turn("go upstairs").unwrap();
    clear_wave(&runtime, "wave_completed_wave_1", &["slime sprout"], 12);
    assert_eq!(
        runtime
            .export_state()
            .unwrap()
            .story_vars
            .get("wave_completed_wave_1"),
        Some("true")
    );
    assert!(runtime.consume_pending_paced_reveal().unwrap());

    // Act 2: Supply pod -> mine ditch -> shelter diary -> Wave 2.
    for cmd in [
        "do supply_drop_pod:open_supply_pod",
        "go downstairs",
        "pull lever",
        "go outside",
        "x husk",
        "go into the ditch",
        "x husk",
        "arm solar_spark_mine",
        "go into the mist",
        "x husk",
        "go west",
        "x coat",
        "take diary",
        "go east",
        "go south",
        "go south",
        "go inside",
        "push lever",
        "go upstairs",
    ] {
        let _ = runtime.run_turn(cmd);
    }
    assert_eq!(
        runtime
            .export_state()
            .unwrap()
            .story_vars
            .get("wave_2_triggered"),
        Some("true")
    );
    clear_wave(
        &runtime,
        "wave_completed_wave_2",
        &["slime stalker", "slime sprout"],
        16,
    );
    assert_eq!(
        runtime
            .export_state()
            .unwrap()
            .story_vars
            .get("wave_completed_wave_2"),
        Some("true")
    );

    // Act 3: Signal Clearing -> Resistance Scientist shutoff & blackout.
    for cmd in [
        "go downstairs",
        "pull lever",
        "go outside",
        "go into the ditch",
        "go into the mist",
        "go north",
    ] {
        runtime.run_turn(cmd).unwrap();
    }
    let shutoff = runtime
        .run_turn("do rogue_beacon:confront_scientist")
        .unwrap();
    assert!(shutoff.text().contains("Kenji and Keiko"));
    let movie = runtime
        .consume_pending_projector_sequence()
        .unwrap()
        .expect("loyalty_chip_blackout movie queued");
    assert_eq!(movie.id, "loyalty_chip_blackout");

    let awakened = runtime.export_state().unwrap();
    assert_eq!(awakened.story_vars.get("soma_awakened"), Some("true"));
    assert_eq!(
        display_actor_name(&awakened, pack.actor("bot_pip").unwrap()),
        "Toby"
    );
    assert_eq!(
        display_actor_name(&awakened, pack.actor("bot_bumble").unwrap()),
        "Sam"
    );

    // Act 4: Walk back -> unmasking & Protocol Zero -> free collars & escape.
    for cmd in [
        "go south",
        "go south",
        "go south",
        "go inside",
        "do gear_locker:take_collar_key",
        "do bot_stalls:unlock_collars",
    ] {
        runtime.run_turn(cmd).unwrap();
    }
    let escape = runtime.run_turn("go outside").unwrap();
    assert!(
        escape.text().contains("You did good, Soma"),
        "{}",
        escape.text()
    );
    let final_state = runtime.export_state().unwrap();
    assert_eq!(final_state.story_vars.get("soma_escaped"), Some("true"));
    assert_eq!(final_state.phase, GamePhase::GameEnded);
}

#[test]
fn soma_act4_protocol_zero_detonates_if_player_stalls() {
    let (pack, runtime) = new_soma();
    let mut state = runtime.export_state().unwrap();
    state
        .story_vars
        .set_unchecked("wave_completed_wave_2", "true");
    state.active_objective_stage_ids = vec!["act3_signal_clearing".into()];
    state.current_room_id = "signal_clearing".into();
    let _ = state.set_feature_state(&pack, "gatehouse_lower", "gate_lever", "open");
    let runtime = CinderRuntime::from_state(pack, state, false).unwrap();

    for cmd in [
        "do rogue_beacon:confront_scientist",
        "go south",
        "go south",
        "go south",
        "go inside",
    ] {
        runtime.run_turn(cmd).unwrap();
    }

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
        "stalling through Protocol Zero must detonate Watchtower 7"
    );
}
