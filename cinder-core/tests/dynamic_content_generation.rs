use std::sync::Arc;

use cinder_core::content::generator::{
    ActorGenerationContext, DescriptionContext, DynamicContentGenerator, ItemGenerationContext,
    PrefetchBuffer, WaveGenerationContext,
};
use cinder_core::content::loader::load_named_pack;
use cinder_core::content::types::{
    ActorSpawnScheduleDefinition, WaveControllerDefinition, WaveDefinition,
};
use cinder_core::engine::state::{WaveControllerStatus, WorldState};
use cinder_core::engine::waves::step_wave_controllers;

#[test]
fn test_dynamic_wave_advancement_and_actor_generation() {
    let mut pack = load_named_pack("soma", Some("en")).expect("soma pack loads");

    // Create a controller with 1 short authored wave and dynamic expansion enabled
    let authored_wave = WaveDefinition {
        id: "test_wave_1".to_string(),
        duration_minutes: 5,
        cooldown_minutes: None,
        on_start_effects: Vec::new(),
        narrative_lines: vec!["Authored Wave 1 Begins!".to_string()],
        start_message: None,
        actors: Vec::new(),
        spawns: vec![ActorSpawnScheduleDefinition {
            id: Some("w1_squad".to_string()),
            template_id: "slime_mite".to_string(),
            room_id: "tundra_ridge".to_string(),
            batch_size: 1,
            interval_minutes: 1,
            total_count: 1,
            party_order: Some("deploy exterior_gate".to_string()),
            ..Default::default()
        }],
    };

    let controller = WaveControllerDefinition {
        id: "dynamic_test_controller".to_string(),
        start_conditions: Vec::new(),
        start_signal: None,
        stop_conditions: Vec::new(),
        stop_story_var: None,
        rout_on_stop: false,
        rout_message: None,
        initial_delay_minutes: 0,
        wave_cooldown_minutes: 0,
        cooldown_message: None,
        waves: vec![authored_wave],
        repeating: false,
        cycle_scale: Some(0.3),
        dynamic_expansion: true,
    };

    pack.waves = cinder_core::content::types::WavesDefinition::List(vec![controller]);
    let mut state = WorldState::new(&pack);

    // WorldState::new automatically activates wave controllers at game start
    let c_state = state
        .wave_controllers
        .get("dynamic_test_controller")
        .expect("controller activated");
    assert_eq!(c_state.current_wave_index, 0);
    assert_eq!(c_state.status, WaveControllerStatus::Active);

    // Advance clock past Wave 1 duration (5 minutes)
    state.clock.current_time_minutes = c_state.current_wave_started_at + 6;
    let lines2 = step_wave_controllers(&mut state, &pack);

    // Dynamic expansion kicks in: Wave 2 is authored dynamically and activated!
    let c_state2 = state
        .wave_controllers
        .get("dynamic_test_controller")
        .unwrap();
    assert_eq!(c_state2.current_wave_index, 1);
    assert_eq!(c_state2.status, WaveControllerStatus::Active);

    // Dynamic wave was registered in content registry
    let dynamic_wave = pack.wave("dynamic_test_controller_dynamic_1");
    assert!(
        dynamic_wave.is_some(),
        "dynamic wave 2 should be registered in content pack"
    );

    // Check narrative alert emitted for dynamic wave
    assert!(
        !lines2.is_empty(),
        "expected narrative alert lines on wave advancement"
    );
}

