use cinder_core::content::generator::{
    ActorGenerationContext, DescriptionContext, DynamicContentGenerator, ItemGenerationContext,
    PrefetchBuffer, WaveGenerationContext,
};
use cinder_core::content::loader::load_named_pack;
use cinder_core::engine::runtime::CinderRuntime;
use cinder_core::engine::state::{GamePhase, WorldState};
use std::sync::Arc;

const SOMA_MITE_1_ID: &str = "a1f8c148-356b-4f96-856d-e490e5dc7981";
const SOMA_MITE_2_ID: &str = "b2e9d259-467c-50a7-967e-f5a1f6ed8092";

#[derive(Debug)]
struct SomaTestWaveGenerator(Arc<cinder_core::content::types::DynamicDropCatalog>);

impl DynamicContentGenerator for SomaTestWaveGenerator {
    fn generate_items(
        &self,
        ctx: &ItemGenerationContext,
    ) -> Result<Vec<cinder_core::content::types::ItemDefinition>, String> {
        cinder_core::content::generator::ProceduralContentGenerator::with_catalog(Arc::clone(
            &self.0,
        ))
        .generate_items(ctx)
    }

    fn generate_actors(
        &self,
        ctx: &ActorGenerationContext,
    ) -> Result<Vec<cinder_core::content::types::ActorDefinition>, String> {
        cinder_core::content::generator::ProceduralContentGenerator::default().generate_actors(ctx)
    }

    fn generate_wave(
        &self,
        ctx: &WaveGenerationContext,
    ) -> Result<cinder_core::content::types::WaveDefinition, String> {
        let wave_id = format!("dynamic_wave_{}", ctx.wave_number);
        let room = ctx
            .approach_rooms
            .first()
            .cloned()
            .unwrap_or_else(|| "tundra_ridge".to_string());
        let spawns = vec![cinder_core::content::types::ActorSpawnScheduleDefinition {
            id: Some(format!("{wave_id}_squad_0")),
            template_id: "slime_mite".to_string(),
            room_id: room,
            batch_size: 1,
            interval_seconds: 6,
            total_count: ctx.wave_number.max(1),
            party_order: Some(format!("deploy {}", ctx.target_room)),
            ..Default::default()
        }];
        Ok(cinder_core::content::types::WaveDefinition {
            id: wave_id,
            duration_seconds: ctx.duration_seconds.max(60),
            cooldown_seconds: None,
            on_start_effects: vec![],
            narrative_lines: vec![format!("Soma wave {} arrives!", ctx.wave_number)],
            start_message: Some(format!("soma.wave_{}_alert", ctx.wave_number)),
            spawns,
            actors: vec![],
        })
    }

    fn generate_description(&self, ctx: &DescriptionContext) -> Result<String, String> {
        cinder_core::content::generator::ProceduralContentGenerator::default()
            .generate_description(ctx)
    }
}

