//! Unified dynamic wave and siege execution engine.
//!
//! Drives clock-driven waves, periodic squad dispatches, lane progression,
//! repeatable survival scaling, and objective-based rout conditions.

pub(crate) mod activation;
mod controller;
mod schedule;

pub use controller::step_wave_controllers;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::content::types::{
        ActorDefinition, ActorSpawnScheduleDefinition, Condition, PackMessage,
        WaveControllerDefinition, WaveDefinition, WavesDefinition,
    };
    use crate::engine::state::{ActorStance, SpawnActorConfig, SpawnActorOutcome, WorldState};
    use crate::engine::test_fixtures::{minimal_test_pack, rebuild_test_pack_indexes};

    fn wave_test_pack() -> crate::content::types::ContentPack {
        let mut pack = minimal_test_pack();
        pack.actors.push(ActorDefinition {
            id: "raider".to_string(),
            name: "Raider".to_string(),
            room_id: String::new(),
            ..ActorDefinition::default()
        });
        pack.messages.insert(
            "wave.rout".to_string(),
            PackMessage::Narration("A quiet settles as the raiders retreat.".to_string()),
        );
        pack.waves = WavesDefinition::List(vec![WaveControllerDefinition {
            id: "siege".to_string(),
            clock: Default::default(),
            start_conditions: vec![Condition::parse("siege_started").unwrap()],
            start_signal: None,
            stop_conditions: vec![Condition::parse("siege_stopped").unwrap()],
            stop_story_var: None,
            rout_on_stop: true,
            rout_message: Some("wave.rout".to_string()),
            initial_delay_seconds: 0,
            wave_cooldown_seconds: 0,
            cooldown_message: None,
            waves: vec![WaveDefinition {
                id: "w1".to_string(),
                duration_seconds: 0,
                cooldown_seconds: None,
                on_start_effects: vec![],
                narrative_lines: vec![],
                start_message: None,
                spawns: vec![ActorSpawnScheduleDefinition {
                    id: None,
                    template_id: "raider".to_string(),
                    room_id: "lounge".to_string(),
                    batch_size: 2,
                    interval_seconds: 0,
                    total_count: 2,
                    stop_story_var: String::new(),
                    rout_on_stop: false,
                    rout_message: String::new(),
                    party_order: None,
                }],
            }],
            repeating: false,
            cycle_scale: None,
        }]);
        rebuild_test_pack_indexes(&mut pack);
        pack
    }

    #[test]
    fn rout_on_stop_dismisses_spawned_hostiles_and_keeps_allied_instances() {
        let pack = wave_test_pack();
        let mut state = WorldState::new(&pack);
        state.story_vars.set_unchecked("siege_started", "true");
        let _ = step_wave_controllers(&mut state, &pack);
        assert_eq!(state.actors.spawned_actors.len(), 2);

        // Spawn an additional hostile and charm one existing raider into an ally.
        let extra = state.spawn_actor(
            &pack,
            SpawnActorConfig {
                template_id: "raider",
                room_id: Some("lounge"),
                stance: Some(ActorStance::Hostile),
                follows_player: false,
                scale_with_actor_id: None,
                scale_stat: None,
                max_active_instances: None,
            },
        );
        assert!(matches!(extra, SpawnActorOutcome::Success(..)));
        let allied_id = state.actors.spawned_actors.keys().next().unwrap().clone();
        state.set_stance(&allied_id, ActorStance::Allied);
        assert_eq!(state.actors.spawned_actors.len(), 3);

        state.story_vars.set_unchecked("siege_stopped", "true");
        let lines = step_wave_controllers(&mut state, &pack);
        assert!(
            lines.iter().any(|l| l.text.contains("raiders retreat")),
            "got: {lines:?}"
        );
        assert_eq!(state.actors.spawned_actors.len(), 1);
        assert!(state.actors.spawned_actors.contains_key(&allied_id));
    }
}