#[test]
fn test_prefetch_buffer_with_custom_generator() {
    #[derive(Debug)]
    struct MockGenerator;
    impl DynamicContentGenerator for MockGenerator {
        fn generate_items(
            &self,
            ctx: &ItemGenerationContext,
        ) -> Result<Vec<cinder_core::content::types::ItemDefinition>, String> {
            Ok(vec![cinder_core::content::types::ItemDefinition {
                id: format!("mock-item-{}", ctx.archetype),
                label: format!("Mock {}", ctx.archetype),
                description: "A mysterious mock artifact.".to_string(),
                ..Default::default()
            }])
        }

        fn generate_actors(
            &self,
            ctx: &ActorGenerationContext,
        ) -> Result<Vec<cinder_core::content::types::ActorDefinition>, String> {
            Ok(vec![cinder_core::content::types::ActorDefinition {
                id: format!("mock-actor-{}", ctx.archetype),
                name: format!("Mock {}", ctx.archetype),
                inspect_text: "A strange mock beast.".to_string(),
                ..Default::default()
            }])
        }

        fn generate_wave(&self, ctx: &WaveGenerationContext) -> Result<WaveDefinition, String> {
            Ok(WaveDefinition {
                id: format!("mock_wave_{}", ctx.wave_number),
                duration_minutes: 10,
                cooldown_minutes: None,
                on_start_effects: Vec::new(),
                narrative_lines: vec!["Mock wave surging forward!".to_string()],
                start_message: None,
                actors: Vec::new(),
                spawns: Vec::new(),
            })
        }

        fn generate_description(&self, ctx: &DescriptionContext) -> Result<String, String> {
            Ok(format!("Mock description for {}", ctx.target_id))
        }
    }

    let buffer = PrefetchBuffer::new(Arc::new(MockGenerator));
    let item = buffer.pop_item("alien_relic").expect("pop item");
    assert_eq!(item.id, "mock-item-alien_relic");
    assert_eq!(item.label, "Mock alien_relic");

    let wave_ctx = WaveGenerationContext {
        wave_number: 4,
        ..Default::default()
    };
    buffer.prefetch_wave(&wave_ctx);
    let start = std::time::Instant::now();
    let wave = loop {
        if let Some(w) = buffer.pop_wave() {
            break w;
        }
        if start.elapsed() > std::time::Duration::from_secs(1) {
            panic!("timed out waiting for prefetch wave");
        }
        std::thread::sleep(std::time::Duration::from_millis(5));
    };
    assert_eq!(wave.id, "mock_wave_4");
    assert_eq!(wave.narrative_lines[0], "Mock wave surging forward!");
}

#[test]
fn test_dynamic_actor_spawn_registers_in_content_pack() {
    let mut pack = load_named_pack("soma", Some("en")).expect("soma pack loads");

    let dynamic_wave = WaveDefinition {
        id: "wave_with_dynamic_actor".to_string(),
        duration_minutes: 10,
        cooldown_minutes: None,
        on_start_effects: Vec::new(),
        narrative_lines: vec!["Eerie whispers echo from the depths...".to_string()],
        start_message: None,
        actors: Vec::new(),
        spawns: vec![ActorSpawnScheduleDefinition {
            id: Some("mutant_swarm".to_string()),
            template_id: "mutant_frost_crawler".to_string(),
            room_id: "tundra_ridge".to_string(),
            batch_size: 1,
            interval_minutes: 1,
            total_count: 1,
            party_order: Some("deploy exterior_gate".to_string()),
            ..Default::default()
        }],
    };

    let controller = WaveControllerDefinition {
        id: "mutant_controller".to_string(),
        start_conditions: Vec::new(),
        start_signal: None,
        stop_conditions: Vec::new(),
        stop_story_var: None,
        rout_on_stop: false,
        rout_message: None,
        initial_delay_minutes: 0,
        wave_cooldown_minutes: 0,
        cooldown_message: None,
        waves: vec![dynamic_wave],
        repeating: false,
        cycle_scale: Some(0.2),
        dynamic_expansion: false,
    };

    pack.waves = cinder_core::content::types::WavesDefinition::List(vec![controller]);
    let mut state = WorldState::new(&pack);

    // Initially mutant_frost_crawler does not exist in pack.actors
    assert!(pack.actors.iter().all(|a| a.id != "mutant_frost_crawler"));

    // Activate wave
    step_wave_controllers(&mut state, &pack);

    // Dynamic actor generator authored mutant_frost_crawler and registered it in dynamic_actors!
    assert!(pack.actor("mutant_frost_crawler").is_some());
    let actor = pack.actor("mutant_frost_crawler").unwrap();
    assert!(actor.name.contains("Mutant Frost Crawler"));
    assert!(actor.attackable);
}