#[test]
fn soma_pack_loads_and_validates_en() {
    let pack = load_named_pack("soma", Some("en"))
        .unwrap_or_else(|e| panic!("soma pack failed to load for en: {e}"));
    assert_eq!(pack.rooms.len(), 11, "soma: expected 11 rooms");
    assert!(pack.room("watchtower_top").is_some());
    assert!(pack.room("gatehouse_lower").is_some());
    assert!(pack.room("exterior_gate").is_some());
    assert!(pack.room("exterior_ditch").is_some());
    assert!(pack.room("exterior_mist").is_some());
    assert!(pack.room("tundra_expanse").is_some());
    assert!(pack.room("tundra_flats").is_some());
    assert!(pack.room("tundra_drift").is_some());
    assert!(pack.room("tundra_hollow").is_some());
    assert!(pack.room("tundra_ridge").is_some());
    assert!(pack.room("makeshift_shelter").is_some());
    assert_eq!(
        pack.actors.len(),
        12,
        "soma: expected player, pip, bumble, stalker, 2 mites, loudspeaker_klaxon + 5 new enemies"
    );
    assert_eq!(
        pack.items.len(),
        16,
        "soma: expected 16 items (zapper, shield, stalker husk, mite husk, crawler, burrower, hulk, strider, solar_spark_mine, bot_repair_kit, family_diary + 5 defensive items)"
    );
    assert!(pack.item("solar_zapper").is_some());
    assert!(pack.item("force_shield").is_some());
    assert!(pack.item("solar_spark_mine").is_some());
    assert!(pack.item("bot_repair_kit").is_some());
    assert!(pack.item("family_diary").is_some());
    assert!(pack.item("slime_stalker_husk").is_some());
    assert!(pack.item("slime_mite_husk").is_some());
    assert!(pack.item("barbed_wire_spool").is_some());
    assert!(pack.item("sun_jar_incendiary").is_some());
    assert!(pack.item("rifle_bolt_tuning_kit").is_some());
    assert!(pack.item("pip_spotter_relay").is_some());
    assert!(pack.item("heavy_chamber_upgrade").is_some());
    assert_eq!(pack.skills.skills.len(), 8, "soma: expected 8 skills");
    assert!(pack.skill("strike").is_some());
    assert!(pack.skill("snipe").is_some());
    assert!(pack.skill("heal").is_some());
    assert!(pack.skill("intercept").is_some());
    assert!(pack.skill("wrench_strike").is_some());
    assert!(pack.skill("heavy_slam").is_some());
    assert_eq!(pack.opening.start_room_id, "watchtower_top");

    let runtime = CinderRuntime::new(pack.clone(), false).expect("runtime");
    let intro_lines = runtime.current_intro_lines().expect("intro lines");
    assert_eq!(intro_lines.len(), 9);
    assert_eq!(
        intro_lines[0].kind,
        cinder_core::engine::narrative::NarrativeLineKind::Narration
    );
    assert_eq!(
        intro_lines[1].kind,
        cinder_core::engine::narrative::NarrativeLineKind::Speech
    );
    assert_eq!(
        intro_lines[1].speaker.as_deref(),
        Some("Loudspeaker Klaxon")
    );
    assert!(intro_lines[1].text.contains("RISE AND SHINE"));
    assert_eq!(
        intro_lines[2].kind,
        cinder_core::engine::narrative::NarrativeLineKind::Narration
    );
    assert!(intro_lines[2].text.contains("salute"));
    assert_eq!(
        intro_lines[3].kind,
        cinder_core::engine::narrative::NarrativeLineKind::Speech
    );
    assert_eq!(
        intro_lines[3].speaker.as_deref(),
        Some("Loudspeaker Klaxon")
    );
    assert!(intro_lines[3].text.contains("Rule One"));
    assert_eq!(
        intro_lines[4].kind,
        cinder_core::engine::narrative::NarrativeLineKind::Narration
    );
    assert_eq!(
        intro_lines[5].kind,
        cinder_core::engine::narrative::NarrativeLineKind::Speech
    );
    assert_eq!(
        intro_lines[5].speaker.as_deref(),
        Some("Loudspeaker Klaxon")
    );
    assert!(intro_lines[5].text.contains("Rule Two"));
    assert_eq!(
        intro_lines[6].kind,
        cinder_core::engine::narrative::NarrativeLineKind::Narration
    );
    assert_eq!(
        intro_lines[7].kind,
        cinder_core::engine::narrative::NarrativeLineKind::Speech
    );
    assert_eq!(
        intro_lines[7].speaker.as_deref(),
        Some("Loudspeaker Klaxon")
    );
    assert!(intro_lines[7].text.contains("Rule Three"));
    assert_eq!(
        intro_lines[8].kind,
        cinder_core::engine::narrative::NarrativeLineKind::Narration
    );

    let player_party = pack.settings.player_party().expect("player party");
    assert_eq!(
        player_party.directives(),
        vec!["guard", "follow"],
        "party directives should only be guard and follow"
    );

    let state = WorldState::new(&pack);
    assert_eq!(
        state.feature_integrity(&pack, "exterior_gate", "iron_gate"),
        80,
        "gate integrity should default to 80 for morning prep"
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
    let runtime =
        CinderRuntime::from_state(pack.clone(), state, false).expect("runtime initializes");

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
    assert!(
        outcome.text().contains("ATTENTION RANGER SOMA")
            && outcome.text().contains("GUARD")
            && outcome.text().contains("FOLLOW"),
        "klaxon gives party order instructions on first downstairs visit: {}",
        outcome.text()
    );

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

    // Verify that if Pip is moved away from the gate (e.g. upstairs or outside),
    // "Order Pip to weld the gate" is NO LONGER available!
    let mut state_pip_away = runtime.export_state().expect("state");
    state_pip_away
        .actors
        .actor_room_overrides
        .insert("bot_pip".to_string(), "watchtower_top".to_string());
    let runtime_pip_away =
        CinderRuntime::from_state(pack.clone(), state_pip_away, false).expect("runtime");
    let feature_opts_away = runtime_pip_away
        .panel_options(&cinder_core::content::types::PanelDataSource::FeatureInteractions)
        .expect("feature panel options away");
    let titles_away: Vec<&str> = feature_opts_away.iter().map(|o| o.title.as_str()).collect();
    assert!(
        !titles_away.contains(&"Order Pip to weld the gate"),
        "options should NOT contain 'Order Pip to weld the gate' when Pip is not in the room: {titles_away:?}"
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

    // 9. Now go outside succeeds, stepping through the open portcullis to The Wall Base!
    let outcome = runtime.run_turn("go outside").expect("go outside succeeds");
    assert_eq!(runtime.current_room_id().unwrap(), "exterior_gate");
    assert!(outcome.text().contains("The Wall Base"));

    // 10. Close gate from outside using the exterior winch
    let close_outer = runtime
        .run_turn("close gate")
        .expect("close gate from outside");
    assert!(
        close_outer
            .text()
            .contains("drops shut, sealing the watchtower")
    );

    // Verify gate is closed: trying to go back inside fails!
    let try_inside = runtime.run_turn("go inside").expect("try go inside");
    assert_eq!(runtime.current_room_id().unwrap(), "exterior_gate");
    assert!(
        try_inside.text().contains("can't go")
            || try_inside.text().contains("cannot go")
            || try_inside.text().contains("You can't go to")
    );

    // Reopen gate from outside using the exterior winch
    let open_outer = runtime
        .run_turn("open gate")
        .expect("reopen gate from outside");
    assert!(
        open_outer
            .text()
            .contains("hoist the heavy iron portcullis upward")
    );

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
        .run_turn("go into the ditch")
        .expect("go back ditch");
    runtime
        .run_turn("go toward the wall")
        .expect("go back gate");
    assert_eq!(runtime.current_room_id().unwrap(), "exterior_gate");

    runtime.run_turn("go inside").expect("go back inside");
    assert_eq!(runtime.current_room_id().unwrap(), "gatehouse_lower");

    // 13. Push the lever to close the gate from inside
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
    let runtime = CinderRuntime::new(pack.clone(), false).expect("runtime starts");

    let state = runtime.export_state().expect("state");
    assert_eq!(
        state.actor_room_id("slime_stalker", "tundra_ridge"),
        "tundra_ridge"
    );
    assert_eq!(
        state.actor_room_id(SOMA_MITE_1_ID, "tundra_ridge"),
        "tundra_ridge"
    );
    assert_eq!(
        state.actor_room_id(SOMA_MITE_2_ID, "tundra_ridge"),
        "tundra_ridge"
    );

    // Player takes their first turn (e.g. looking around), setting turn_number to 1
    runtime.run_turn("look").expect("initial look");

    // Before Mission 0 is completed, slimes stay locked in tundra_ridge even across cadence ticks
    for _ in 1..=6 {
        let _ = runtime.run_tick().expect("tick succeeds");
    }
    let state = runtime.export_state().expect("state");
    assert_eq!(
        state.actor_room_id("slime_stalker", "tundra_ridge"),
        "tundra_ridge",
        "slimes remain stationary at ridge during Mission 0"
    );

    // Complete Mission 0 to release Wave 1
    let mut state = runtime.export_state().expect("state");
    let _ = state.story_vars.set("mission_0_completed", "true");
    let runtime = CinderRuntime::from_state(pack.clone(), state, false).expect("runtime unblocked");

    // Tick 12: aliens advance from tundra_ridge to tundra_drift
    for _ in 7..=12 {
        let _ = runtime.run_tick().expect("tick 12 succeeds");
    }
    let state = runtime.export_state().expect("state");
    assert_eq!(
        state.actor_room_id("slime_stalker", "tundra_ridge"),
        "tundra_drift"
    );
    assert_eq!(
        state.actor_room_id(SOMA_MITE_1_ID, "tundra_ridge"),
        "tundra_drift"
    );
    assert_eq!(
        state.actor_room_id(SOMA_MITE_2_ID, "tundra_ridge"),
        "tundra_drift"
    );

    // Tick 18: aliens advance from tundra_drift to tundra_expanse
    for _ in 13..=18 {
        let _ = runtime.run_tick().expect("tick in drift succeeds");
    }
    let state = runtime.export_state().expect("state");
    assert_eq!(
        state.actor_room_id("slime_stalker", "tundra_ridge"),
        "tundra_expanse"
    );

    // Tick 24: aliens advance from tundra_expanse to exterior_mist
    for _ in 19..=24 {
        let _ = runtime.run_tick().expect("tick in expanse succeeds");
    }
    let state = runtime.export_state().expect("state");
    assert_eq!(
        state.actor_room_id("slime_stalker", "tundra_ridge"),
        "exterior_mist"
    );

    // Tick 30: aliens advance from exterior_mist to exterior_ditch
    for _ in 25..=30 {
        let _ = runtime.run_tick().expect("tick in mist succeeds");
    }
    let state = runtime.export_state().expect("state");
    assert_eq!(
        state.actor_room_id("slime_stalker", "tundra_ridge"),
        "exterior_ditch"
    );

    // Tick 36: aliens advance from exterior_ditch to exterior_gate
    for _ in 31..=36 {
        let _ = runtime.run_tick().expect("tick in ditch succeeds");
    }
    let state = runtime.export_state().expect("state");
    assert_eq!(
        state.actor_room_id("slime_stalker", "tundra_ridge"),
        "exterior_gate"
    );
    assert_eq!(
        state.actor_room_id(SOMA_MITE_1_ID, "tundra_ridge"),
        "exterior_gate"
    );
    assert_eq!(
        state.actor_room_id(SOMA_MITE_2_ID, "tundra_ridge"),
        "exterior_gate"
    );

    // Ticks 37-40: aliens remain at exterior_gate because gate is closed
    let _ = runtime.run_tick().expect("tick 37 succeeds");
    let _ = runtime.run_tick().expect("tick 38 succeeds");
    let _ = runtime.run_tick().expect("tick 39 succeeds");
    let state = runtime.export_state().expect("state");
    assert_eq!(
        state.actor_room_id("slime_stalker", "tundra_ridge"),
        "exterior_gate"
    );
}

#[test]
fn soma_combat_narration_renders() {
    let pack = load_named_pack("soma", Some("en")).expect("soma loads");
    let runtime = CinderRuntime::new(pack.clone(), false).expect("runtime starts");

    // Move player downstairs, open gate, and walk outside to tundra_ridge where the stalker is
    runtime.run_turn("go downstairs").expect("downstairs");
    runtime.run_turn("open gate").expect("open gate");
    runtime.run_turn("go outside").expect("outside");
    runtime.run_turn("go into the ditch").expect("ditch");
    runtime.run_turn("go into the mist").expect("mist");
    runtime.run_turn("go north").expect("expanse");
    runtime.run_turn("go north").expect("drift");
    runtime.run_turn("go north").expect("ridge");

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
    let runtime = CinderRuntime::new(pack.clone(), false).expect("runtime starts");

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

    // 3. Open gate and walk out to tundra_ridge
    runtime.run_turn("open gate").expect("open gate");
    runtime.run_turn("go outside").expect("outside");
    runtime.run_turn("go into the ditch").expect("ditch");
    runtime.run_turn("go into the mist").expect("mist");
    runtime.run_turn("go north").expect("expanse");
    runtime.run_turn("go north").expect("drift");
    runtime.run_turn("go north").expect("ridge");

    // Verify bots followed Soma to tundra_ridge
    let state = runtime.export_state().expect("state");
    assert_eq!(state.actor_room_id("bot_pip", ""), "tundra_ridge");
    assert_eq!(state.actor_room_id("bot_bumble", ""), "tundra_ridge");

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
    let runtime = CinderRuntime::new(pack.clone(), false).expect("runtime starts");

    // Move downstairs and have Pip follow Soma
    runtime.run_turn("go downstairs").expect("downstairs");
    runtime
        .run_turn("order pip follow")
        .expect("order pip follow");

    // Open gate and step out to tundra_ridge with Pip
    runtime.run_turn("open gate").expect("open gate");
    runtime.run_turn("go outside").expect("outside");
    runtime.run_turn("go into the ditch").expect("ditch");
    runtime.run_turn("go into the mist").expect("mist");
    runtime.run_turn("go north").expect("expanse");
    runtime.run_turn("go north").expect("drift");
    runtime.run_turn("go north").expect("ridge");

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
    let runtime = CinderRuntime::new(pack.clone(), false).expect("runtime starts");

    // Move downstairs where Bumble is stationed under guard
    runtime.run_turn("go downstairs").expect("downstairs");

    // Order Bumble to follow into tundra_ridge, then guard there
    runtime
        .run_turn("order bumble follow")
        .expect("bumble follow");
    runtime.run_turn("open gate").expect("open gate");
    runtime.run_turn("go outside").expect("outside");
    runtime.run_turn("go into the ditch").expect("ditch");
    runtime.run_turn("go into the mist").expect("mist");
    runtime.run_turn("go north").expect("expanse");
    runtime.run_turn("go north").expect("drift");
    runtime.run_turn("go north").expect("ridge");

    // Station Bumble to guard tundra_ridge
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
    let runtime = CinderRuntime::new(pack.clone(), false).expect("runtime starts");

    // 1. Initial look so turn > 0
    runtime.run_turn("look").expect("initial look");

    // Complete Mission 0 so wave advances
    let mut state = runtime.export_state().expect("state");
    let _ = state.story_vars.set("mission_0_completed", "true");
    let runtime = CinderRuntime::from_state(pack.clone(), state, false).expect("runtime starts");

    // 2. Advance alien wave to exterior_gate (30 ticks at cadence 6: ridge -> drift -> expanse -> mist -> ditch -> gate)
    for _ in 0..30 {
        runtime.run_tick().expect("advance tick");
    }

    let state = runtime.export_state().expect("state");
    assert_eq!(
        state.actor_room_id("slime_stalker", "tundra_ridge"),
        "exterior_gate"
    );

    // 3. Soma goes downstairs and opens the gate
    runtime.run_turn("go downstairs").expect("downstairs");
    let open_gate = runtime.run_turn("open gate").expect("open gate");
    assert!(open_gate.text().contains("lifts open"));

    // 4. On the next movement cadence tick, alien advances through the open gate into gatehouse_lower!
    let mut tick_text = String::new();
    for _ in 0..6 {
        let tick = runtime.run_tick().expect("tick into gatehouse");
        let text = tick
            .lines
            .iter()
            .map(|l| l.text.as_str())
            .collect::<Vec<_>>()
            .join(" ");
        if !text.is_empty() {
            tick_text.push_str(&text);
            tick_text.push(' ');
        }
    }

    // The fail-safe breach detonation message triggers immediately!
    let arrive_idx = tick_text
        .find("comes in from")
        .expect("actor arrived narration");
    let breach_idx = tick_text
        .find("PERIMETER BREACH DETECTED")
        .expect("breach announcement");
    let detonate_idx = tick_text
        .find("Watchtower 7 collapses")
        .expect("detonation narration");
    assert!(
        arrive_idx < breach_idx,
        "actor arrival into the room must precede breach announcement: {tick_text}"
    );
    assert!(
        breach_idx < detonate_idx,
        "breach announcement should precede collapse: {tick_text}"
    );

    let state = runtime.export_state().expect("state");
    assert_eq!(
        state.phase,
        GamePhase::GameEnded,
        "Zero-Tolerance purge ends the game"
    );
}

#[test]
fn soma_alien_breach_when_player_outside_narrates_departure_before_collapse() {
    let mut pack = load_named_pack("soma", Some("en")).expect("soma loads");
    // Temporarily clear hold to verify the scenario where an alien leaves player's room into the tower
    pack.behavior.defaults.hold = None;
    let runtime = CinderRuntime::new(pack.clone(), false).expect("runtime");

    // Complete Mission 0 so wave advances
    let mut state = runtime.export_state().expect("state");
    let _ = state.story_vars.set("mission_0_completed", "true");
    let runtime = CinderRuntime::from_state(pack.clone(), state, false).expect("runtime");

    // 1. Soma goes downstairs, opens gate, goes outside
    runtime.run_turn("go downstairs").expect("downstairs");
    runtime.run_turn("open gate").expect("open gate");
    runtime.run_turn("go outside").expect("outside");

    // 2. Advance ticks until alien moves into gatehouse_lower (30 ticks to reach gate + 6 to breach)
    let mut breach_lines = Vec::new();
    for _ in 0..40 {
        let tick = runtime.run_tick().expect("tick");
        for line in &tick.lines {
            breach_lines.push(line.text.clone());
        }
        if breach_lines
            .iter()
            .any(|l| l.contains("PERIMETER BREACH DETECTED"))
        {
            break;
        }
    }

    let full_text = breach_lines.join("\n");
    let departure_idx = full_text
        .find("heads to the Watchtower 7 - Downstairs")
        .expect(&format!("actor departed narration; got: {full_text}"));
    let breach_idx = full_text
        .find("PERIMETER BREACH DETECTED")
        .expect("breach announcement");
    let detonate_idx = full_text
        .find("Watchtower 7 collapses")
        .expect("detonation narration");

    assert!(
        departure_idx < breach_idx,
        "alien departure into the tower must be narrated BEFORE breach announcement: {full_text}"
    );
    assert!(
        breach_idx < detonate_idx,
        "breach announcement must precede core collapse: {full_text}"
    );
}

#[test]
fn soma_hostiles_batter_closed_gate_and_collapse_it() {
    let pack = load_named_pack("soma", Some("en")).expect("soma loads");
    let runtime = CinderRuntime::new(pack.clone(), false).expect("runtime starts");

    // Initial look
    runtime.run_turn("look").expect("look");

    // Complete Mission 0 and ensure gate is fully repaired
    let mut state = runtime.export_state().expect("state");
    let _ = state.story_vars.set("mission_0_completed", "true");
    state.set_feature_integrity(&pack, "exterior_gate", "iron_gate", 100);
    let runtime = CinderRuntime::from_state(pack.clone(), state, false).expect("runtime starts");

    // Advance 29 ticks to bring slimes to exterior_gate
    for _ in 0..29 {
        runtime.run_tick().expect("advance tick");
    }
    let state = runtime.export_state().expect("state");
    assert_eq!(
        state.feature_integrity(&pack, "exterior_gate", "iron_gate"),
        100
    );

    // Hostiles arrive and batter the closed gate
    let mut tick_text = String::new();
    for _ in 30..=36 {
        let tick = runtime.run_tick().expect("tick batter");
        for line in &tick.lines {
            tick_text.push_str(&line.text);
            tick_text.push(' ');
        }
        if tick_text.contains("batter") {
            break;
        }
    }
    assert!(
        tick_text.contains("bio-threats batter the exterior bars! (Gate Integrity:"),
        "gate battering narrated on tick: {tick_text}"
    );
    let state = runtime.export_state().expect("state");
    let post_batter_integrity = state.feature_integrity(&pack, "exterior_gate", "iron_gate");
    assert!(
        post_batter_integrity < 100,
        "integrity should decrease on batter"
    );

    // Advance through attack cooldown (up to 6 ticks) until next batter
    let mut next_batter_text = String::new();
    for _ in 0..6 {
        let tick = runtime.run_tick().expect("tick toward next batter");
        let t = tick
            .lines
            .iter()
            .map(|l| l.text.as_str())
            .collect::<Vec<_>>()
            .join(" ");
        if !t.is_empty() {
            next_batter_text.push_str(&t);
        }
    }
    let state = runtime.export_state().expect("state");
    let current_integ = state.feature_integrity(&pack, "exterior_gate", "iron_gate");
    assert!(
        current_integ < 100,
        "gate integrity should decrease on batter: {current_integ}"
    );

    // Now test catastrophic collapse: lower gate durability close to zero (leaving 5 HP)
    let mut manual_state = runtime.export_state().expect("state");
    let delta = -(current_integ as i32 - 5);
    manual_state.adjust_feature_integrity(&pack, "exterior_gate", "iron_gate", delta);
    let runtime_damaged =
        CinderRuntime::from_state(pack.clone(), manual_state, false).expect("runtime damaged");

    // Advance until hostiles strike next: dealing 7 damage which exceeds remaining 5 HP!
    // The gate shatters inward, forcing the gate open, and hostiles breach directly into gatehouse_lower!
    let mut breach_lines = Vec::new();
    for _ in 0..12 {
        let tick = runtime_damaged.run_tick().expect("breach tick");
        let t = tick
            .lines
            .iter()
            .map(|l| l.text.as_str())
            .collect::<Vec<_>>()
            .join(" ");
        if !t.is_empty() {
            breach_lines.push(t);
        }
        if breach_lines
            .iter()
            .any(|l| l.contains("hydraulic pistons buckle and the barrier shatters inward"))
        {
            break;
        }
    }
    let all_breach_first = breach_lines.join(" ");
    assert!(
        all_breach_first.contains("hydraulic pistons buckle and the barrier shatters inward"),
        "gate breach narrated: {all_breach_first}"
    );

    for _ in 0..12 {
        let tick = runtime_damaged
            .run_tick()
            .expect("tick toward breach fail-safe");
        let t = tick
            .lines
            .iter()
            .map(|l| l.text.as_str())
            .collect::<Vec<_>>()
            .join(" ");
        if !t.is_empty() {
            breach_lines.push(t);
        }
        if breach_lines
            .iter()
            .any(|l| l.contains("ZERO-TOLERANCE PROTOCOL ENGAGED"))
        {
            break;
        }
    }
    let all_breach_text = breach_lines.join(" ");
    assert!(
        all_breach_text.contains("ZERO-TOLERANCE PROTOCOL ENGAGED"),
        "breach fail-safe triggers when hostiles enter watchtower: {all_breach_text}"
    );

    let final_state = runtime_damaged.export_state().expect("final state");
    assert_eq!(
        final_state.feature_integrity(&pack, "exterior_gate", "iron_gate"),
        0
    );
    assert_eq!(final_state.phase, GamePhase::GameEnded);
}

#[test]
fn soma_snipe_distant_hostiles() {
    let pack = load_named_pack("soma", Some("en")).expect("soma loads");
    let runtime = CinderRuntime::new(pack.clone(), false).expect("runtime starts");

    // 1. Order Pip and Bumble to follow Soma upstairs
    runtime.run_turn("go downstairs").expect("downstairs");
    runtime
        .run_turn("order pip follow")
        .expect("order pip follow");
    runtime
        .run_turn("order bumble follow")
        .expect("order bumble follow");

    // Try to snipe from gatehouse_lower (must fail because snipe is restricted to watchtower_top)
    let downstairs_snipe = runtime.run_turn("snipe stalker").expect("snipe downstairs");
    assert!(
        downstairs_snipe.text().contains("cannot do that from here")
            || downstairs_snipe.text().contains("Watchtower 7: Top"),
        "snipe should be rejected outside watchtower_top: {}",
        downstairs_snipe.text()
    );

    // Return upstairs to watchtower_top
    runtime.run_turn("go upstairs").expect("back upstairs");

    // 2. Alpha Slime Stalker is initially at tundra_ridge (outside the watchtower minimap).
    // Sniping it while beyond the minimap (exterior_mist or closer) must be rejected!
    let too_far_snipe = runtime.run_turn("snipe stalker").expect("snipe rejected");
    assert!(
        too_far_snipe
            .text()
            .contains("too far away into the mist to snipe"),
        "snipe should reject targets outside current minimap: {}",
        too_far_snipe.text()
    );

    // Initial panel options for ranged targets must be empty while hostiles are past the mist:
    let initial_panel_opts = runtime
        .panel_options(&cinder_core::content::types::PanelDataSource::RangedTargets)
        .expect("ranged target panel options");
    assert!(
        !initial_panel_opts
            .iter()
            .any(|o| o.title.contains("Alpha Slime Stalker")),
        "ranged targets should NOT include hostiles outside the minimap: {initial_panel_opts:?}"
    );

    // Move the stalker into exterior_mist ("The Edge of the Mist"), which IS on the watchtower minimap
    let mut state = runtime.export_state().expect("state");
    let stalker_id = "slime_stalker";
    state.set_actor_room(stalker_id, "exterior_mist");
    state.set_authored_party_order(stalker_id, "guard".to_string());
    let runtime = CinderRuntime::from_state(pack.clone(), state, false).expect("runtime updated");

    // Check panel options for snipe:
    let panel_opts = runtime
        .panel_options(&cinder_core::content::types::PanelDataSource::RangedTargets)
        .expect("ranged target panel options");
    let stalker_opt = panel_opts
        .iter()
        .find(|o| o.title == "Alpha Slime Stalker")
        .expect("stalker should appear in ranged options without room suffix");
    assert_eq!(
        stalker_opt.group.as_deref(),
        Some("The Edge of the Mist"),
        "ranged option must be grouped by room title"
    );
    assert!(
        !stalker_opt.title.contains('('),
        "target title must not contain room suffix: {}",
        stalker_opt.title
    );

    // 3. Soma snipes the stalker from the watchtower roof ledge.
    // Bots following upstairs must NOT add bonus attacks to distant targets!
    let snipe_outcome = runtime.run_turn("snipe stalker").expect("snipe succeeds");
    let text = snipe_outcome.text();
    assert!(
        text.contains("Alpha Slime Stalker"),
        "snipe should hit distant hostile: {text}"
    );
    assert!(
        !text.contains("strikes alongside you"),
        "following bots should NOT join attack against distant targets: {text}"
    );

    // 4. Immediate follow-up snipe is rejected due to cooldown!
    let blocked_snipe = runtime
        .run_turn("snipe stalker")
        .expect("turn succeeds with rejection");
    assert!(
        blocked_snipe
            .text()
            .contains("solar capacitor is recharging"),
        "consecutive snipe should be blocked by cooldown: {}",
        blocked_snipe.text()
    );

    // Verify workaround fails: moving to another room and back does NOT clear the cooldown!
    runtime.run_turn("go downstairs").expect("go downstairs");
    assert_eq!(runtime.current_room_id().unwrap(), "gatehouse_lower");
    runtime.run_turn("go upstairs").expect("go upstairs");
    assert_eq!(runtime.current_room_id().unwrap(), "watchtower_top");
    let still_blocked = runtime
        .run_turn("snipe stalker")
        .expect("turn succeeds with rejection");
    assert!(
        still_blocked
            .text()
            .contains("solar capacitor is recharging"),
        "moving to another room and back should not bypass cooldown: {}",
        still_blocked.text()
    );

    // Wait 2 background ticks (time-advancing) for capacitor to recharge
    runtime.run_tick().expect("wait tick 1");
    runtime.run_tick().expect("wait tick 2");

    // Second snipe succeeds after cooldown elapses
    let second_snipe = runtime
        .run_turn("snipe stalker")
        .expect("second snipe succeeds");
    assert!(
        second_snipe.text().contains("Alpha Slime Stalker"),
        "second snipe lands: {}",
        second_snipe.text()
    );

    // Wait 2 ticks again
    runtime.run_tick().expect("wait tick 1");
    runtime.run_tick().expect("wait tick 2");

    // Fatal snipe lands the killing blow on the stalker at The Edge of the Mist
    let fatal_snipe = runtime
        .run_turn("snipe stalker")
        .expect("fatal snipe succeeds");
    let fatal_text = fatal_snipe.text();
    assert!(
        fatal_text.contains("Threat neutralized! Alpha Slime Stalker collapses"),
        "sniper sees the distant target fall: {fatal_text}"
    );

    // 5. The defeated target MUST IMMEDIATELY GO AWAY from ranged targets, onstage actors, and room presence!
    let post_defeat_panel_opts = runtime
        .panel_options(&cinder_core::content::types::PanelDataSource::RangedTargets)
        .expect("post defeat ranged target panel options");
    assert!(
        !post_defeat_panel_opts
            .iter()
            .any(|o| o.title.contains("Alpha Slime Stalker")),
        "dead target must immediately disappear from snipe panel: {post_defeat_panel_opts:?}"
    );

    let state = runtime.export_state().expect("state");
    assert!(
        state.actor_is_offstage(&pack, stalker_id),
        "dead target must be offstage"
    );
    assert!(
        !state.actor_is_in_room(&pack, stalker_id, "exterior_mist"),
        "dead target must not be in room"
    );
    assert!(
        !state.onstage_actors(&pack).any(|a| a.id == stalker_id),
        "dead target must not be in onstage actors"
    );

    // 6. Husk drops where the creature actually was (exterior_mist), NOT on watchtower_top!
    let tower_items = state.loose_room_items("watchtower_top");
    let mist_items = state.loose_room_items("exterior_mist");
    assert!(
        !tower_items.iter().any(|(id, _)| id.starts_with("husk-")),
        "husk must NOT drop on watchtower_top where Soma fired: {tower_items:?}"
    );
    assert!(
        mist_items.iter().any(|(id, _)| id.starts_with("husk-")),
        "husk MUST drop on exterior_mist where creature died: {mist_items:?}"
    );

    // 7. Soma travels out to exterior_mist and picks up the fallen creature's husk
    runtime.run_turn("go downstairs").expect("downstairs");
    runtime.run_turn("open gate").expect("open gate");
    runtime.run_turn("go outside").expect("outside");
    runtime.run_turn("go into the ditch").expect("ditch");
    runtime.run_turn("go into the mist").expect("mist");
    assert_eq!(runtime.current_room_id().unwrap(), "exterior_mist");

    let take_outcome = runtime.run_turn("take husk").expect("take husk in mist");
    assert!(
        take_outcome
            .text()
            .to_lowercase()
            .contains("slime stalker husk"),
        "can take husk in mist: {}",
        take_outcome.text()
    );
    assert!(
        runtime
            .export_state()
            .unwrap()
            .inventory
            .player_inventory
            .keys()
            .any(|id| id.starts_with("husk-"))
    );
}

#[test]
fn soma_defeat_hostile_drops_husk_and_can_take_and_incinerate() {
    let pack = load_named_pack("soma", Some("en")).expect("soma loads");
    let runtime = CinderRuntime::new(pack.clone(), false).expect("runtime starts");

    // Move to tundra_ridge
    runtime.run_turn("go downstairs").expect("downstairs");
    runtime.run_turn("open gate").expect("open gate");
    runtime.run_turn("go outside").expect("outside");
    runtime.run_turn("go into the ditch").expect("ditch");
    runtime.run_turn("go into the mist").expect("mist");
    runtime.run_turn("go north").expect("expanse");
    runtime.run_turn("go north").expect("drift");
    runtime.run_turn("go north").expect("ridge");
    assert_eq!(runtime.current_room_id().unwrap(), "tundra_ridge");

    // Defeat the stalker by setting HP to 1 and attacking
    let mut state = runtime.export_state().expect("export state");
    let stalker_hp = state.actor_stat("slime_stalker", "hp");
    state
        .adjust_actor_stat(&pack, "slime_stalker", "hp", -(stalker_hp - 1))
        .expect("adjust hp");
    let runtime_combat =
        CinderRuntime::from_state(pack.clone(), state, false).expect("runtime combat");

    let attack = runtime_combat
        .run_turn("attack stalker")
        .expect("kill stalker");
    assert!(attack.text().contains("Threat neutralized!"));
    assert!(attack.text().contains("Biomass residue recovered"));

    // Verify husk is on the ground
    let state = runtime_combat.export_state().expect("state");
    assert!(
        state
            .loose_room_items("tundra_ridge")
            .iter()
            .any(|(id, _)| id.starts_with("husk-"))
    );

    // Take the husk using the take command
    let take = runtime_combat.run_turn("take husk").expect("take husk");
    assert!(take.text().contains("take") || take.text().contains("Slime Stalker Husk"));

    let state = runtime_combat.export_state().expect("state");
    assert!(
        state
            .inventory
            .player_inventory
            .keys()
            .any(|id| id.starts_with("husk-"))
    );

    // Return to gatehouse_lower and burn the husk in the furnace
    runtime_combat.run_turn("go south").expect("drift");
    runtime_combat.run_turn("go south").expect("expanse");
    runtime_combat.run_turn("go south").expect("mist");
    runtime_combat.run_turn("go into the ditch").expect("ditch");
    runtime_combat.run_turn("go toward the wall").expect("gate");
    runtime_combat.run_turn("go inside").expect("gatehouse");
    assert_eq!(runtime_combat.current_room_id().unwrap(), "gatehouse_lower");

    let burn = runtime_combat.run_turn("burn husk").expect("burn husk");
    assert!(burn.text().contains("+100 Star Points!"));
    assert!(
        burn.text().contains("PROMOTION GRANTED!"),
        "burning husk awards Star Points and promotes Soma: {}",
        burn.text()
    );
    assert!(burn.text().contains("Rank 2"));

    let state = runtime_combat.export_state().expect("state");
    assert_eq!(state.actor_level("player"), 2, "Soma promoted to Rank 2");
    assert_eq!(
        state.actor_stat("player", "strength"),
        2,
        "strength increased by +1 upon Rank 2"
    );
    assert_eq!(
        state.actor_stat("player", "endurance"),
        1,
        "endurance increased by +1 upon Rank 2"
    );
    assert_eq!(
        state.actor_stat("player", "hp"),
        25,
        "hp increased by +5 upon Rank 2"
    );
    assert_eq!(
        state.actor_combat_attack(&pack, "player"),
        7,
        "attack rating increased to 7 (2 str + 5 weapon)"
    );
    assert_eq!(
        state.actor_combat_defense(&pack, "player"),
        5,
        "defense rating increased to 5 (1 end + 4 shield)"
    );
    assert_eq!(
        state.actor_xp("player"),
        50,
        "Remaining 50 Star Points accrued toward Rank 3"
    );
    assert!(
        !pack.stats.actor.contains_key("score"),
        "score has been consolidated into Star Points / exp"
    );
}

#[test]
fn soma_two_mite_husks_are_individually_inspectable_and_actionable() {
    let pack = load_named_pack("soma", Some("en")).expect("soma loads");
    let runtime = CinderRuntime::new(pack.clone(), false).expect("runtime starts");

    // Advance to tundra_ridge
    runtime.run_turn("go downstairs").expect("downstairs");
    runtime.run_turn("open gate").expect("open gate");
    runtime.run_turn("go outside").expect("outside");
    runtime.run_turn("go into the ditch").expect("ditch");
    runtime.run_turn("go into the mist").expect("mist");
    runtime.run_turn("go north").expect("expanse");
    runtime.run_turn("go north").expect("drift");
    runtime.run_turn("go north").expect("ridge");
    assert_eq!(runtime.current_room_id().unwrap(), "tundra_ridge");

    // Set HP to 1 and defeat both mites in combat (and defeat stalker so she doesn't breach the open gate)
    let mut state = runtime.export_state().expect("export state");
    let hp_stalker = state.actor_stat("slime_stalker", "hp");
    let hp1 = state.actor_stat(SOMA_MITE_1_ID, "hp");
    let hp2 = state.actor_stat(SOMA_MITE_2_ID, "hp");
    state
        .adjust_actor_stat(&pack, "slime_stalker", "hp", -hp_stalker)
        .expect("defeat stalker");
    state
        .adjust_actor_stat(&pack, SOMA_MITE_1_ID, "hp", -(hp1 - 1))
        .expect("set mite 1 hp to 1");
    state
        .adjust_actor_stat(&pack, SOMA_MITE_2_ID, "hp", -(hp2 - 1))
        .expect("set mite 2 hp to 1");
    let runtime_combat =
        CinderRuntime::from_state(pack.clone(), state, false).expect("runtime combat");

    runtime_combat
        .run_turn(&format!("attack {SOMA_MITE_1_ID}"))
        .expect("kill mite 1");
    runtime_combat
        .run_turn(&format!("attack {SOMA_MITE_2_ID}"))
        .expect("kill mite 2");

    // Verify each defeated mite dropped its individual dynamic husk
    let state = runtime_combat.export_state().expect("state");
    let loose = state.loose_room_items("tundra_ridge");
    let mite_husks: Vec<_> = loose
        .iter()
        .filter(|(id, _)| id.starts_with("husk-"))
        .collect();
    assert_eq!(
        mite_husks.len(),
        2,
        "both mites dropped dynamic husks: {loose:?}"
    );
    let husk1_id = mite_husks[0].0.clone();
    let husk2_id = mite_husks[1].0.clone();

    // Verify room_interactable_options (look panel) has both individual husks
    let look_opts = runtime_combat
        .room_interactable_options()
        .expect("look options");
    let husk1_opt = look_opts
        .iter()
        .find(|opt| opt.id == format!("item:{husk1_id}"))
        .expect("husk 1 in look options");
    assert_eq!(husk1_opt.command, format!("look at {husk1_id}"));
    let husk2_opt = look_opts
        .iter()
        .find(|opt| opt.id == format!("item:{husk2_id}"))
        .expect("husk 2 in look options");
    assert_eq!(husk2_opt.command, format!("look at {husk2_id}"));

    // Inspecting husks reveals keepsakes
    let look_husk1 = runtime_combat
        .run_turn(&husk1_opt.command)
        .expect("look at husk 1");
    let look_husk2 = runtime_combat
        .run_turn(&husk2_opt.command)
        .expect("look at husk 2");
    assert!(
        look_husk1.text().contains("carved wooden sparrow toy")
            || look_husk2.text().contains("carved wooden sparrow toy"),
        "one husk mentions sparrow: {} / {}",
        look_husk1.text(),
        look_husk2.text()
    );

    // LooseRoomItems panel options (Take panel) offers both husks
    let take_opts = runtime_combat
        .panel_options(&cinder_core::content::types::PanelDataSource::LooseRoomItems)
        .expect("take options");
    assert!(take_opts.iter().any(|opt| opt.id == husk1_id));
    assert!(take_opts.iter().any(|opt| opt.id == husk2_id));

    // Take husks
    runtime_combat
        .run_turn(&format!("take {husk1_id}"))
        .expect("take 1");
    runtime_combat
        .run_turn(&format!("take {husk2_id}"))
        .expect("take 2");

    // InventoryItems panel options (Drop panel) offers both husks
    let drop_opts = runtime_combat
        .panel_options(&cinder_core::content::types::PanelDataSource::InventoryItems)
        .expect("drop options");
    assert!(drop_opts.iter().any(|opt| opt.id == husk1_id));
    assert!(drop_opts.iter().any(|opt| opt.id == husk2_id));

    // Return to gatehouse_lower to verify it can be incinerated in the furnace
    runtime_combat.run_turn("go south").expect("drift");
    runtime_combat.run_turn("go south").expect("expanse");
    runtime_combat.run_turn("go south").expect("mist");
    runtime_combat.run_turn("go into the ditch").expect("ditch");
    runtime_combat.run_turn("go toward the wall").expect("gate");
    runtime_combat.run_turn("go inside").expect("gatehouse");
    // FeatureInteractions offers furnace interaction
    let furnace_opts = runtime_combat
        .panel_options(&cinder_core::content::types::PanelDataSource::FeatureInteractions)
        .expect("furnace options");
    assert!(
        furnace_opts
            .iter()
            .any(|opt| opt.id == "reclamation_furnace:burn_mite_husk_1")
    );
    assert!(
        furnace_opts
            .iter()
            .any(|opt| opt.id == "reclamation_furnace:burn_mite_husk_2")
    );

    // Burn husk 1
    let burn1 = runtime_combat
        .run_turn("do reclamation_furnace:burn_mite_husk_1")
        .expect("burn husk 1");
    assert!(burn1.text().contains("+50 Star Points!"));
    assert!(burn1.text().contains("crumbling away into gray ash"));
    assert!(!burn1.text().contains("You use the"));
    assert!(burn1.lines.iter().any(|l| l.kind
        == cinder_core::engine::narrative::NarrativeLineKind::Speech
        && l.speaker.as_deref() == Some("Loudspeaker Klaxon")));

    // Burn husk 2
    let burn2 = runtime_combat
        .run_turn("do reclamation_furnace:burn_mite_husk_2")
        .expect("burn husk 2");
    assert!(burn2.text().contains("+50 Star Points!"));
    assert!(burn2.text().contains("crumbling away into gray ash"));
    assert!(!burn2.text().contains("You use the"));
}

#[test]
fn soma_mist_wilderness_exploration_walks_full_loop() {
    let pack = load_named_pack("soma", Some("en")).expect("soma loads");
    let runtime = CinderRuntime::new(pack, false).expect("runtime creates");

    // Open gate and walk out to mist
    runtime.run_turn("go downstairs").expect("downstairs");
    runtime.run_turn("open gate").expect("open gate");
    runtime.run_turn("go outside").expect("outside");
    runtime.run_turn("go into the ditch").expect("ditch");
    runtime.run_turn("go into the mist").expect("mist");
    assert_eq!(runtime.current_room_id().unwrap(), "exterior_mist");

    // Walk into the frozen tundra expanse
    runtime.run_turn("go north").expect("expanse");
    assert_eq!(runtime.current_room_id().unwrap(), "tundra_expanse");
    let res = runtime.run_turn("x crust").expect("x crust");
    assert!(res.text().contains("Hard packed and frozen solid"));

    // Explore west into barren flats
    runtime.run_turn("go west").expect("flats");
    assert_eq!(runtime.current_room_id().unwrap(), "tundra_flats");
    let res = runtime.run_turn("x shale").expect("x shale");
    assert!(res.text().contains("Sharp black stones"));
    runtime.run_turn("go east").expect("back to expanse");
    assert_eq!(runtime.current_room_id().unwrap(), "tundra_expanse");

    // Head north into drifting snow
    runtime.run_turn("go north").expect("drift");
    assert_eq!(runtime.current_room_id().unwrap(), "tundra_drift");
    let res = runtime.run_turn("x post").expect("x post");
    assert!(res.text().contains("splintered gray stake"));

    // Advance north to the windward ridge
    runtime.run_turn("go north").expect("ridge");
    assert_eq!(runtime.current_room_id().unwrap(), "tundra_ridge");
    let res = runtime.run_turn("x bedrock").expect("x bedrock");
    assert!(res.text().contains("ancient granite"));

    // Head east to find the hidden makeshift shelter
    runtime.run_turn("go east").expect("shelter");
    assert_eq!(runtime.current_room_id().unwrap(), "makeshift_shelter");
    let res = runtime.run_turn("x coat").expect("x coat");
    assert!(res.text().contains("handwritten notebook"));

    // Walk south to the silent hollow
    runtime.run_turn("go south").expect("hollow");
    assert_eq!(runtime.current_room_id().unwrap(), "tundra_hollow");
    let res = runtime.run_turn("x brush").expect("x brush");
    assert!(res.text().contains("dead tundra scrub"));

    // Return west to expanse and back to mist
    runtime.run_turn("go west").expect("back to expanse");
    assert_eq!(runtime.current_room_id().unwrap(), "tundra_expanse");
    runtime.run_turn("go south").expect("back to mist");
    assert_eq!(runtime.current_room_id().unwrap(), "exterior_mist");
}

#[test]
fn soma_take_and_read_diary_from_child_coat_feature() {
    let pack = load_named_pack("soma", Some("en")).expect("soma loads");
    let runtime = CinderRuntime::new(pack, false).expect("runtime creates");

    // Walk out to makeshift shelter
    runtime.run_turn("go downstairs").expect("downstairs");
    runtime.run_turn("open gate").expect("open gate");
    runtime.run_turn("go outside").expect("outside");
    runtime.run_turn("go into the ditch").expect("ditch");
    runtime.run_turn("go into the mist").expect("mist");
    runtime.run_turn("go north").expect("expanse");
    runtime.run_turn("go north").expect("drift");
    runtime.run_turn("go north").expect("ridge");
    runtime.run_turn("go east").expect("shelter");
    assert_eq!(runtime.current_room_id().unwrap(), "makeshift_shelter");

    // 1. Inspect the child's coat feature - lists the diary in the pocket
    let coat_inspect = runtime.run_turn("x coat").expect("x coat");
    assert!(coat_inspect.text().contains("Tattered Oilcloth Diary"));
    assert!(
        coat_inspect
            .text()
            .contains("Tucked inside the frozen pocket")
    );

    // 2. Read the diary directly on the coat before picking it up
    let state_before = runtime.export_state().unwrap();
    assert_eq!(state_before.story_vars.get("clue_diary_found"), None);
    assert_eq!(
        state_before.feature_item_count("makeshift_shelter", "child_coat", "family_diary"),
        1
    );

    let read_on_coat = runtime.run_turn("read diary").expect("read diary");
    assert!(
        read_on_coat
            .text()
            .contains("Mikhail never came back from the mine")
    );
    assert!(read_on_coat.text().contains("brass wedding band"));
    assert!(read_on_coat.text().contains("little pine sparrow"));

    let state_after_read = runtime.export_state().unwrap();
    assert_eq!(
        state_after_read.story_vars.get("clue_diary_found"),
        Some("true")
    );
    assert!(!state_after_read.has_item("family_diary"));

    // 3. Take the diary off the coat into player inventory
    let take_res = runtime.run_turn("take diary").expect("take diary");
    assert!(
        take_res
            .text()
            .to_lowercase()
            .contains("tattered oilcloth diary")
    );

    let state_after_take = runtime.export_state().unwrap();
    assert!(state_after_take.has_item("family_diary"));
    assert_eq!(
        state_after_take.feature_item_count("makeshift_shelter", "child_coat", "family_diary"),
        0
    );

    // 4. Once taken, inspecting the coat no longer lists the diary
    let coat_inspect_empty = runtime.run_turn("x coat").expect("x coat empty");
    assert!(
        !coat_inspect_empty
            .text()
            .contains("Tattered Oilcloth Diary")
    );
}

#[test]
fn soma_take_dynamic_husk_accepts_title_cased_and_formatted_names() {
    let pack = cinder_core::content::loader::load_named_pack("soma", Some("en")).unwrap();
    let husk1 = pack.generate_dynamic_drop("slime_mite", 1).unwrap();
    let husk2 = pack.generate_dynamic_drop("slime_mite", 2).unwrap();
    let husk1_id = husk1.id.clone();
    let husk2_id = husk2.id.clone();
    let pack_clone = pack.clone();
    pack_clone.insert_dynamic_item(husk1);
    pack_clone.insert_dynamic_item(husk2);
    let mut state = cinder_core::engine::state::WorldState::new(&pack_clone);
    state.current_room_id = "exterior_mist".to_string();
    state.add_item_to_storage(
        &husk1_id,
        cinder_core::content::types::ItemStorageTarget::CurrentRoom,
        "exterior_mist",
    );
    state.add_item_to_storage(
        &husk2_id,
        cinder_core::content::types::ItemStorageTarget::CurrentRoom,
        "exterior_mist",
    );

    let runtime =
        cinder_core::engine::runtime::CinderRuntime::from_state(pack_clone, state, false).unwrap();

    // Take using label or alias
    let out1 = runtime
        .run_turn("Take Slime Mite Husk")
        .expect("take Slime Mite Husk");
    assert!(!out1.text().contains("There's no such thing here to take"));
    assert!(out1.text().to_lowercase().contains("slime mite husk"));
    let state1 = runtime.export_state().unwrap();
    assert!(state1.has_item(&husk1_id) || state1.has_item(&husk2_id));

    // Take the remaining husk
    let out2 = runtime.run_turn("take husk").expect("take husk");
    assert!(!out2.text().contains("There's no such thing here to take"));
    assert!(out2.text().to_lowercase().contains("slime mite husk"));
    let state2 = runtime.export_state().unwrap();
    assert!(state2.has_item(&husk1_id) && state2.has_item(&husk2_id));
}

#[test]
fn soma_take_raw_uuid_husk_from_unregistered_state() {
    let pack = cinder_core::content::loader::load_named_pack("soma", Some("en")).unwrap();
    let mut state = cinder_core::engine::state::WorldState::new(&pack);
    state.current_room_id = "exterior_mist".to_string();
    let uuid_husk_id = "Husk-0736a701-5a99-444c-A6fa-8372878caddd";
    state.add_item_to_storage(
        uuid_husk_id,
        cinder_core::content::types::ItemStorageTarget::CurrentRoom,
        "exterior_mist",
    );

    // Pack has NOT had insert_dynamic_item called for this uuid beforehand!
    let runtime =
        cinder_core::engine::runtime::CinderRuntime::from_state(pack, state, false).unwrap();

    // Verify item_label does NOT surface the raw UUID
    assert_eq!(
        runtime.content().item_label(uuid_husk_id),
        "Slime Mite Husk"
    );

    // 1. Take by raw UUID command (as sent by UI button or command execution)
    let out = runtime
        .run_turn(&format!("take {uuid_husk_id}"))
        .expect("take raw uuid husk");
    assert!(!out.text().contains("There's no such thing here to take"));
    assert!(out.text().to_lowercase().contains("slime mite husk"));
    let state1 = runtime.export_state().unwrap();
    assert!(state1.has_item(uuid_husk_id));
}

#[test]
fn soma_furnace_individualizes_seven_mites_and_four_stalkers() {
    let pack = load_named_pack("soma", Some("en")).expect("soma loads");
    let mut state = cinder_core::engine::state::WorldState::new(&pack);
    state.current_room_id = "gatehouse_lower".to_string();

    // Generate 7 distinct mite husks and 4 distinct stalker husks
    let mut mite_ids = Vec::new();
    for i in 1..=7 {
        let husk = pack.generate_dynamic_drop("slime_mite", i).unwrap();
        let id = husk.id.clone();
        pack.insert_dynamic_item(husk.clone());
        state.dynamic_items.insert(id.clone(), husk);
        state.add_item(&id);
        mite_ids.push(id);
    }
    let mut stalker_ids = Vec::new();
    for i in 1..=4 {
        let husk = pack.generate_dynamic_drop("slime_stalker", i).unwrap();
        let id = husk.id.clone();
        pack.insert_dynamic_item(husk.clone());
        state.dynamic_items.insert(id.clone(), husk);
        state.add_item(&id);
        stalker_ids.push(id);
    }

    let runtime = CinderRuntime::from_state(pack, state, false).expect("runtime starts");
    let opts = runtime
        .panel_options(&cinder_core::content::types::PanelDataSource::FeatureInteractions)
        .expect("feature interactions");

    let mite_opts: Vec<_> = opts
        .iter()
        .filter(|o| o.title == "Feed Slime Mite Husk into furnace")
        .collect();
    let stalker_opts: Vec<_> = opts
        .iter()
        .filter(|o| o.title == "Feed Slime Stalker Husk into furnace")
        .collect();

    assert_eq!(
        mite_opts.len(),
        7,
        "expected 7 mite husk feed options, got {}",
        mite_opts.len()
    );
    assert_eq!(
        stalker_opts.len(),
        4,
        "expected 4 stalker husk feed options, got {}",
        stalker_opts.len()
    );

    // Verify descriptions / keepsakes are NOT revealed in menu_text (spoiler prevention)
    for opt in &mite_opts {
        assert!(
            opt.menu_text.is_empty(),
            "option {} should not reveal description in menu_text",
            opt.id
        );
    }

    // Incinerate a specific mite husk
    let target_mite = &mite_ids[2]; // 3rd mite
    let out = runtime
        .run_turn(&format!(
            "do reclamation_furnace:burn_mite_husk:{target_mite}"
        ))
        .expect("burn 3rd mite");
    assert!(out.text().contains("+50 Star Points!"));
    let state_after = runtime.export_state().unwrap();
    assert!(
        !state_after.has_item(target_mite),
        "burned husk should be removed"
    );
    assert_eq!(
        state_after.item_count(&mite_ids[0]),
        1,
        "other husks should remain"
    );
    assert_eq!(
        state_after.item_count(&mite_ids[1]),
        1,
        "other husks should remain"
    );
}

#[test]
fn soma_inspecting_any_husk_reveals_personal_item_as_clue() {
    let pack = load_named_pack("soma", Some("en")).expect("soma loads");
    let runtime = CinderRuntime::new(pack.clone(), false).expect("runtime starts");

    // Advance to tundra_ridge and defeat stalker and mites
    runtime.run_turn("go downstairs").expect("downstairs");
    runtime.run_turn("open gate").expect("open gate");
    runtime.run_turn("go outside").expect("outside");
    runtime.run_turn("go into the ditch").expect("ditch");
    runtime.run_turn("go into the mist").expect("mist");
    runtime.run_turn("go north").expect("expanse");
    runtime.run_turn("go north").expect("drift");
    runtime.run_turn("go north").expect("ridge");

    let mut state = runtime.export_state().expect("export state");
    let hp_stalker = state.actor_stat("slime_stalker", "hp");
    let hp1 = state.actor_stat(SOMA_MITE_1_ID, "hp");
    state
        .adjust_actor_stat(&pack, "slime_stalker", "hp", -(hp_stalker - 1))
        .expect("reduce stalker hp");
    state
        .adjust_actor_stat(&pack, SOMA_MITE_1_ID, "hp", -(hp1 - 1))
        .expect("reduce mite 1 hp");
    let runtime = CinderRuntime::from_state(pack.clone(), state, false).expect("runtime");

    runtime
        .run_turn("attack slime_stalker")
        .expect("kill stalker");
    runtime
        .run_turn(&format!("attack {SOMA_MITE_1_ID}"))
        .expect("kill mite 1");

    // Before inspection, clue is not yet found
    let state = runtime.export_state().expect("state");
    assert_eq!(state.story_vars.get("clue_husk_found"), None);

    // Case 1: Inspect stalker husk -> sees wedding ring and photograph
    let stalker_out = runtime
        .run_turn("look at slime_stalker_husk")
        .expect("look at stalker husk");
    assert!(stalker_out.text().contains("brass wedding ring"));
    assert!(stalker_out.text().contains("photograph"));

    // Observation is the clue: story var is set, but NO physical items added to inventory
    let state = runtime.export_state().expect("state after stalker inspect");
    assert_eq!(state.story_vars.get("clue_husk_found"), Some("true"));
    assert_eq!(
        state.inventory.player_inventory.len(),
        0,
        "no loose items added to player inventory (weapons are equipped)"
    );

    // Case 2: Inspecting mite husk -> sees carved wooden sparrow toy
    let mite1_out = runtime
        .run_turn("look at slime_mite_husk")
        .expect("look at mite");
    assert!(mite1_out.text().contains("carved wooden sparrow toy"));

    // Case 3: Burning a husk does not lock out Clue 1 if another husk is inspected
    // Start fresh scenario where player burns stalker husk first
    let runtime2 = CinderRuntime::new(pack.clone(), false).expect("runtime2 starts");
    runtime2.run_turn("go downstairs").expect("downstairs");
    let mut state2 = runtime2.export_state().expect("state2");
    state2.acquire_player_item(&pack, "slime_stalker_husk");
    state2.add_item_to_storage(
        "slime_mite_husk",
        cinder_core::content::types::ItemStorageTarget::CurrentRoom,
        "gatehouse_lower",
    );
    let runtime2 = CinderRuntime::from_state(pack.clone(), state2, false).expect("runtime2");

    // Burn stalker husk in furnace without inspecting it
    runtime2.run_turn("burn stalker husk").expect("burn husk");
    let state2 = runtime2.export_state().expect("state2 after burn");
    assert_eq!(state2.story_vars.get("clue_husk_found"), None);

    // Inspect the remaining mite husk -> observation still triggers the clue!
    runtime2
        .run_turn("look at slime_mite_husk")
        .expect("inspect remaining husk");
    let state2 = runtime2.export_state().expect("state2 after mite inspect");
    assert_eq!(
        state2.story_vars.get("clue_husk_found"),
        Some("true"),
        "observing any husk provides the clue"
    );
}

#[test]
fn soma_clue_bot_comfort_scene_triggers_when_bumble_low_health_after_combat() {
    let pack = load_named_pack("soma", Some("en")).expect("soma loads");
    let runtime = CinderRuntime::new(pack.clone(), false).expect("runtime starts");

    // Advance downstairs to gatehouse_lower where Pip and Bumble are
    runtime.run_turn("go downstairs").expect("downstairs");
    assert_eq!(runtime.current_room_id().unwrap(), "gatehouse_lower");

    let mut state = runtime.export_state().expect("export state");
    let health_stat = &pack.settings.combat.health_stat_id;

    // Bumble starts with 25 HP. Reduce Bumble to 10 HP (< 50% health)
    let bumble_hp = state.actor_stat("bot_bumble", health_stat);
    state
        .adjust_actor_stat(&pack, "bot_bumble", health_stat, -(bumble_hp - 10))
        .expect("reduce bumble hp to 10");

    // Before combat ends or when hostiles are present: simulate a hostile in gatehouse_lower
    state.set_actor_room("slime_stalker", "gatehouse_lower");
    let runtime_combat =
        CinderRuntime::from_state(pack.clone(), state, false).expect("runtime with enemy in room");

    // A turn passes with enemy still in room -> comfort scene does NOT trigger during active combat
    let out = runtime_combat.run_turn("look").expect("look in combat");
    assert!(!out.text().contains("Дядя Артур"));
    let state = runtime_combat.export_state().expect("state");
    assert_eq!(state.story_vars.get("clue_bot_found"), None);

    // Now defeat the enemy (combat ends in the room)
    let mut state = runtime_combat.export_state().expect("state");
    let stalker_hp = state.actor_stat("slime_stalker", health_stat);
    state
        .adjust_actor_stat(&pack, "slime_stalker", health_stat, -(stalker_hp - 1))
        .expect("reduce stalker hp to 1");
    let runtime_end_combat =
        CinderRuntime::from_state(pack.clone(), state, false).expect("runtime");

    let attack_out = runtime_end_combat
        .run_turn("attack slime_stalker")
        .expect("defeat stalker");
    let text = attack_out.text();

    // The comfort scene triggers because combat ended, Bumble is < 50% HP, and Soma is in the room
    assert!(
        text.contains("Дядя Артур"),
        "expected Russian dialogue in: {text}"
    );
    assert!(
        text.contains("I'm alright, Pyotr"),
        "expected Arthur's response in: {text}"
    );
    assert!(
        text.contains("scrambled frequency bleed"),
        "expected Soma's rationalization in: {text}"
    );
    assert!(
        !text.contains("There are no synthetic beeps"),
        "did not expect heavy-handed narration in: {text}"
    );
    assert!(
        !text.contains("terrified men"),
        "did not expect spoilery exposition in: {text}"
    );

    // Verify dialogue lines are rendered with Speech kind, speaker, and target
    let pip_speech = attack_out
        .lines
        .iter()
        .find(|l| l.text.contains("Дядя Артур"))
        .expect("pip speech line");
    assert_eq!(
        pip_speech.kind,
        cinder_core::engine::narrative::NarrativeLineKind::Speech
    );
    assert_eq!(pip_speech.speaker.as_deref(), Some("Pip"));
    assert_eq!(pip_speech.target.as_deref(), Some("Bumble"));

    let bumble_speech = attack_out
        .lines
        .iter()
        .find(|l| l.text.contains("I'm alright, Pyotr"))
        .expect("bumble speech line");
    assert_eq!(
        bumble_speech.kind,
        cinder_core::engine::narrative::NarrativeLineKind::Speech
    );
    assert_eq!(bumble_speech.speaker.as_deref(), Some("Bumble"));
    assert_eq!(bumble_speech.target.as_deref(), Some("Pip"));

    let state = runtime_end_combat
        .export_state()
        .expect("state after scene");
    assert_eq!(state.story_vars.get("clue_bot_found"), Some("true"));

    // Verify it is a one-shot scene: subsequent turn does not repeat it
    let next_turn = runtime_end_combat.run_turn("look").expect("look again");
    assert!(!next_turn.text().contains("Дядя Артур"));
}

#[test]
fn soma_clue_bot_comfort_scene_triggers_upon_returning_to_room_with_damaged_bumble() {
    let pack = load_named_pack("soma", Some("en")).expect("soma loads");
    let runtime = CinderRuntime::new(pack.clone(), false).expect("runtime starts");

    // Player starts at watchtower_top
    assert_eq!(runtime.current_room_id().unwrap(), "watchtower_top");

    let mut state = runtime.export_state().expect("export state");
    let health_stat = &pack.settings.combat.health_stat_id;

    // Bumble is in gatehouse_lower with 8 HP (< 50%)
    let bumble_hp = state.actor_stat("bot_bumble", health_stat);
    state
        .adjust_actor_stat(&pack, "bot_bumble", health_stat, -(bumble_hp - 8))
        .expect("reduce bumble hp");
    let runtime = CinderRuntime::from_state(pack.clone(), state, false).expect("runtime");

    // Before entering, clue is not found
    let state = runtime.export_state().expect("state");
    assert_eq!(state.story_vars.get("clue_bot_found"), None);

    // Player walks downstairs to gatehouse_lower
    let move_out = runtime.run_turn("go downstairs").expect("go downstairs");
    let text = move_out.text();

    assert!(text.contains("Дядя Артур"));
    assert!(text.contains("I'm alright, Pyotr"));

    let state = runtime.export_state().expect("state after entering");
    assert_eq!(state.story_vars.get("clue_bot_found"), Some("true"));
}

#[test]
fn soma_bumble_guarding_outside_protects_gate_from_slimes() {
    let pack = load_named_pack("soma", Some("en")).expect("soma loads");
    let runtime = CinderRuntime::new(pack.clone(), false).expect("runtime starts");

    // 1. Player moves downstairs with Bumble
    runtime.run_turn("go downstairs").expect("downstairs");
    runtime.run_turn("order pip repair").expect("repair gate");

    // 2. Order Bumble to follow, open gate, go outside to exterior_gate
    runtime
        .run_turn("order bumble follow")
        .expect("bumble follow");
    runtime.run_turn("open gate").expect("open gate");
    runtime.run_turn("go outside").expect("outside");

    // 3. Station Bumble to guard at exterior_gate
    runtime
        .run_turn("order bumble guard")
        .expect("bumble guard");

    // Close the gate from outside using the winch so the gate is closed
    runtime.run_turn("close gate").expect("close gate");

    // Complete Mission 0 so wave advances
    let mut state = runtime.export_state().expect("state");
    let _ = state.story_vars.set("mission_0_completed", "true");
    let runtime = CinderRuntime::from_state(pack.clone(), state, false).expect("runtime starts");

    // 4. Advance ticks until the slimes arrive at exterior_gate and attack (30 ticks to reach gate + attack)
    let mut strike_lines = Vec::new();
    for _ in 0..35 {
        let tick = runtime.run_tick().expect("advance tick");
        let t = tick
            .lines
            .iter()
            .map(|l| l.text.as_str())
            .collect::<Vec<_>>()
            .join(" ");
        if !t.is_empty() {
            strike_lines.push(t);
        }
        if strike_lines.iter().any(|l| l.contains("Bumble")) {
            break;
        }
    }

    let all_text = strike_lines.join(" ");
    assert!(
        all_text.contains("Bumble"),
        "hostiles must attack Bumble when he is guarding outside: {all_text}"
    );

    // The gate integrity MUST still be 100% because Bumble held the line!
    let state = runtime.export_state().expect("state after strike");
    assert_eq!(
        state.feature_integrity(&pack, "exterior_gate", "iron_gate"),
        100,
        "gate must remain at 100% while Bumble guards outside"
    );

    // Bumble's HP must have dropped from absorbing the assault
    let bumble_hp = state.actor_stat("bot_bumble", "hp");
    assert!(
        bumble_hp < 25,
        "Bumble should take damage while guarding: {bumble_hp}"
    );
}

#[test]
fn soma_clock_driven_dynamic_waves_progression_and_collapse() {
    let mut pack = load_named_pack("soma", Some("en")).expect("soma loads");
    pack.generator = Arc::new(SomaTestWaveGenerator(Arc::clone(&pack.dynamic_drops)));
    pack.prefetch = Arc::new(PrefetchBuffer::new(pack.generator.clone()));
    let runtime = CinderRuntime::new(pack.clone(), false).expect("runtime starts");

    // 1. Before Mission 0 is completed, Wave 1 is delayed
    let state = runtime.export_state().expect("initial state");
    assert_eq!(state.story_vars.get("soma_wave"), None);

    // Complete Mission 0 -> Wave 1 triggers
    let mut state = runtime.export_state().expect("state");
    let _ = state.story_vars.set("mission_0_completed", "true");
    let runtime = CinderRuntime::from_state(pack.clone(), state, false).expect("runtime starts");
    runtime.run_turn("look").expect("look w1");
    let state = runtime.export_state().expect("state w1");
    let start_time = state.clock.current_time_seconds;
    assert_eq!(state.story_vars.get("soma_wave"), Some("1"));

    // 2. Advance clock by Wave 1 duration (120s) -> Wave 1 completes and enters 180s Cooldown
    let mut state = runtime.export_state().expect("state");
    state.clock.current_time_seconds = start_time + 121;
    let runtime = CinderRuntime::from_state(pack.clone(), state, false).expect("runtime w1 end");
    let out = runtime.run_turn("look").expect("look w1 end");
    let state = runtime.export_state().expect("state w1 end");
    assert_eq!(state.story_vars.get("soma_wave_1_completed"), Some("true"));
    assert_eq!(state.story_vars.get("soma_wave_phase"), Some("cooldown"));
    assert!(
        out.text().contains("SECTOR CLEAR") || out.text().contains("operational lull"),
        "expected cooldown announcement: {}",
        out.text()
    );

    // Advance clock past the 180s Cooldown (start_time + 121 + 180 = start_time + 301) -> Wave 2 triggers
    let mut state = runtime.export_state().expect("state");
    let t_w2 = start_time + 302;
    state.clock.current_time_seconds = t_w2;
    let runtime = CinderRuntime::from_state(pack.clone(), state, false).expect("runtime w2");
    let out = runtime.run_turn("look").expect("look w2");
    let state = runtime.export_state().expect("state w2");
    assert_eq!(state.story_vars.get("soma_wave"), Some("2"));
    assert_eq!(state.story_vars.get("soma_wave_phase"), Some("active"));
    assert!(!out.text().is_empty(), "expected wave 2 look narration");
    assert!(
        !state.actors.spawned_actors.is_empty(),
        "expected spawned actors in wave 2"
    );

    // 3. Advance clock by Wave 2 duration (90s) -> Wave 2 completes, enters Cooldown
    let mut state = runtime.export_state().expect("state");
    let t_w2_end = t_w2 + 91;
    state.clock.current_time_seconds = t_w2_end;
    let runtime = CinderRuntime::from_state(pack.clone(), state, false).expect("runtime w2 end");
    runtime.run_turn("look").expect("look w2 end");
    let state = runtime.export_state().expect("state w2 end");
    assert_eq!(state.story_vars.get("soma_wave_2_completed"), Some("true"));
    assert_eq!(state.story_vars.get("soma_wave_phase"), Some("cooldown"));

    // Advance clock past Cooldown (180s) -> Wave 3 triggers
    let mut state = runtime.export_state().expect("state");
    let t_w3 = t_w2_end + 181;
    state.clock.current_time_seconds = t_w3;
    let runtime = CinderRuntime::from_state(pack.clone(), state, false).expect("runtime w3");
    let out = runtime.run_turn("look").expect("look w3");
    let state = runtime.export_state().expect("state w3");
    assert_eq!(state.story_vars.get("soma_wave"), Some("3"));
    assert_eq!(state.story_vars.get("soma_wave_phase"), Some("active"));
    assert!(!out.text().is_empty(), "expected wave 3 look narration");

    // 4. Extended duration: 90s into Wave 3 (duration 240s), still in Wave 3
    let mut state = runtime.export_state().expect("state");
    state.clock.current_time_seconds = t_w3 + 90;
    let runtime = CinderRuntime::from_state(pack.clone(), state, false).expect("runtime breather");
    runtime.run_turn("look").expect("look breather");
    let state = runtime.export_state().expect("state breather");
    assert_eq!(
        state.story_vars.get("soma_wave"),
        Some("3"),
        "Wave 3 should have an extended duration"
    );

    // Wave 3 duration is 240s -> completes, enters Cooldown
    let mut state = runtime.export_state().expect("state");
    let t_w3_end = t_w3 + 241;
    state.clock.current_time_seconds = t_w3_end;
    let runtime = CinderRuntime::from_state(pack.clone(), state, false).expect("runtime w3 end");
    runtime.run_turn("look").expect("look w3 end");

    // 5. Advance past Cooldown (180s) -> Wave 4 triggers
    let mut state = runtime.export_state().expect("state");
    let t_w4 = t_w3_end + 181;
    state.clock.current_time_seconds = t_w4;
    let runtime = CinderRuntime::from_state(pack.clone(), state, false).expect("runtime w4");
    let out = runtime.run_turn("look").expect("look w4");
    let state = runtime.export_state().expect("state w4");
    assert_eq!(state.story_vars.get("soma_wave"), Some("4"));
    assert!(!out.text().is_empty(), "expected wave 4 look narration");

    // Wave 4 duration is 90s -> completes, enters Cooldown
    let mut state = runtime.export_state().expect("state");
    let t_w4_end = t_w4 + 91;
    state.clock.current_time_seconds = t_w4_end;
    let runtime = CinderRuntime::from_state(pack.clone(), state, false).expect("runtime w4 end");
    runtime.run_turn("look").expect("look w4 end");

    // 6. Advance past Cooldown (180s) -> Wave 5 triggers
    let mut state = runtime.export_state().expect("state");
    let t_w5 = t_w4_end + 181;
    state.clock.current_time_seconds = t_w5;
    let runtime = CinderRuntime::from_state(pack.clone(), state, false).expect("runtime w5");
    let out = runtime.run_turn("look").expect("look w5");
    let state = runtime.export_state().expect("state w5");
    assert_eq!(state.story_vars.get("soma_wave"), Some("5"));
    assert!(!out.text().is_empty(), "expected wave 5 look narration");

    // Wave 5 duration is 90s -> completes, enters Cooldown
    let mut state = runtime.export_state().expect("state");
    let t_w5_end = t_w5 + 91;
    state.clock.current_time_seconds = t_w5_end;
    let runtime = CinderRuntime::from_state(pack.clone(), state, false).expect("runtime w5 end");
    runtime.run_turn("look").expect("look w5 end");

    // 7. Advance past Cooldown (180s) -> Wave 6 triggers (duration 240s)
    let mut state = runtime.export_state().expect("state");
    let t_w6 = t_w5_end + 181;
    state.clock.current_time_seconds = t_w6;
    let runtime = CinderRuntime::from_state(pack.clone(), state, false).expect("runtime w6");
    let out = runtime.run_turn("look").expect("look w6");
    let state = runtime.export_state().expect("state w6");
    assert_eq!(state.story_vars.get("soma_wave"), Some("6"));
    assert!(!out.text().is_empty(), "expected wave 6 look narration");

    // Wave 6 duration is 240s -> completes, enters Cooldown
    let mut state = runtime.export_state().expect("state");
    let t_w6_end = t_w6 + 241;
    state.clock.current_time_seconds = t_w6_end;
    let runtime = CinderRuntime::from_state(pack.clone(), state, false).expect("runtime w6 end");
    runtime.run_turn("look").expect("look w6 end");

    // 8. Advance past Cooldown (180s) -> Wave 7 triggers
    let mut state = runtime.export_state().expect("state");
    let t_w7 = t_w6_end + 181;
    state.clock.current_time_seconds = t_w7;
    let runtime = CinderRuntime::from_state(pack.clone(), state, false).expect("runtime w7");
    let out = runtime.run_turn("look").expect("look w7");
    let state = runtime.export_state().expect("state w7");
    assert_eq!(state.story_vars.get("soma_wave"), Some("7"));
    assert!(!out.text().is_empty(), "expected wave 7 look narration");

    // Wave 7 duration is 90s -> completes, enters Cooldown
    let mut state = runtime.export_state().expect("state");
    let t_w7_end = t_w7 + 91;
    state.clock.current_time_seconds = t_w7_end;
    let runtime = CinderRuntime::from_state(pack.clone(), state, false).expect("runtime w7 end");
    runtime.run_turn("look").expect("look w7 end");

    // 9. Advance past Cooldown (180s) -> Wave 8 triggers
    let mut state = runtime.export_state().expect("state");
    let t_w8 = t_w7_end + 181;
    state.clock.current_time_seconds = t_w8;
    let runtime = CinderRuntime::from_state(pack.clone(), state, false).expect("runtime w8");
    let out = runtime.run_turn("look").expect("look w8");
    let state = runtime.export_state().expect("state w8");
    assert_eq!(state.story_vars.get("soma_wave"), Some("8"));
    assert!(!out.text().is_empty(), "expected wave 8 look narration");

    // Wave 8 duration is 90s -> completes, enters Cooldown
    let mut state = runtime.export_state().expect("state");
    let t_w8_end = t_w8 + 91;
    state.clock.current_time_seconds = t_w8_end;
    let runtime = CinderRuntime::from_state(pack.clone(), state, false).expect("runtime w8 end");
    runtime.run_turn("look").expect("look w8 end");

    // 10. Advance past Cooldown (180s) -> Wave 9 triggers
    let mut state = runtime.export_state().expect("state");
    let t_w9 = t_w8_end + 181;
    state.clock.current_time_seconds = t_w9;
    let runtime = CinderRuntime::from_state(pack.clone(), state, false).expect("runtime w9");
    let out = runtime.run_turn("look").expect("look w9");
    let state = runtime.export_state().expect("state w9");
    assert_eq!(state.story_vars.get("soma_wave"), Some("9"));
    assert!(!out.text().is_empty(), "expected wave 9 look narration");

    // 11. Awakening Collapse: trigger soma_awakened
    let mut state = runtime.export_state().expect("state before awakening");
    state.story_vars.set_unchecked("soma_awakened", "true");
    let runtime = CinderRuntime::from_state(pack.clone(), state, false).expect("runtime awakening");
    let out = runtime.run_turn("look").expect("look awakening");
    let state = runtime.export_state().expect("state after awakening");

    // All spawned hostile anomalies must be collapsed / despawned
    assert_eq!(
        state.actors.spawned_actors.len(),
        0,
        "all spawned actors should be routed"
    );
    assert!(
        out.text()
            .contains("A terrible shudder runs through the air"),
        "expected collapse narrative in: {}",
        out.text()
    );
}

#[test]
fn soma_spawned_alien_defeat_drops_husk_and_can_incinerate() {
    use cinder_core::engine::state::{ActorStance, SpawnActorConfig, SpawnActorOutcome};

    let pack = load_named_pack("soma", Some("en")).expect("soma loads");
    let mut state = WorldState::new(&pack);
    state.current_room_id = "exterior_gate".to_string();

    // Spawn a frost crawler in exterior_gate
    let outcome = state.spawn_actor(
        &pack,
        SpawnActorConfig {
            template_id: "frost_crawler",
            room_id: Some("exterior_gate"),
            stance: Some(ActorStance::Hostile),
            follows_player: false,
            scale_with_actor_id: None,
            scale_stat: None,
            max_active_instances: None,
        },
    );
    let SpawnActorOutcome::Success(info) = outcome else {
        panic!("failed to spawn frost_crawler");
    };
    let crawler_id = info.instance_id;

    // Verify crawler has crawler_husk in its inventory initially
    assert_eq!(state.actor_item_count(&crawler_id, "crawler_husk"), 1);

    // Set crawler to 1 HP and boost player strength so one strike defeats it
    state
        .adjust_actor_stat(&pack, &crawler_id, "hp", -15)
        .expect("hp adjust");
    state
        .adjust_actor_stat(&pack, "player", "strength", 20)
        .expect("str adjust");

    let runtime = CinderRuntime::from_state(pack.clone(), state, false).expect("runtime");
    let out = runtime.run_turn("attack crawler").expect("attack crawler");
    assert!(
        out.text().contains("Threat neutralized") || out.text().contains("collapses"),
        "defeat narrative present: {}",
        out.text()
    );
    assert!(
        out.text()
            .contains("Biomass residue recovered: Frost Crawler Husk")
            || out.text().contains("Frost Crawler Husk"),
        "defeat drop narrative present: {}",
        out.text()
    );

    // Verify crawler husk dropped in exterior_gate
    let state = runtime.export_state().expect("state");
    let room_items = state.loose_room_items("exterior_gate");
    assert!(
        room_items
            .iter()
            .any(|(id, count)| id == "crawler_husk" && *count >= 1),
        "crawler_husk must be dropped in exterior_gate: {:?}",
        room_items
    );

    // Take the crawler husk
    let out = runtime.run_turn("take crawler husk").expect("take husk");
    assert!(
        out.text().contains("Frost Crawler Husk")
            || out.text().contains("take")
            || out.text().contains("Taken")
    );
    let state = runtime.export_state().expect("state");
    assert!(state.has_item("crawler_husk"));

    // Move to gatehouse_lower to incinerate it in the furnace
    let mut state = runtime.export_state().expect("state");
    state.current_room_id = "gatehouse_lower".to_string();
    let runtime = CinderRuntime::from_state(pack.clone(), state, false).expect("runtime inside");

    let out = runtime.run_turn("burn crawler husk").expect("burn husk");
    assert!(
        out.text().contains("+100 Star Points!"),
        "expected star points reward in: {}",
        out.text()
    );
    let state = runtime.export_state().expect("state after burn");
    assert!(!state.has_item("crawler_husk"));
}

#[test]
fn soma_player_actions_do_not_advance_clock_only_realtime_ticks_do() {
    let pack = load_named_pack("soma", Some("en")).expect("soma loads");
    let runtime = CinderRuntime::new(pack, false).expect("runtime creates");

    let initial_time = runtime
        .export_state()
        .expect("state")
        .clock
        .current_time_minutes;

    // Running player commands (movement, inspect, take) must not advance the game clock
    runtime.run_turn("go upstairs").expect("move");
    let time_after_move = runtime
        .export_state()
        .expect("state")
        .clock
        .current_time_minutes;
    assert_eq!(
        time_after_move, initial_time,
        "player movement must not advance in-game clock"
    );

    runtime.run_turn("look around").expect("look");
    let time_after_look = runtime
        .export_state()
        .expect("state")
        .clock
        .current_time_minutes;
    assert_eq!(
        time_after_look, initial_time,
        "player look must not advance in-game clock"
    );

    runtime.run_turn("go downstairs").expect("move down");
    let time_after_move_down = runtime
        .export_state()
        .expect("state")
        .clock
        .current_time_minutes;
    assert_eq!(
        time_after_move_down, initial_time,
        "player move downstairs must not advance in-game clock"
    );

    // But running real-time background ticks (run_tick) DOES advance the clock
    runtime.run_tick().expect("realtime tick");
    let time_after_tick = runtime
        .export_state()
        .expect("state")
        .clock
        .current_time_minutes;
    assert_eq!(
        time_after_tick,
        initial_time + 1,
        "background real-time tick must advance in-game clock by tick_minutes_per_turn"
    );
}

#[test]
fn soma_drone_supply_drop_and_mine_detonation_mechanics() {
    let pack = load_named_pack("soma", Some("en")).expect("soma loads");
    let runtime = CinderRuntime::new(pack.clone(), false).expect("runtime creates");

    // 1. Initially, supply drop pod is in state "absent" and does not appear in room interactable options
    let look_opts = runtime.room_interactable_options().expect("look options");
    assert!(
        !look_opts
            .iter()
            .any(|opt| opt.id == "feature:supply_drop_pod"),
        "absent pod should not be visible before drop"
    );

    // 2. Award enough XP to reach Rank 5 (Rank 5 requires 630 total cumulative XP: 50 + 100 + 180 + 300)
    // Moving to gatehouse_lower to simulate furnace incineration
    runtime.run_turn("go downstairs").expect("go downstairs");
    let mut state = runtime.export_state().expect("state");
    // Award 650 XP to trigger Rank 5 promotion
    let mut lines = cinder_core::engine::narrative::NarrativeLines::default();
    cinder_core::engine::reducer::combat::apply_actor_xp_award(
        &mut state, &pack, "player", 650, "player", &mut lines,
    );
    assert_eq!(state.actor_level("player"), 5, "Soma promoted to Rank 5");
    // Check announcement
    let text = lines
        .0
        .iter()
        .map(|l| l.text.as_str())
        .collect::<Vec<_>>()
        .join(" ");
    assert!(
        text.contains("parachuted Requisition Pod 1"),
        "announcement should be made: {text}"
    );

    // Feature state is now "dropped"
    assert_eq!(
        state.feature_state(&pack, "watchtower_top", "supply_drop_pod"),
        Some("dropped".to_string())
    );

    // 3. Soma returns to watchtower_top to retrieve the drop
    state.current_room_id = "watchtower_top".to_string();
    let runtime = CinderRuntime::from_state(pack.clone(), state, false).expect("runtime on top");

    // The pod is now visible in look options!
    let look_opts = runtime.room_interactable_options().expect("look options");
    assert!(
        look_opts
            .iter()
            .any(|opt| opt.id == "feature:supply_drop_pod"),
        "pod is now visible on rooftop"
    );

    // Inspect the pod
    let inspect_pod = runtime
        .run_turn("look at supply drop pod")
        .expect("inspect pod");
    assert!(inspect_pod.text().contains("SOLAR REQUISITION"));
    assert!(inspect_pod.text().contains("СНАБЖЕНИЕ ГАРНИЗОНА"));

    // Open the pod
    let open_pod = runtime.run_turn("open supply drop pod").expect("open pod");
    assert!(open_pod.text().contains("Solar Spark Mines"));
    assert!(open_pod.text().contains("Cryo-Tangle Wire") || open_pod.text().contains("Wire"));

    let state = runtime.export_state().expect("state after open");
    assert_eq!(state.item_count("solar_spark_mine"), 2);
    assert_eq!(state.item_count("barbed_wire_spool"), 2);
    assert_eq!(state.item_count("bot_repair_kit"), 1);

    // 4. Test Bot Repair Kit:
    // Damage Bumble, then give kit to Bumble
    let mut state = runtime.export_state().expect("state");
    state
        .adjust_actor_stat(&pack, "bot_bumble", "hp", -15)
        .expect("damage bumble");
    assert_eq!(state.actor_stat("bot_bumble", "hp"), 10);

    let runtime = CinderRuntime::from_state(pack.clone(), state, false).expect("runtime");
    runtime.run_turn("go downstairs").expect("go downstairs");
    let heal_bumble = runtime
        .run_turn("give bot_repair_kit to bot_bumble")
        .expect("give kit");
    assert!(heal_bumble.text().contains("+25 HP"));

    let state = runtime.export_state().expect("state after heal");
    assert_eq!(state.actor_stat("bot_bumble", "hp"), 25);
    assert_eq!(state.item_count("bot_repair_kit"), 0);

    // 5. Test Landmine deployment via `arm mine` & room-wide AoE blast:
    // Go out to exterior_ditch and arm a mine
    runtime.run_turn("open gate").expect("open gate");
    runtime.run_turn("go outside").expect("outside");
    runtime.run_turn("go into the ditch").expect("ditch");
    let arm_mine = runtime.run_turn("arm mine").expect("arm mine");
    assert!(
        arm_mine.text().contains("twist the brass arming ring"),
        "arming mine should narrate arming: {}",
        arm_mine.text()
    );

    let state = runtime.export_state().expect("state with placed mine");
    assert!(
        state
            .loose_room_items("exterior_ditch")
            .contains(&("solar_spark_mine".to_string(), 1)),
        "placed mine should be in exterior_ditch: {:?}",
        state.loose_room_items("exterior_ditch")
    );
    assert_eq!(state.item_count("solar_spark_mine"), 1);

    // Position two mobs: mite 1 in exterior_mist (will advance into ditch)
    // and mite 2 already in exterior_ditch.
    let mut state = runtime.export_state().expect("state");
    state.set_actor_room(SOMA_MITE_1_ID, "exterior_mist");
    state.set_actor_room(SOMA_MITE_2_ID, "exterior_ditch");
    // Clock at 5 so the next tick (6) triggers movement cadence (multiple of 6)
    state.clock.current_time_minutes = 5;
    let _ = state.story_vars.set("mission_0_completed", "true");

    let runtime = CinderRuntime::from_state(pack.clone(), state, false).expect("runtime");
    // Tick 6: mite 1 advances from exterior_mist to exterior_ditch and triggers the mine!
    let tick = runtime.run_tick().expect("tick into mine");
    let tick_text = tick
        .lines
        .iter()
        .map(|l| l.text.as_str())
        .collect::<Vec<_>>()
        .join(" ");
    assert!(
        tick_text.contains("Solar Spark Mine discharges") || tick_text.contains("CRACK!"),
        "mine detonation must be narrated: {tick_text}"
    );
    assert!(
        tick_text.contains("engulfs all 2 hostiles"),
        "AoE blast must engulf all hostiles in room: {tick_text}"
    );

    let state = runtime.export_state().expect("state after mine");
    // Mine was consumed
    assert!(
        !state
            .loose_room_items("exterior_ditch")
            .iter()
            .any(|(id, _)| id == "solar_spark_mine"),
        "mine is consumed upon detonation"
    );
    // Both mites had 5 HP and took 30 AoE damage -> both defeated!
    assert_eq!(state.actor_stat(SOMA_MITE_1_ID, "hp"), 0);
    assert_eq!(state.actor_stat(SOMA_MITE_2_ID, "hp"), 0);
    assert!(state.actor_is_defeated(SOMA_MITE_1_ID, "hp"));
    assert!(state.actor_is_defeated(SOMA_MITE_2_ID, "hp"));

    // 6. Test planting a mine directly in a room that already has a hostile
    let mut state = runtime.export_state().expect("state");
    // Revive mite 1 with 10 HP in exterior_ditch
    state
        .combat
        .actor_stats
        .entry(SOMA_MITE_1_ID.to_string())
        .or_default()
        .insert("hp".to_string(), 10);
    let runtime = CinderRuntime::from_state(pack, state, false).expect("runtime");
    let plant_mine = runtime
        .run_turn("plant mine")
        .expect("plant mine with hostile");
    assert!(
        plant_mine.text().contains("twist the brass arming ring"),
        "planting mine must narrate arming: {}",
        plant_mine.text()
    );
    assert!(
        plant_mine
            .text()
            .contains("Solar Spark Mine detects alien bio-signatures")
            || plant_mine.text().contains("Solar Spark Mine discharges"),
        "mine must immediately detonate when planted in room with hostile: {}",
        plant_mine.text()
    );
    let state = runtime
        .export_state()
        .expect("state after immediate detonation");
    assert!(state.actor_is_defeated(SOMA_MITE_1_ID, "hp"));
    assert_eq!(state.item_count("solar_spark_mine"), 0);
}

#[test]
fn soma_dynamic_wave_husks_increment_monotonically_across_waves() {
    let mut pack = load_named_pack("soma", Some("en")).expect("soma loads");
    pack.generator = Arc::new(SomaTestWaveGenerator(Arc::clone(&pack.dynamic_drops)));
    pack.prefetch = Arc::new(PrefetchBuffer::new(pack.generator.clone()));
    let runtime = CinderRuntime::new(pack.clone(), false).expect("runtime");

    // Complete Mission 0 to activate wave controller
    let mut state = runtime.export_state().expect("state");
    let _ = state.story_vars.set("mission_0_completed", "true");
    let runtime = CinderRuntime::from_state(pack.clone(), state, false).expect("runtime");

    // Take an initial action so turn_number > 0 and actor ticks advance time
    runtime.run_turn("look").expect("look");

    // Advance 1 tick to initialize wave controllers and wave 0 / initial mobs
    runtime.run_tick().expect("tick 1");

    let state = runtime.export_state().expect("state");
    // Initial mobs have unique UUID husks
    let mite1_inv = state
        .inventory
        .actor_inventories
        .get(SOMA_MITE_1_ID)
        .expect("mite 1 inv");
    let mite2_inv = state
        .inventory
        .actor_inventories
        .get(SOMA_MITE_2_ID)
        .expect("mite 2 inv");
    let stalker_inv = state
        .inventory
        .actor_inventories
        .get("slime_stalker")
        .expect("stalker inv");

    let mite1_husk = mite1_inv.keys().next().unwrap();
    let mite2_husk = mite2_inv.keys().next().unwrap();
    let stalker_husk = stalker_inv.keys().next().unwrap();

    assert!(
        mite1_husk.starts_with("husk-"),
        "mite 1 has UUID husk: {mite1_husk}"
    );
    assert!(
        mite2_husk.starts_with("husk-"),
        "mite 2 has UUID husk: {mite2_husk}"
    );
    assert!(
        stalker_husk.starts_with("husk-"),
        "stalker has UUID husk: {stalker_husk}"
    );
    assert_ne!(
        mite1_husk, mite2_husk,
        "initial mite husks are distinct UUIDs"
    );
    assert_ne!(
        mite1_husk, stalker_husk,
        "mite and stalker husks are distinct UUIDs"
    );

    // Advance clock past Wave 1 (25m) and Cooldown (30m) to minute 56 so Wave 2 starts
    for _ in 0..56 {
        runtime.run_tick().expect("advance to wave 2");
    }

    let state = runtime.export_state().expect("state wave 2");
    assert_eq!(state.story_vars.get("soma_wave"), Some("2"));

    // Find spawned wave 2 actors
    assert!(
        !state.actors.spawned_actors.is_empty(),
        "wave 2 spawned actors exist"
    );

    let mut all_husks = std::collections::HashSet::new();
    all_husks.insert(mite1_husk.clone());
    all_husks.insert(mite2_husk.clone());
    all_husks.insert(stalker_husk.clone());

    let mut spawned_husk_count = 0;
    for actor in state.actors.spawned_actors.values() {
        if let Some(inv) = state.inventory.actor_inventories.get(&actor.id) {
            for husk_id in inv.keys() {
                assert!(
                    husk_id.starts_with("husk-"),
                    "spawned actor has UUID husk: {husk_id}"
                );
                assert!(
                    !all_husks.contains(husk_id),
                    "each spawned actor receives a completely unique UUID husk: {husk_id}"
                );
                all_husks.insert(husk_id.clone());
                spawned_husk_count += 1;
            }
        }
    }
    assert!(
        spawned_husk_count >= 1,
        "wave 2 spawned actors must have dynamically authored husks"
    );
}

#[test]
fn soma_spawned_uuid_actor_movement_narration_uses_display_name_and_no_double_determiner() {
    use cinder_core::engine::state::{
        ActorStance, SpawnActorConfig, SpawnActorOutcome, WorldState,
    };

    let pack = load_named_pack("soma", Some("en")).expect("soma loads");
    let mut state = WorldState::new(&pack);
    state.current_room_id = "exterior_ditch".to_string();
    let _ = state.story_vars.set("mission_0_completed", "true");

    let outcome = state.spawn_actor(
        &pack,
        SpawnActorConfig {
            template_id: "slime_mite",
            room_id: Some("exterior_mist"),
            stance: Some(ActorStance::Hostile),
            follows_player: false,
            scale_with_actor_id: None,
            scale_stat: None,
            max_active_instances: None,
        },
    );
    let SpawnActorOutcome::Success(info) = outcome else {
        panic!("spawn failed");
    };
    let uuid = info.instance_id;

    let runtime = CinderRuntime::from_state(pack, state, false).expect("runtime");
    runtime.run_turn("look").expect("initial look");
    let mut moved_text = String::new();
    for _ in 0..10 {
        let tick = runtime.run_tick().expect("tick");
        let text = tick
            .lines
            .iter()
            .map(|l| l.text.as_str())
            .collect::<Vec<_>>()
            .join(" ");
        if !text.is_empty() {
            moved_text.push_str(&text);
            moved_text.push(' ');
        }
    }

    assert!(
        moved_text.contains("comes in from the Edge of the Mist."),
        "must announce arrival with display name and clean grammar without double 'the The': {moved_text}"
    );
    assert!(
        !moved_text.contains(&uuid),
        "must never leak raw UUID: {moved_text}"
    );
    assert!(
        !moved_text.contains("the The"),
        "must not contain 'the The': {moved_text}"
    );
}

#[test]
fn soma_three_clues_trigger_awakening_and_companion_unmasking() {
    let pack = cinder_core::content::loader::load_named_pack("soma", Some("en")).unwrap();
    let mut state = cinder_core::engine::state::WorldState::new(&pack);

    // Initial check: not awakened, bots have default names
    assert_eq!(state.story_vars.get("soma_awakened"), None);
    let pip_def = pack.actor("bot_pip").unwrap();
    let bumble_def = pack.actor("bot_bumble").unwrap();
    assert_eq!(
        cinder_core::engine::state::display_actor_name(&state, pip_def),
        "Pip"
    );
    assert_eq!(
        cinder_core::engine::state::display_actor_name(&state, bumble_def),
        "Bumble"
    );

    // Put a husk in player inventory so Clue 1 can be inspected
    state.add_item("slime_stalker_husk");

    let runtime =
        cinder_core::engine::runtime::CinderRuntime::from_state(pack.clone(), state, false)
            .unwrap();

    // 1. Inspect husk -> Clue 1 found
    let inspect_husk = runtime.run_turn("x husk").expect("inspect husk");
    assert!(inspect_husk.text().contains("brass wedding ring"));
    assert!(inspect_husk.text().contains("photograph"));
    let state_c1 = runtime.export_state().unwrap();
    assert_eq!(state_c1.story_vars.get("clue_husk_found"), Some("true"));
    assert_eq!(state_c1.story_vars.get("soma_awakened"), None);

    // 2. Injure Bumble and enter gatehouse_lower -> Clue 2 found (bot comfort scene)
    let health_stat = &pack.settings.combat.health_stat_id;
    let mut state_for_c2 = runtime.export_state().unwrap();
    let bumble_hp = state_for_c2.actor_stat("bot_bumble", health_stat);
    state_for_c2
        .adjust_actor_stat(&pack, "bot_bumble", health_stat, -(bumble_hp - 8))
        .expect("reduce bumble hp");
    let runtime =
        cinder_core::engine::runtime::CinderRuntime::from_state(pack.clone(), state_for_c2, false)
            .unwrap();
    let go_downstairs = runtime.run_turn("go downstairs").expect("go downstairs");
    assert!(go_downstairs.text().contains("Дядя Артур"));
    assert!(go_downstairs.text().contains("I'm alright, Pyotr"));
    let state_c2 = runtime.export_state().unwrap();
    assert_eq!(state_c2.story_vars.get("clue_bot_found"), Some("true"));
    assert_eq!(state_c2.story_vars.get("soma_awakened"), None);

    // 3. Go to makeshift shelter where the child coat and diary are
    let mut state_for_c3 = runtime.export_state().unwrap();
    state_for_c3.current_room_id = "makeshift_shelter".to_string();
    let runtime =
        cinder_core::engine::runtime::CinderRuntime::from_state(pack.clone(), state_for_c3, false)
            .unwrap();

    // Read the family diary -> Clue 3 found -> All 3 clues found -> AWAKENING TRIGGERS!
    let awaken_turn = runtime.run_turn("read diary").expect("read diary");
    let text = awaken_turn.text();

    // Verify diary text was shown
    assert!(text.contains("Mikhail never came back from the mine"));

    // Verify glitch & realization narration occurred (Loyalty Chip burnout)
    assert!(text.contains("Loyalty Chip"));
    assert!(text.contains("There are no laser zappers"));
    assert!(text.contains("freezing refugees in tattered coats"));
    assert!(text.contains("Pip and Bumble are not robots"));

    let state_awakened = runtime.export_state().unwrap();
    assert_eq!(
        state_awakened.story_vars.get("clue_diary_found"),
        Some("true")
    );
    assert_eq!(state_awakened.story_vars.get("soma_awakened"), Some("true"));

    // Verify wave controller stopped / completed
    if let Some(controller) = state_awakened
        .wave_controllers
        .get("soma_perimeter_assault")
    {
        assert_eq!(
            controller.status,
            cinder_core::engine::state::WaveControllerStatus::Completed
        );
    }

    // Verify companion transformations
    assert!(state_awakened.is_actor_transformed("bot_pip", "awakening"));
    assert!(state_awakened.is_actor_transformed("bot_bumble", "awakening"));
    assert_eq!(
        cinder_core::engine::state::display_actor_name(&state_awakened, pip_def),
        "Pyotr"
    );
    assert_eq!(
        cinder_core::engine::state::display_actor_name(&state_awakened, bumble_def),
        "Arthur"
    );

    // Move back to gatehouse_lower to inspect Pyotr, Arthur, stalls, and furnace
    let mut state_in_gatehouse = state_awakened.clone();
    state_in_gatehouse.current_room_id = "gatehouse_lower".to_string();
    let runtime = cinder_core::engine::runtime::CinderRuntime::from_state(
        pack.clone(),
        state_in_gatehouse,
        false,
    )
    .unwrap();

    // Inspect room
    let look_gatehouse = runtime.run_turn("look").expect("look gatehouse");
    assert!(
        look_gatehouse
            .text()
            .contains("penal checkpoint and execution post")
    );

    // Inspect Pyotr
    let inspect_pyotr = runtime.run_turn("x pyotr").expect("x pyotr");
    assert!(
        inspect_pyotr
            .text()
            .contains("Pyotr, the young man you called Pip")
    );
    assert!(inspect_pyotr.text().contains("chemical burns on his hands"));

    // Inspect Arthur
    let inspect_arthur = runtime.run_turn("x arthur").expect("x arthur");
    assert!(
        inspect_arthur
            .text()
            .contains("Arthur, the veteran laborer you called Bumble")
    );
    assert!(inspect_arthur.text().contains("Faded US Navy work denim"));

    // Inspect stalls
    let inspect_stalls = runtime.run_turn("x stalls").expect("x stalls");
    assert!(
        inspect_stalls
            .text()
            .contains("Two squalid penal holding cells")
    );

    // Inspect furnace
    let inspect_furnace = runtime.run_turn("x furnace").expect("x furnace");
    assert!(inspect_furnace.text().contains("industrial cremation kiln"));

    // Move to watchtower_top and check awakened descriptions
    let mut state_in_top = runtime.export_state().unwrap();
    state_in_top.current_room_id = "watchtower_top".to_string();
    let runtime =
        cinder_core::engine::runtime::CinderRuntime::from_state(pack.clone(), state_in_top, false)
            .unwrap();

    let look_top = runtime.run_turn("look").expect("look top");
    assert!(
        look_top
            .text()
            .contains("frozen human beings in rags, cut down by your rifle")
    );

    let inspect_rail = runtime.run_turn("x rail").expect("x rail");
    assert!(inspect_rail.text().contains("cold steel receiver"));
    assert!(
        inspect_rail
            .text()
            .contains("forty-seven crossed-out lines")
    );
}

#[test]
fn soma_mission_0_morning_station_prep_tutorial_flow() {
    let pack = load_named_pack("soma", Some("en")).expect("soma loads");
    let runtime = CinderRuntime::new(pack.clone(), false).expect("runtime starts");

    // Initial state: Top of watchtower
    let state = runtime.export_state().expect("initial state");
    assert_eq!(state.current_room_id, "watchtower_top");
    assert_eq!(
        state.feature_integrity(&pack, "exterior_gate", "iron_gate"),
        80,
        "gate integrity should start at 80% due to overnight frost"
    );
    assert_eq!(state.story_vars.get("seedling_watered"), None);
    assert_eq!(state.story_vars.get("gate_repaired"), None);
    assert_eq!(state.story_vars.get("mission_0_completed"), None);
    assert_eq!(state.story_vars.get("soma_wave"), None);

    // Verify initial active objectives from beats.json
    let initial_objs = runtime
        .current_objective_summaries()
        .expect("initial objectives");
    assert_eq!(
        initial_objs.len(),
        3,
        "expected 3 morning prep tutorial objectives"
    );
    let obj_ids: Vec<_> = initial_objs.iter().map(|o| o.stage_id.as_str()).collect();
    assert!(obj_ids.contains(&"m0_water_seedling"));
    assert!(obj_ids.contains(&"m0_repair_gate"));
    assert!(obj_ids.contains(&"m0_clear_ditch_husks"));
    for obj in &initial_objs {
        assert_eq!(obj.quest_title.as_deref(), Some("Morning Station Prep"));
        assert_eq!(obj.quest_kind.as_deref(), Some("main"));
    }

    // Initial look
    runtime.run_turn("look").expect("look top");

    // Inspect desk and wild onion seedling
    let inspect_desk = runtime.run_turn("x desk").expect("x desk");
    assert!(inspect_desk.text().contains("frail wild onion sprout"));

    // Ticks advance, but slimes remain stationary at ridge during Mission 0
    for _ in 1..=6 {
        runtime.run_tick().expect("tick during mission 0");
    }
    let state = runtime.export_state().expect("state at tick 6");
    assert_eq!(
        state.actor_room_id("slime_stalker", "tundra_ridge"),
        "tundra_ridge"
    );

    // --- Step 1: Water the Seedling ---
    let water_out = runtime.run_turn("water seedling").expect("water seedling");
    assert!(
        water_out
            .text()
            .contains("catch fresh powder snow on your mitten")
    );
    let state = runtime.export_state().expect("state after watering");
    assert_eq!(state.story_vars.get("seedling_watered"), Some("true"));
    let post_water_objs = runtime
        .current_objective_summaries()
        .expect("post-water objectives");
    assert_eq!(
        post_water_objs.len(),
        2,
        "watering seedling completes m0_water_seedling"
    );
    let post_water_ids: Vec<_> = post_water_objs
        .iter()
        .map(|o| o.stage_id.as_str())
        .collect();
    assert!(!post_water_ids.contains(&"m0_water_seedling"));
    assert!(post_water_ids.contains(&"m0_repair_gate"));
    assert!(post_water_ids.contains(&"m0_clear_ditch_husks"));

    // --- Step 2: Station Maintenance (Order Pip to repair gate) ---
    runtime.run_turn("go downstairs").expect("go downstairs");
    let inspect_gate = runtime.run_turn("x gate").expect("x gate");
    assert!(inspect_gate.text().contains("Gate Integrity: 80%"));

    let weld_out = runtime
        .run_turn("order pip repair")
        .expect("order pip repair");
    assert!(weld_out.text().contains("Gate integrity restored by +20"));

    let state = runtime.export_state().expect("state after weld");
    assert_eq!(
        state.feature_integrity(&pack, "exterior_gate", "iron_gate"),
        100,
        "gate integrity must now be 100%"
    );
    assert_eq!(state.story_vars.get("gate_repaired"), Some("true"));
    let post_weld_objs = runtime
        .current_objective_summaries()
        .expect("post-weld objectives");
    assert_eq!(
        post_weld_objs.len(),
        1,
        "repairing gate completes m0_repair_gate"
    );
    assert_eq!(post_weld_objs[0].stage_id, "m0_clear_ditch_husks");

    // --- Step 3: Fuel Gathering (Frozen Husks in Ditch) ---
    // Open the gate with the lever
    let open_out = runtime.run_turn("pull lever").expect("pull lever");
    assert!(open_out.text().contains("iron gate slowly lifts open"));

    // Move outside to exterior_gate, then to exterior_ditch
    runtime.run_turn("go outside").expect("go outside");
    runtime.run_turn("go toward the ditch").expect("go ditch");

    // Verify 2 frozen husks in exterior_ditch
    let state = runtime.export_state().expect("state at ditch");
    let ditch_items = state.loose_room_items("exterior_ditch");
    let husk_count = ditch_items
        .iter()
        .find(|(id, _)| id == "slime_mite_husk")
        .map(|(_, c)| *c)
        .unwrap_or(0);
    assert_eq!(husk_count, 2, "ditch should have 2 frozen husks");

    // Take both husks
    runtime.run_turn("take husk").expect("take husk 1");
    runtime.run_turn("take husk").expect("take husk 2");

    let state = runtime.export_state().expect("state carrying husks");
    assert_eq!(
        state.item_count("slime_mite_husk"),
        2,
        "player should carry 2 husks"
    );

    // Return inside to gatehouse_lower
    runtime.run_turn("go toward the wall").expect("toward wall");
    runtime.run_turn("go inside").expect("go inside");

    // Close the gate with the lever
    let close_out = runtime.run_turn("push lever").expect("push lever");
    assert!(close_out.text().contains("iron gate crashes down"));

    // --- Step 4: Incinerate Husks in Furnace ---
    // Burn first husk (+25 Star Points)
    let burn1 = runtime
        .run_turn("feed husk into furnace")
        .expect("burn husk 1");
    assert!(burn1.text().contains("+25 Star Points"));
    assert!(burn1.text().contains("One more fuel sponge to go"));

    let state = runtime.export_state().expect("state after burn 1");
    assert_eq!(state.item_count("slime_mite_husk"), 1);
    assert_eq!(
        state.story_vars.get("mission_0_first_husk_burned"),
        Some("true")
    );
    assert_eq!(state.story_vars.get("mission_0_completed"), None);

    // Burn second husk (Mission 0 complete! +25 Star Points)
    let burn2 = runtime
        .run_turn("feed husk into furnace")
        .expect("burn husk 2");
    assert!(burn2.text().contains("CHORE COMPLETE! +25 STAR POINTS"));
    assert!(burn2.text().contains("initial cluster of bio-anomalies"));

    let state = runtime.export_state().expect("state after burn 2");
    assert_eq!(state.item_count("slime_mite_husk"), 0);
    assert_eq!(
        state.story_vars.get("mission_0_completed"),
        Some("true"),
        "Mission 0 must now be marked complete"
    );

    // Verify m0_clear_ditch_husks transitioned to m0_defend_wall
    let post_m0_objs = runtime
        .current_objective_summaries()
        .expect("post-m0 objectives");
    assert_eq!(post_m0_objs.len(), 1);
    assert_eq!(post_m0_objs[0].stage_id, "m0_defend_wall");
    assert_eq!(
        post_m0_objs[0].quest_title.as_deref(),
        Some("Perimeter Defense: Wave 1")
    );
    assert_eq!(post_m0_objs[0].quest_kind.as_deref(), Some("main"));

    // --- Step 5: Wave 1 Unblocked & Begins ---
    assert_eq!(
        state.story_vars.get("soma_wave"),
        Some("1"),
        "Wave 1 must start immediately after Mission 0"
    );

    // Now slimes advance from tundra_ridge
    for _ in 1..=6 {
        runtime.run_tick().expect("advance tick wave 1");
    }
    let state = runtime.export_state().expect("state after wave 1 tick 6");
    assert_eq!(
        state.actor_room_id("slime_stalker", "tundra_ridge"),
        "tundra_drift",
        "stalker should now march toward gate"
    );
}

#[test]
fn soma_mission_0_furnace_panel_interaction_and_burn_mite_husk_recovery() {
    let pack = load_named_pack("soma", Some("en")).expect("soma loads");
    let runtime = CinderRuntime::new(pack.clone(), false).expect("runtime starts");

    // Give player 2 morning husks in gatehouse_lower
    let mut state = runtime.export_state().expect("state");
    state.current_room_id = "gatehouse_lower".to_string();
    state
        .inventory
        .player_inventory
        .insert("slime_mite_husk".to_string(), 2);
    let runtime = CinderRuntime::from_state(pack.clone(), state, false).expect("runtime");

    // 1. First interaction via panel options (exact web UI path)
    let opts1 = runtime
        .panel_options(&cinder_core::content::types::PanelDataSource::FeatureInteractions)
        .expect("panel options");
    let burn_opt1 = opts1
        .iter()
        .find(|o| o.title == "Feed Slime Mite Husk into furnace")
        .expect("burn option present");
    assert_eq!(
        burn_opt1.command, "do reclamation_furnace:burn_morning_mite_husk_1",
        "first husk burn during Mission 0 must route to burn_morning_mite_husk_1"
    );
    let res1 = runtime.run_turn(&burn_opt1.command).expect("burn 1");
    assert!(res1.text().contains("One more fuel sponge to go"));

    // 2. Second interaction via panel options
    let opts2 = runtime
        .panel_options(&cinder_core::content::types::PanelDataSource::FeatureInteractions)
        .expect("panel options 2");
    let burn_opt2 = opts2
        .iter()
        .find(|o| o.title == "Feed Slime Mite Husk into furnace")
        .expect("burn option 2 present");
    assert_eq!(
        burn_opt2.command, "do reclamation_furnace:burn_morning_mite_husk_2",
        "second husk burn during Mission 0 must route to burn_morning_mite_husk_2"
    );
    let res2 = runtime.run_turn(&burn_opt2.command).expect("burn 2");
    assert!(res2.text().contains("CHORE COMPLETE! +25 STAR POINTS"));

    let state = runtime.export_state().expect("state after burn 2");
    assert_eq!(state.story_vars.get("mission_0_completed"), Some("true"));
    let objs = runtime.current_objective_summaries().expect("objectives");
    assert!(
        objs.iter().any(|o| o.stage_id == "m0_defend_wall"),
        "m0_defend_wall must be active after burning morning husks"
    );

    // 3. Test recovery scenario: Player previously executed generic burn_mite_husk
    let mut recovery_state = WorldState::new(&pack);
    recovery_state.current_room_id = "gatehouse_lower".to_string();
    recovery_state.story_vars.set_unchecked(
        "interaction_used:reclamation_furnace:burn_mite_husk",
        "true",
    );
    assert_eq!(recovery_state.item_count("slime_mite_husk"), 0);
    let recovery_runtime = CinderRuntime::from_state(pack, recovery_state, false).expect("runtime");
    // Next player turn completes m0_clear_ditch_husks
    let _ = recovery_runtime.run_turn("look").expect("look turn");
    let rec_state = recovery_runtime.export_state().expect("state");
    assert_eq!(
        rec_state.story_vars.get("mission_0_completed"),
        Some("true")
    );
    let rec_objs = recovery_runtime
        .current_objective_summaries()
        .expect("rec objectives");
    assert!(
        rec_objs.iter().any(|o| o.stage_id == "m0_defend_wall"),
        "recovery turn must advance clear_ditch_husks to m0_defend_wall"
    );
}

#[test]
fn soma_batch_take_all_and_feed_all_husks_to_furnace() {
    let pack = load_named_pack("soma", Some("en")).expect("soma loads");

    let mut state = WorldState::new(&pack);
    state.current_room_id = "exterior_ditch".to_string();
    // Note: exterior_ditch initially contains 2 slime_mite_husk. We add 1 stalker husk.
    state.add_item_to_storage(
        "slime_stalker_husk",
        cinder_core::content::types::ItemStorageTarget::CurrentRoom,
        "exterior_ditch",
    );

    let runtime = CinderRuntime::from_state(pack.clone(), state, false).expect("runtime");

    // 1. Take all husks in one turn
    let take_result = runtime.run_turn("take all husks").expect("take all husks");
    assert!(
        take_result
            .text()
            .contains("You collect Slime Mite Husk ×2 and Slime Stalker Husk.")
    );

    let state = runtime.export_state().expect("state after take");
    assert_eq!(state.item_count("slime_mite_husk"), 2);
    assert_eq!(state.item_count("slime_stalker_husk"), 1);
    assert_eq!(state.loose_room_items("exterior_ditch").len(), 0);

    // 2. Move to gatehouse_lower to burn all
    let mut state = runtime.export_state().expect("state");
    state.current_room_id = "gatehouse_lower".to_string();
    let runtime = CinderRuntime::from_state(pack, state, false).expect("runtime in gatehouse");

    let furnace_opts = runtime
        .panel_options(&cinder_core::content::types::PanelDataSource::FeatureInteractions)
        .expect("furnace options");
    let burn_all_opt = furnace_opts
        .iter()
        .find(|opt| opt.id == "reclamation_furnace:burn_all_husks")
        .expect("burn all husks option must be offered");
    assert_eq!(burn_all_opt.title, "Feed all husks into furnace");

    let burn_result = runtime
        .run_turn("do reclamation_furnace:burn_all_husks")
        .expect("burn all turn");
    assert!(
        burn_result
            .text()
            .contains("You heave all 3 frozen husks into the roaring furnace hopper")
    );
    assert!(burn_result.text().contains("+150 Star Points!"));

    let final_state = runtime.export_state().expect("final state");
    assert_eq!(final_state.item_count("slime_mite_husk"), 0);
    assert_eq!(final_state.item_count("slime_stalker_husk"), 0);
    assert_eq!(
        final_state.story_vars.get("mission_0_completed"),
        Some("true")
    );
}

#[test]
fn soma_rewards_and_tactical_defenses() {
    let pack = load_named_pack("soma", Some("en")).expect("soma loads");

    // 1. Validate supply drop definitions for Pods 1 through 5
    assert_eq!(pack.supply_drops.len(), 5);
    assert_eq!(pack.supply_drops[0].id, "drone_drop_rank_2");
    assert_eq!(pack.supply_drops[0].crate_feature_id, "supply_drop_pod");
    assert_eq!(pack.supply_drops[0].min_rank, 2);
    assert_eq!(pack.supply_drops[0].min_wave, Some(1));

    assert_eq!(pack.supply_drops[1].id, "drone_drop_rank_3");
    assert_eq!(pack.supply_drops[1].crate_feature_id, "supply_drop_pod_2");
    assert_eq!(pack.supply_drops[1].min_rank, 3);
    assert_eq!(pack.supply_drops[1].min_wave, Some(2));

    assert_eq!(pack.supply_drops[2].id, "drone_drop_rank_4");
    assert_eq!(pack.supply_drops[2].crate_feature_id, "supply_drop_pod_3");
    assert_eq!(pack.supply_drops[2].min_rank, 4);
    assert_eq!(pack.supply_drops[2].min_wave, Some(3));

    assert_eq!(pack.supply_drops[3].id, "drone_drop_rank_5");
    assert_eq!(pack.supply_drops[3].crate_feature_id, "supply_drop_pod_4");
    assert_eq!(pack.supply_drops[3].min_rank, 5);
    assert_eq!(pack.supply_drops[3].min_wave, Some(4));

    assert_eq!(pack.supply_drops[4].id, "drone_drop_rank_6");
    assert_eq!(pack.supply_drops[4].crate_feature_id, "supply_drop_pod_5");
    assert_eq!(pack.supply_drops[4].min_rank, 6);
    assert_eq!(pack.supply_drops[4].min_wave, Some(5));

    // 2. Barbed Wire Deployment and Snare Hazard
    let runtime = CinderRuntime::new(pack.clone(), false).expect("runtime creates");
    let mut state = runtime.export_state().expect("export state");
    state.current_room_id = "exterior_ditch".to_string();
    state.add_item("barbed_wire_spool");
    let runtime = CinderRuntime::from_state(pack.clone(), state, false).expect("runtime in ditch");

    let string_wire = runtime.run_turn("string wire").expect("string wire");
    assert!(
        string_wire
            .text()
            .contains("stringing a jagged perimeter snare"),
        "deploying wire narrates placement: {}",
        string_wire.text()
    );

    let mut state = runtime.export_state().expect("state");
    assert_eq!(state.item_count("barbed_wire_spool"), 0);
    assert!(
        state
            .loose_room_items("exterior_ditch")
            .iter()
            .any(|(id, count)| id == "barbed_wire_spool" && *count > 0)
    );

    // Hostile enters ditch and gets lacerated by barbed wire
    state
        .actors
        .actor_room_overrides
        .insert("spore_hulk".to_string(), "exterior_gate".to_string());
    let initial_hp = state.actor_stat("spore_hulk", "hp");

    let output = cinder_core::engine::reducer::apply_events(
        &mut state,
        &pack,
        &[cinder_core::engine::events::TimestampedWorldEvent::now(
            cinder_core::engine::events::WorldEvent::ActorMoved {
                actor_id: "spore_hulk".to_string(),
                from_room_id: "exterior_gate".to_string(),
                to_room_id: "exterior_ditch".to_string(),
            },
        )],
    );

    assert_eq!(
        state.actor_stat("spore_hulk", "hp"),
        initial_hp - 10,
        "barbed wire deals 10 damage to entering hostile"
    );
    let snare_narration = output
        .lines
        .0
        .iter()
        .map(|l| l.text.as_str())
        .collect::<Vec<_>>()
        .join(" ");
    assert!(
        snare_narration.contains("collides violently with the razor-sharp barbed wire"),
        "wire laceration text: {snare_narration}"
    );

    // 3. Sun-Jar Throw and Persistent Fire Patch
    let runtime = CinderRuntime::from_state(pack.clone(), state, false).expect("runtime");
    let mut state = runtime.export_state().expect("state");
    state.add_item("sun_jar_incendiary");
    let runtime = CinderRuntime::from_state(pack.clone(), state, false).expect("runtime");

    let throw_jar = runtime.run_turn("throw sun jar").expect("throw sun jar");
    assert!(
        throw_jar.text().contains("shatter the Radiant Sun-Jar"),
        "throwing sun-jar narrates fire ignition: {}",
        throw_jar.text()
    );
    let mut state = runtime.export_state().expect("state");
    assert_eq!(
        state.story_vars.get("fire_patch_exterior_ditch"),
        Some("4"),
        "fire patch duration starts at 4"
    );

    // Hostile entering burning ditch with wire suffers BOTH wire laceration (10) and fire burn (8)
    state
        .actors
        .actor_room_overrides
        .insert("spore_hulk".to_string(), "exterior_gate".to_string());
    state
        .adjust_actor_stat(&pack, "spore_hulk", "hp", 20)
        .expect("stat");
    let hulk_hp_before_entry = state.actor_stat("spore_hulk", "hp");

    let _output = cinder_core::engine::reducer::apply_events(
        &mut state,
        &pack,
        &[cinder_core::engine::events::TimestampedWorldEvent::now(
            cinder_core::engine::events::WorldEvent::ActorMoved {
                actor_id: "spore_hulk".to_string(),
                from_room_id: "exterior_gate".to_string(),
                to_room_id: "exterior_ditch".to_string(),
            },
        )],
    );

    assert_eq!(
        state.actor_stat("spore_hulk", "hp"),
        hulk_hp_before_entry - 10 - 8,
        "entering room with both wire and fire patch deals both 10 wire damage and 8 fire damage"
    );

    // 4. Weapon Tuning & Upgrades (+ATK bonuses and snipe cooldown reduction)
    let initial_strength = state.actor_stat("player", "strength");

    // Rifle Bolt Tuning Kit: +3 ATK & Snipe cooldown reduced to 1
    state.add_item("rifle_bolt_tuning_kit");
    state.current_room_id = "watchtower_top".to_string();
    let runtime = CinderRuntime::from_state(pack.clone(), state, false).expect("runtime");
    let tune_turn = runtime.run_turn("use rifle_bolt_tuning_kit").expect("tune");
    assert!(
        tune_turn
            .text()
            .contains("+3 ATK, Snipe cooldown reduced to 1 turn"),
        "tune text: {}",
        tune_turn.text()
    );
    let mut state = runtime.export_state().expect("state");
    assert_eq!(
        state.actor_stat("player", "strength"),
        initial_strength + 3,
        "+3 ATK from rifle tuning"
    );
    assert_eq!(state.story_vars.get("soma_rifle_tuned"), Some("true"));

    // Pip Spotter Relay: +3 ATK
    state.add_item("pip_spotter_relay");
    let runtime = CinderRuntime::from_state(pack.clone(), state, false).expect("runtime");
    let relay_turn = runtime.run_turn("use pip_spotter_relay").expect("relay");
    assert!(
        relay_turn.text().contains("+3 ATK"),
        "relay text: {}",
        relay_turn.text()
    );
    let mut state = runtime.export_state().expect("state");
    assert_eq!(
        state.actor_stat("player", "strength"),
        initial_strength + 6,
        "+3 ATK from spotter relay"
    );
    assert_eq!(state.story_vars.get("pip_spotter_installed"), Some("true"));

    // Heavy Chamber Upgrade: +5 ATK
    state.add_item("heavy_chamber_upgrade");
    let runtime = CinderRuntime::from_state(pack.clone(), state, false).expect("runtime");
    let chamber_turn = runtime
        .run_turn("use heavy_chamber_upgrade")
        .expect("chamber");
    assert!(
        chamber_turn.text().contains("+5 ATK"),
        "chamber text: {}",
        chamber_turn.text()
    );
    let mut state = runtime.export_state().expect("state");
    assert_eq!(
        state.actor_stat("player", "strength"),
        initial_strength + 11,
        "+5 ATK from heavy chamber"
    );
    assert_eq!(
        state.story_vars.get("soma_heavy_chamber_installed"),
        Some("true")
    );

    // Verify Snipe cooldown reduction with tuned rifle
    state
        .actors
        .actor_room_overrides
        .insert("spore_hulk".to_string(), "exterior_ditch".to_string());
    state
        .adjust_actor_stat(&pack, "spore_hulk", "hp", 100)
        .expect("stat");
    let runtime = CinderRuntime::from_state(pack.clone(), state, false).expect("runtime on roof");
    let snipe_turn = runtime.run_turn("snipe spore_hulk").expect("snipe");
    assert!(snipe_turn.text().contains("snipes"));

    let state = runtime.export_state().expect("state");
    // With rifle tuned, cooldown of 1 was decremented at turn end, so remaining is 0 (ready immediately!)
    assert_eq!(
        state.action_cooldown_remaining("snipe"),
        0,
        "snipe cooldown is cleared at turn end with tuned rifle"
    );

    // Follow-up snipe on the next turn immediately succeeds without cooldown rejection!
    let second_snipe = runtime
        .run_turn("snipe spore_hulk")
        .expect("immediate follow-up snipe");
    assert!(
        second_snipe.text().contains("snipes"),
        "tuned rifle allows rapid follow-up snipe: {}",
        second_snipe.text()
    );
}

#[test]
fn soma_tactical_training_missions_progression() {
    let pack = load_named_pack("soma", Some("en")).expect("soma loads");
    let runtime = CinderRuntime::new(pack.clone(), false).expect("runtime creates");

    // Start on watchtower_top
    let mut state = runtime.export_state().expect("state");
    state.current_room_id = "watchtower_top".to_string();

    // Verify initial objectives do NOT have any tactical training missions yet
    let objs = runtime.current_objective_summaries().expect("objectives");
    assert!(
        !objs.iter().any(|o| o.stage_id.starts_with("training_")),
        "no training missions active initially"
    );

    // --- Wave 1 Reward: Pod 1 -> Wire Spool -> training_wire ---
    state.set_feature_state(&pack, "watchtower_top", "supply_drop_pod", "dropped");
    let runtime = CinderRuntime::from_state(pack.clone(), state, false).expect("runtime");
    let open_pod_1 = runtime.run_turn("open pod").expect("open pod 1");
    assert!(open_pod_1.text().contains("Cryo-Tangle Wire Spools"));

    let objs = runtime.current_objective_summaries().expect("objectives");
    let wire_obj = objs
        .iter()
        .find(|o| o.stage_id == "training_wire")
        .expect("training_wire mission active");
    assert_eq!(
        wire_obj.quest_title.as_deref(),
        Some("Tactical Training: Cryo-Tangle Wire")
    );
    assert!(
        wire_obj
            .summary
            .contains("Deploy a Cryo-Tangle Wire Spool along the ditch or gate")
    );

    // Deploy wire to complete training_wire
    let deploy_wire = runtime.run_turn("deploy wire").expect("deploy wire");
    assert!(
        deploy_wire.text().contains("Tactical Training Complete"),
        "wire mission completion displayed: {}",
        deploy_wire.text()
    );
    let objs = runtime.current_objective_summaries().expect("objectives");
    assert!(
        !objs.iter().any(|o| o.stage_id == "training_wire"),
        "training_wire is completed and cleared from active objectives"
    );

    // --- Wave 2 Reward: Pod 2 -> Bolt Tuning Kit -> training_tuning ---
    let mut state = runtime.export_state().expect("state");
    state.set_feature_state(&pack, "watchtower_top", "supply_drop_pod_2", "dropped");
    let runtime = CinderRuntime::from_state(pack.clone(), state, false).expect("runtime");
    let open_pod_2 = runtime.run_turn("open field pod 2").expect("open pod 2");
    assert!(open_pod_2.text().contains("Bolt Tuning Kit"));

    let objs = runtime.current_objective_summaries().expect("objectives");
    let tuning_obj = objs
        .iter()
        .find(|o| o.stage_id == "training_tuning")
        .expect("training_tuning mission active");
    assert_eq!(
        tuning_obj.quest_title.as_deref(),
        Some("Tactical Training: Rifle Tuning")
    );
    assert!(
        tuning_obj
            .summary
            .contains("Use the Bolt Tuning Kit from your inventory")
    );

    // Use tuning kit to complete training_tuning
    let use_tuning = runtime
        .run_turn("use rifle_bolt_tuning_kit")
        .expect("use tuning");
    assert!(
        use_tuning.text().contains("Tactical Training Complete"),
        "tuning mission completion displayed: {}",
        use_tuning.text()
    );
    let objs = runtime.current_objective_summaries().expect("objectives");
    assert!(
        !objs.iter().any(|o| o.stage_id == "training_tuning"),
        "training_tuning is completed and cleared from active objectives"
    );

    // --- Wave 3 Reward: Pod 3 -> Radiant Sun-Jar -> training_sun_jar ---
    let mut state = runtime.export_state().expect("state");
    state.set_feature_state(&pack, "watchtower_top", "supply_drop_pod_3", "dropped");
    let runtime = CinderRuntime::from_state(pack.clone(), state, false).expect("runtime");
    let open_pod_3 = runtime
        .run_turn("open incendiary pod 3")
        .expect("open pod 3");
    assert!(open_pod_3.text().contains("Radiant Sun-Jars"));

    let objs = runtime.current_objective_summaries().expect("objectives");
    let sun_obj = objs
        .iter()
        .find(|o| o.stage_id == "training_sun_jar")
        .expect("training_sun_jar mission active");
    assert_eq!(
        sun_obj.quest_title.as_deref(),
        Some("Tactical Training: Radiant Sun-Jar")
    );
    assert!(
        sun_obj
            .summary
            .contains("Throw a Radiant Sun-Jar into a perimeter approach")
    );

    // Throw sun jar to complete training_sun_jar
    let throw_jar = runtime.run_turn("throw sun jar").expect("throw jar");
    assert!(
        throw_jar.text().contains("Tactical Training Complete"),
        "sun jar mission completion displayed: {}",
        throw_jar.text()
    );
    let objs = runtime.current_objective_summaries().expect("objectives");
    assert!(
        !objs.iter().any(|o| o.stage_id == "training_sun_jar"),
        "training_sun_jar is completed and cleared from active objectives"
    );

    // --- Wave 4 Reward: Pod 4 -> Pip Spotter Relay -> training_pip_relay ---
    let mut state = runtime.export_state().expect("state");
    state.set_feature_state(&pack, "watchtower_top", "supply_drop_pod_4", "dropped");
    let runtime = CinderRuntime::from_state(pack.clone(), state, false).expect("runtime");
    let open_pod_4 = runtime
        .run_turn("open specialist pod 4")
        .expect("open pod 4");
    assert!(open_pod_4.text().contains("Spotter Optical Relay"));

    let objs = runtime.current_objective_summaries().expect("objectives");
    let pip_obj = objs
        .iter()
        .find(|o| o.stage_id == "training_pip_relay")
        .expect("training_pip_relay mission active");
    assert_eq!(
        pip_obj.quest_title.as_deref(),
        Some("Tactical Training: Spotter Optical Relay")
    );
    assert!(
        pip_obj
            .summary
            .contains("Install the Spotter Optical Relay on Pip downstairs")
    );

    // Use pip relay to complete training_pip_relay
    let use_relay = runtime
        .run_turn("use pip_spotter_relay")
        .expect("use relay");
    assert!(
        use_relay.text().contains("Tactical Training Complete"),
        "pip relay mission completion displayed: {}",
        use_relay.text()
    );
    let objs = runtime.current_objective_summaries().expect("objectives");
    assert!(
        !objs.iter().any(|o| o.stage_id == "training_pip_relay"),
        "training_pip_relay is completed and cleared from active objectives"
    );

    // --- Wave 5 Reward: Pod 5 -> Heavy Chamber Upgrade -> training_heavy_chamber ---
    let mut state = runtime.export_state().expect("state");
    state.set_feature_state(&pack, "watchtower_top", "supply_drop_pod_5", "dropped");
    let runtime = CinderRuntime::from_state(pack.clone(), state, false).expect("runtime");
    let open_pod_5 = runtime
        .run_turn("open heavy armory pod 5")
        .expect("open pod 5");
    assert!(open_pod_5.text().contains("Heavy Chamber Upgrade"));

    let objs = runtime.current_objective_summaries().expect("objectives");
    let heavy_obj = objs
        .iter()
        .find(|o| o.stage_id == "training_heavy_chamber")
        .expect("training_heavy_chamber mission active");
    assert_eq!(
        heavy_obj.quest_title.as_deref(),
        Some("Tactical Training: Heavy Chamber")
    );
    assert!(
        heavy_obj
            .summary
            .contains("Install the Heavy Chamber Upgrade on your rifle")
    );

    // Use heavy chamber to complete training_heavy_chamber
    let use_chamber = runtime
        .run_turn("use heavy_chamber_upgrade")
        .expect("use heavy chamber");
    assert!(
        use_chamber.text().contains("Tactical Training Complete"),
        "heavy chamber mission completion displayed: {}",
        use_chamber.text()
    );
    let objs = runtime.current_objective_summaries().expect("objectives");
    assert!(
        !objs.iter().any(|o| o.stage_id == "training_heavy_chamber"),
        "training_heavy_chamber is completed and cleared from active objectives"
    );
}
