//! Test tier: smoke
//!
//! Critical-path playthrough smoke tests for the `layla` content pack
//! (Floor 1 through Floor 6 milestones + `zh-TW` command phrase smoke).

use cinder_core::content::loader::load_named_pack;
use cinder_core::content::types::ContentPack;
use cinder_core::engine::dialogue::ScriptedDialogueGenerator;
use cinder_core::engine::narrative::NarrativeLines;
use cinder_core::engine::reducer::transformations::maybe_apply_transformations;
use cinder_core::engine::runtime::CinderRuntime;
use cinder_core::engine::state::WorldState;
use std::sync::Arc;

fn layla_at(room: &str, setup: impl FnOnce(&ContentPack, &mut WorldState)) -> CinderRuntime {
    let pack = load_named_pack("layla", Some("en")).expect("layla loads");
    let mut state = WorldState::new(&pack);
    state.current_room_id = room.to_string();
    state.clock.turn_number = 1;
    let stats = state
        .combat
        .actor_stats
        .entry("player".to_string())
        .or_default();
    stats.insert("strength".to_string(), 100);
    stats.insert("intelligence".to_string(), 100);
    stats.insert("mp".to_string(), 40);
    setup(&pack, &mut state);
    CinderRuntime::with_dialogue_generator(pack, state, Arc::new(ScriptedDialogueGenerator::new()))
        .expect("runtime creates")
}

#[test]
fn layla_floor1_and_floor2_boss_milestones() {
    // Floor 1: clean Goblin Shaman kill grants shaman-ring and opens Floor 2 trapdoor.
    let f1 = layla_at("r5c5", |_, _| {});
    let shaman = f1.run_turn("attack goblin shaman").unwrap();
    assert!(shaman.text().contains("Clean"), "{}", shaman.text());
    let s1 = f1.export_state().unwrap();
    assert!(s1.has_item("shaman-ring"));
    assert_eq!(s1.story_vars.get("shaman_defeated"), Some("true"));

    f1.run_turn("down").unwrap();
    assert_eq!(f1.current_room_id().unwrap(), "d1c1");

    // Floor 2: Elf King defeat opens Floor 3 descent (oan).
    let f2 = layla_at("d8c5", |_, _| {});
    let king = f2.run_turn("attack elf king").unwrap();
    assert!(
        king.text().contains("The King yields his square"),
        "{}",
        king.text()
    );
    assert_eq!(
        f2.export_state()
            .unwrap()
            .story_vars
            .get("elf_king_defeated"),
        Some("true")
    );
    f2.run_turn("down").unwrap();
    assert_eq!(f2.current_room_id().unwrap(), "oan");
}

#[test]
fn layla_floor4_platform_and_floor5_prisoner_milestones() {
    // Floor 4: Malik defeated unlocks platform -> tracing teleport sigil arms Floor 5 transit.
    let f4 = layla_at("command_bastion", |pack, s| {
        s.story_vars.set_unchecked("malik_defeated", "true");
        s.story_vars.set_unchecked("knows_teleport", "true");
        s.acquire_player_item(pack, "magic-chalk");
    });
    f4.run_turn("go northwest").unwrap();
    assert_eq!(f4.current_room_id().unwrap(), "teleport_platform");
    f4.run_turn("trace teleport sigil").unwrap();
    assert_eq!(
        f4.export_state()
            .unwrap()
            .story_vars
            .get("platform_activated"),
        Some("true")
    );
    f4.run_turn("teleport floor 5").unwrap();
    assert_eq!(f4.current_room_id().unwrap(), "courtyard_center");

    // Floor 5: courtyard cage key frees Astrid & Einar.
    let f5 = layla_at("courtyard_center", |pack, s| {
        s.acquire_player_item(pack, "courtyard-cage-key");
    });
    f5.run_turn("unlock cages").unwrap();
    assert_eq!(
        f5.export_state()
            .unwrap()
            .story_vars
            .get("courtyard_cages_opened"),
        Some("true")
    );
}

#[test]
fn layla_floor6_sanctuary_seer_platform_and_awakening() {
    // Clandestine token arrives on Sanctuary Terrace.
    let entry = layla_at("courtyard_center", |pack, s| {
        s.acquire_player_item(pack, "clandestine-sanctuary-token");
    });
    entry.run_turn("use clandestine-sanctuary-token").unwrap();
    assert_eq!(entry.current_room_id().unwrap(), "sanctuary_terrace");

    // Defeating Dragon wounds Seer Valerius, then defeating him clears the Sanctum.
    let sanctum = layla_at("sanctuary_sanctum", |_, s| {
        s.combat
            .actor_stats
            .entry("sanctuary_dragon".to_string())
            .or_default()
            .insert("hp".to_string(), 1);
    });
    let dragon_out = sanctum.run_turn("attack dragon").unwrap();
    let seer_out = sanctum.run_turn("attack seer valerius").unwrap();
    assert_eq!(
        sanctum
            .export_state()
            .unwrap()
            .story_vars
            .get("seer_defeated"),
        Some("true"),
        "dragon={}\nseer={}",
        dragon_out.text(),
        seer_out.text()
    );

    // Control Hall platform activation after Seer falls + Sakhra -> Siraj awakening.
    let hall = layla_at("sanctuary_control_hall", |pack, s| {
        s.story_vars.set_unchecked("knows_teleport", "true");
        s.story_vars.set_unchecked("seer_defeated", "true");
        s.acquire_player_item(pack, "teleport-sigil");
    });
    hall.run_turn("trace teleport sigil").unwrap();
    let mut s = hall.export_state().unwrap();
    assert_eq!(s.story_vars.get("anchor_floor6_platform"), Some("true"));

    s.story_vars.set_unchecked("awakened:sakhra", "true");
    let mut lines = NarrativeLines::default();
    assert!(maybe_apply_transformations(
        &mut s,
        hall.content(),
        "sakhra",
        &mut lines
    ));
    assert_eq!(
        s.actor_display_name(hall.content(), "sakhra").as_deref(),
        Some("Siraj")
    );
}

#[test]
fn layla_zh_tw_cage_unlock_smoke() {
    let pack = load_named_pack("layla", Some("zh-TW")).expect("layla zh-TW loads");
    let mut state = WorldState::new(&pack);
    state.current_room_id = "steam_prison_cage".to_string();
    state.add_item("iron-cage-key");
    let runtime = CinderRuntime::from_state(pack, state, false).expect("runtime creates");

    let text = runtime.run_turn("打開籠子").unwrap().text();
    assert!(text.contains("宰德"), "{text}");
    assert_eq!(
        runtime
            .export_state()
            .unwrap()
            .story_vars
            .get("zayd_rescued"),
        Some("true")
    );
}
