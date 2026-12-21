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
    use crate::content::loader::load_named_pack;
    use crate::engine::state::{ActorStance, SpawnActorConfig, SpawnActorOutcome, WorldState};

    #[test]
    fn test_soma_rout_on_stop_dismisses_spawned_actors() {
        let pack = load_named_pack("soma", Some("en")).expect("soma loads");
        let mut state = WorldState::new(&pack);
        state
            .story_vars
            .set_unchecked("mission_0_completed", "true");
        let _ = step_wave_controllers(&mut state, &pack);

        // Spawn an extra hostile actor alongside Wave 1's 2 Slime Sprouts
        let outcome = state.spawn_actor(
            &pack,
            SpawnActorConfig {
                template_id: "slime_stalker",
                room_id: Some("exterior_gate"),
                stance: Some(ActorStance::Hostile),
                follows_player: false,
                scale_with_actor_id: None,
                scale_stat: None,
                max_active_instances: None,
            },
        );
        assert!(matches!(outcome, SpawnActorOutcome::Success(..)));
        assert_eq!(state.actors.spawned_actors.len(), 3);

        state.story_vars.set_unchecked("soma_awakened", "true");
        let lines = step_wave_controllers(&mut state, &pack);
        assert!(!lines.is_empty());
        assert_eq!(state.actors.spawned_actors.len(), 0);

        // Now test through CinderRuntime::from_state and run_turn("look")
        let runtime =
            crate::engine::runtime::CinderRuntime::new(pack.clone(), false).expect("runtime");
        let mut state = runtime.export_state().expect("export");
        state
            .story_vars
            .set_unchecked("mission_0_completed", "true");
        let _ = step_wave_controllers(&mut state, &pack);
        state.spawn_actor(
            &pack,
            SpawnActorConfig {
                template_id: "slime_stalker",
                room_id: Some("exterior_gate"),
                stance: Some(ActorStance::Hostile),
                follows_player: false,
                scale_with_actor_id: None,
                scale_stat: None,
                max_active_instances: None,
            },
        );
        assert_eq!(state.actors.spawned_actors.len(), 3);
        state.story_vars.set_unchecked("soma_awakened", "true");
        let runtime = crate::engine::runtime::CinderRuntime::from_state(pack.clone(), state, false)
            .expect("from_state");
        let out = runtime.run_turn("look").expect("look");
        assert!(
            out.text()
                .contains("A terrible quiet settles over the snow")
        );
        let state = runtime.export_state().expect("export after");
        assert_eq!(state.actors.spawned_actors.len(), 0);
    }
}
