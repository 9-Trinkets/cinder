//! Unified dynamic wave and siege execution engine.
//!
//! Drives clock-driven waves, periodic squad dispatches, lane progression,
//! repeatable survival scaling, and objective-based rout conditions.

use crate::content::generator::DynamicContentGenerator;
use crate::content::types::{ContentPack, WaveControllerDefinition};
use crate::engine::narrative::{NarrativeLine, NarrativeLines};
use crate::engine::state::{
    ActiveScheduleState, SpawnActorConfig, SpawnActorOutcome, WaveControllerState,
    WaveControllerStatus, WorldState,
};

fn conditions_hold(
    state: &WorldState,
    content: &ContentPack,
    conditions: &[crate::content::types::Condition],
) -> bool {
    crate::engine::conditions::all_hold(
        conditions,
        &crate::engine::conditions::ConditionContext::new(content, state, &state.current_room_id),
    )
}

/// Advances all active wave controllers and activates any pending controllers
/// whose start conditions are met. Returns narrative lines emitted by wave transitions or routs.
pub fn step_wave_controllers(state: &mut WorldState, content: &ContentPack) -> Vec<NarrativeLine> {
    let mut lines = NarrativeLines::default();

    // 1. Activate unstarted wave controllers whose start conditions are met
    for controller_def in content.waves.controllers() {
        if state.wave_controllers.contains_key(&controller_def.id) {
            continue;
        }

        let start_conditions_met = if controller_def.start_conditions.is_empty()
            && controller_def.start_signal.is_none()
        {
            true
        } else {
            !controller_def.start_conditions.is_empty()
                && conditions_hold(state, content, &controller_def.start_conditions)
        };

        if start_conditions_met {
            let now = state.clock.current_time_minutes;
            let is_delayed = controller_def.initial_delay_minutes > 0;
            let status = if is_delayed {
                WaveControllerStatus::Delayed
            } else {
                WaveControllerStatus::Active
            };

            let mut controller_state = WaveControllerState {
                id: controller_def.id.clone(),
                status,
                started_at_minute: now,
                current_wave_index: 0,
                current_wave_started_at: now,
                cycle_count: 0,
                active_schedules: Vec::new(),
            };

            if !is_delayed {
                activate_wave(
                    state,
                    content,
                    &mut lines,
                    &mut controller_state,
                    controller_def,
                    0,
                );
            }

            state
                .wave_controllers
                .insert(controller_def.id.clone(), controller_state);
        }
    }

    // 2. Step active and delayed controllers
    let controller_ids: Vec<String> = state.wave_controllers.keys().cloned().collect();
    for controller_id in controller_ids {
        let Some(controller_def) = content.waves.controller(&controller_id).cloned() else {
            continue;
        };

        let mut controller_state = state.wave_controllers.get(&controller_id).cloned().unwrap();

        if controller_state.status == WaveControllerStatus::Completed {
            continue;
        }

        // Check global stop conditions
        let stop_var_met = controller_def
            .stop_story_var
            .as_ref()
            .is_some_and(|var| crate::engine::turn_policies::story_var_is_truthy(state, var));
        let stop_conds_met = !controller_def.stop_conditions.is_empty()
            && conditions_hold(state, content, &controller_def.stop_conditions);

        if stop_var_met || stop_conds_met {
            controller_state.status = WaveControllerStatus::Completed;
            for sched in &mut controller_state.active_schedules {
                sched.stopped = true;
            }
            if controller_def.rout_on_stop {
                for sched in &controller_state.active_schedules {
                    state.despawn_template_instances(&sched.schedule.template_id);
                }
                let non_allied_spawned: Vec<String> = state
                    .actors
                    .spawned_actors
                    .keys()
                    .filter(|actor_id| {
                        let rel = state.relationship(actor_id);
                        rel.stance != crate::engine::state::ActorStance::Allied
                            && !rel.follows_player
                    })
                    .cloned()
                    .collect();
                for id in non_allied_spawned {
                    state.dismiss_spawned_actor(&id);
                }
            }
            if let Some(rout_msg) = &controller_def.rout_message {
                if let Some(rendered) = content.render_message(rout_msg, &[]) {
                    lines.narration(rendered);
                }
            }
            state
                .wave_controllers
                .insert(controller_id, controller_state);
            continue;
        }

        // Check delayed -> active transition
        if controller_state.status == WaveControllerStatus::Delayed {
            let delay_until = controller_state
                .started_at_minute
                .saturating_add(controller_def.initial_delay_minutes);
            if state.clock.current_time_minutes >= delay_until {
                controller_state.status = WaveControllerStatus::Active;
                controller_state.current_wave_started_at = state.clock.current_time_minutes;
                activate_wave(
                    state,
                    content,
                    &mut lines,
                    &mut controller_state,
                    &controller_def,
                    0,
                );
            }
        }

        // Check wave advancement when active
        if controller_state.status == WaveControllerStatus::Active {
            let current_wave_opt = controller_def
                .waves
                .get(controller_state.current_wave_index)
                .cloned()
                .or_else(|| {
                    content
                        .wave(&format!(
                            "{}_dynamic_{}",
                            controller_def.id, controller_state.current_wave_index
                        ))
                        .cloned()
                });

            if let Some(current_wave) = current_wave_opt {
                let elapsed = state
                    .clock
                    .current_time_minutes
                    .saturating_sub(controller_state.current_wave_started_at);
                if current_wave.duration_minutes > 0 && elapsed >= current_wave.duration_minutes {
                    let next_idx = controller_state.current_wave_index + 1;
                    if next_idx < controller_def.waves.len() {
                        controller_state.current_wave_index = next_idx;
                        controller_state.current_wave_started_at = state.clock.current_time_minutes;
                        activate_wave(
                            state,
                            content,
                            &mut lines,
                            &mut controller_state,
                            &controller_def,
                            next_idx,
                        );
                    } else if controller_def.dynamic_expansion {
                        controller_state.cycle_count += 1;
                        controller_state.current_wave_index = next_idx;
                        controller_state.current_wave_started_at = state.clock.current_time_minutes;
                        activate_wave(
                            state,
                            content,
                            &mut lines,
                            &mut controller_state,
                            &controller_def,
                            next_idx,
                        );
                    } else if controller_def.repeating {
                        controller_state.cycle_count += 1;
                        controller_state.current_wave_index = 0;
                        controller_state.current_wave_started_at = state.clock.current_time_minutes;
                        activate_wave(
                            state,
                            content,
                            &mut lines,
                            &mut controller_state,
                            &controller_def,
                            0,
                        );
                    } else {
                        controller_state.status = WaveControllerStatus::Completed;
                    }
                }
            }
        }

        // Dispatch batches & handle lane routs
        dispatch_active_schedules(
            state,
            content,
            &mut lines,
            &mut controller_state,
            &controller_def,
        );

        state
            .wave_controllers
            .insert(controller_id, controller_state);
    }

    lines.0
}

fn activate_wave(
    state: &mut WorldState,
    content: &ContentPack,
    lines: &mut NarrativeLines,
    controller_state: &mut WaveControllerState,
    controller_def: &WaveControllerDefinition,
    wave_idx: usize,
) {
    let wave_key = format!("{}_dynamic_{}", controller_def.id, wave_idx);
    let wave = if let Some(authored) = controller_def.waves.get(wave_idx) {
        authored.clone()
    } else if let Some(existing) = content.wave(&wave_key) {
        existing.clone()
    } else if let Some(mut popped) = content.prefetch.pop_wave() {
        popped.id = wave_key.clone();
        content.insert_dynamic_wave(popped.clone());
        state.dynamic_waves.insert(wave_key.clone(), popped.clone());
        popped
    } else {
        let default_room = controller_def
            .waves
            .last()
            .and_then(|w| w.spawns.first())
            .map(|s| s.room_id.clone())
            .unwrap_or_else(|| "tundra_ridge".to_string());
        let target_room = controller_def
            .waves
            .last()
            .and_then(|w| w.spawns.first())
            .and_then(|s| s.party_order.as_ref())
            .and_then(|order| order.strip_prefix("deploy "))
            .unwrap_or("exterior_gate")
            .to_string();

        let duration_minutes = match wave_idx + 1 {
            2 => 15,
            3 => 40,
            4 => 15,
            5 => 15,
            6 => 40,
            7 => 15,
            8 => 15,
            9 => 40,
            _ => 20,
        };

        let known_hostile_archetypes: Vec<String> = content
            .actors
            .iter()
            .filter(|a| a.initial_hostile || a.tags.iter().any(|t| t == "hostile"))
            .map(|a| a.id.clone())
            .collect();

        let ctx = crate::content::generator::WaveGenerationContext {
            wave_number: wave_idx + 1,
            category_index: controller_state.cycle_count as usize,
            difficulty_scale: 1.0
                + controller_def.cycle_scale.unwrap_or(0.25)
                    * (controller_state.cycle_count as f32),
            duration_minutes,
            approach_rooms: vec![default_room],
            target_room,
            world_title: content.settings.title.clone(),
            world_description: content.settings.description.clone(),
            world_tags: content.settings.tags.clone(),
            known_hostile_archetypes,
            alert_style: None,
            metadata: std::collections::HashMap::new(),
        };
        let mut generated = content.generator.generate_wave(&ctx).unwrap_or_else(|_| {
            crate::content::generator::ProceduralContentGenerator
                .generate_wave(&ctx)
                .unwrap()
        });
        generated.id = wave_key.clone();
        content.insert_dynamic_wave(generated.clone());
        state.dynamic_waves.insert(wave_key, generated.clone());
        generated
    };

    // Register any dynamic actors defined within the wave
    for actor in &wave.actors {
        let _ = content.dynamic_store.save_actor("default", actor);
        content.insert_dynamic_actor(actor.clone());
        state.dynamic_actors.insert(actor.id.clone(), actor.clone());
    }

    // Pre-fetch the NEXT wave in the background so it's ready ahead of time
    let next_wave_num = wave_idx + 2;
    let next_hostile_archetypes: Vec<String> = content
        .actors
        .iter()
        .filter(|a| a.initial_hostile || a.tags.iter().any(|t| t == "hostile"))
        .map(|a| a.id.clone())
        .collect();
    let next_ctx = crate::content::generator::WaveGenerationContext {
        wave_number: next_wave_num,
        category_index: controller_state.cycle_count as usize,
        difficulty_scale: 1.0
            + controller_def.cycle_scale.unwrap_or(0.25) * (controller_state.cycle_count as f32),
        duration_minutes: 20,
        approach_rooms: vec!["tundra_ridge".to_string()],
        target_room: "exterior_gate".to_string(),
        world_title: content.settings.title.clone(),
        world_description: content.settings.description.clone(),
        world_tags: content.settings.tags.clone(),
        known_hostile_archetypes: next_hostile_archetypes,
        alert_style: None,
        metadata: std::collections::HashMap::new(),
    };
    content.prefetch.prefetch_wave(&next_ctx);

    // Record stage started minutes for compatibility with clock queries
    state
        .stage_started_minutes
        .insert(wave.id.clone(), state.clock.current_time_minutes);

    // Record story var for wave progression
    let wave_var = format!("{}_wave", content.settings.title.to_lowercase());
    state
        .story_vars
        .set_unchecked(&wave_var, &(wave_idx + 1).to_string());

    // Apply on-start effects
    for effect in &wave.on_start_effects {
        let _ = crate::engine::reducer::beat_advance::apply_stage_effect(
            state,
            content,
            effect,
            &mut lines.0,
        );
    }

    // Emit narrative lines
    for line in &wave.narrative_lines {
        lines.narration(line);
    }
    if let Some(msg_key) = &wave.start_message {
        crate::engine::reducer::handlers::push_message(lines, content, msg_key, &[]);
    }

    // Register wave spawns as active schedules
    for spawn_def in &wave.spawns {
        // If template_id actor does not exist in content, create a dynamic definition for it
        if content.actor(&spawn_def.template_id).is_none() {
            let synthesized = crate::content::types::ActorDefinition {
                id: spawn_def.template_id.clone(),
                name: crate::content::generator::title_case(&spawn_def.template_id),
                inspect_text: format!(
                    "An anomaly detected during the siege in {}.",
                    content.settings.title
                ),
                attackable: true,
                initial_hostile: true,
                aliases: vec![
                    spawn_def.template_id.clone(),
                    spawn_def.template_id.replace('_', " "),
                ],
                ..Default::default()
            };
            content.insert_dynamic_actor(synthesized.clone());
            state
                .dynamic_actors
                .insert(spawn_def.template_id.clone(), synthesized);
        }

        let schedule_id = spawn_def
            .id
            .clone()
            .unwrap_or_else(|| spawn_def.template_id.clone());
        state
            .stage_started_minutes
            .insert(schedule_id.clone(), state.clock.current_time_minutes);
        controller_state.active_schedules.push(ActiveScheduleState {
            id: schedule_id,
            schedule: spawn_def.clone(),
            started_at_minute: state.clock.current_time_minutes,
            dispatched_count: 0,
            stopped: false,
        });
    }

    // On wave 0 / initial start, ensure any initial enemy actors (such as the initial mites and stalker)
    // also have individually assigned dynamic husks with unique personal keepsakes.
    if wave_idx == 0 {
        if state
            .inventory
            .actor_inventories
            .contains_key("slime_mite_1")
            && state.story_vars.get("initial_mites_husks_seeded").is_none()
        {
            state
                .story_vars
                .set_unchecked("initial_mites_husks_seeded", "true");
            let husk1 = crate::content::dynamic_generator::generate_single_husk("slime_mite", 1);
            let husk2 = crate::content::dynamic_generator::generate_single_husk("slime_mite", 2);
            let husk1_id = husk1.id.clone();
            let husk2_id = husk2.id.clone();
            let _ = content.dynamic_store.save_item("default", &husk1);
            let _ = content.dynamic_store.save_item("default", &husk2);
            state.dynamic_items.insert(husk1_id.clone(), husk1.clone());
            state.dynamic_items.insert(husk2_id.clone(), husk2.clone());
            content.insert_dynamic_item(husk1);
            content.insert_dynamic_item(husk2);
            state.inventory.actor_inventories.insert(
                "slime_mite_1".to_string(),
                std::collections::HashMap::from([(husk1_id, 1)]),
            );
            state.inventory.actor_inventories.insert(
                "slime_mite_2".to_string(),
                std::collections::HashMap::from([(husk2_id, 1)]),
            );
        }
        if state
            .inventory
            .actor_inventories
            .contains_key("slime_stalker")
            && state
                .story_vars
                .get("initial_stalker_husk_seeded")
                .is_none()
        {
            state
                .story_vars
                .set_unchecked("initial_stalker_husk_seeded", "true");
            let husk = crate::content::dynamic_generator::generate_single_husk("slime_stalker", 1);
            let husk_id = husk.id.clone();
            let _ = content.dynamic_store.save_item("default", &husk);
            state.dynamic_items.insert(husk_id.clone(), husk.clone());
            content.insert_dynamic_item(husk);
            state.inventory.actor_inventories.insert(
                "slime_stalker".to_string(),
                std::collections::HashMap::from([(husk_id, 1)]),
            );
        }
    }
}

fn dispatch_active_schedules(
    state: &mut WorldState,
    content: &ContentPack,
    lines: &mut NarrativeLines,
    controller_state: &mut WaveControllerState,
    controller_def: &WaveControllerDefinition,
) {
    for active_sched in &mut controller_state.active_schedules {
        if active_sched.stopped {
            continue;
        }

        // Check lane stop_story_var
        if !active_sched.schedule.stop_story_var.is_empty()
            && crate::engine::turn_policies::story_var_is_truthy(
                state,
                &active_sched.schedule.stop_story_var,
            )
        {
            active_sched.stopped = true;
            let routed_key = format!("spawn_schedule_routed:{}", active_sched.id);
            if !crate::engine::turn_policies::story_var_is_truthy(state, &routed_key) {
                state.story_vars.set_unchecked(&routed_key, "true");
                let count = state.despawn_template_instances(&active_sched.schedule.template_id);
                if count > 0
                    && !active_sched.schedule.rout_message.is_empty()
                    && let Some(line) = crate::engine::reducer::handlers::rendered_message_line(
                        content,
                        &active_sched.schedule.rout_message,
                        &[("count", count.to_string().as_str())],
                    )
                {
                    lines.push(line);
                }
            }
            continue;
        }

        let interval = active_sched.schedule.interval_minutes.max(1);
        let elapsed = state
            .clock
            .current_time_minutes
            .saturating_sub(active_sched.started_at_minute);
        let due_batches = (elapsed / interval) as usize + 1;
        let due_count = active_sched
            .schedule
            .total_count
            .min(active_sched.schedule.batch_size.saturating_mul(due_batches));

        if active_sched.dispatched_count >= due_count {
            continue;
        }

        let to_spawn = due_count - active_sched.dispatched_count;
        let batch_size = active_sched.schedule.batch_size.max(1);
        let mut current_batch_leader: Option<String> = None;

        for i in 0..to_spawn {
            let spawn_idx = active_sched.dispatched_count + i;
            let outcome = state.spawn_actor(
                content,
                SpawnActorConfig {
                    template_id: &active_sched.schedule.template_id,
                    room_id: Some(&active_sched.schedule.room_id),
                    stance: Some(crate::engine::state::ActorStance::Hostile),
                    follows_player: false,
                    scale_with_actor_id: None,
                    scale_stat: None,
                    max_active_instances: None,
                },
            );

            match outcome {
                SpawnActorOutcome::Success(info) => {
                    active_sched.dispatched_count += 1;

                    // Assign unique dynamic husk drop to this spawned instance
                    let archetype = &active_sched.schedule.template_id;
                    let ctx = crate::content::generator::ItemGenerationContext {
                        archetype: archetype.to_string(),
                        count: 1,
                        start_index: active_sched.dispatched_count.saturating_sub(1),
                        room_id: Some(active_sched.schedule.room_id.clone()),
                        ..Default::default()
                    };
                    let husk = content
                        .prefetch
                        .pop_item(archetype)
                        .or_else(|| {
                            content
                                .generator
                                .generate_items(&ctx)
                                .ok()
                                .and_then(|mut items| items.pop())
                        })
                        .unwrap_or_else(|| {
                            crate::content::dynamic_generator::generate_single_husk(
                                archetype,
                                active_sched.dispatched_count,
                            )
                        });
                    let husk_id = husk.id.clone();
                    let _ = content.dynamic_store.save_item("default", &husk);
                    state.dynamic_items.insert(husk_id.clone(), husk.clone());
                    content.insert_dynamic_item(husk);
                    state.inventory.actor_inventories.insert(
                        info.instance_id.clone(),
                        std::collections::HashMap::from([(husk_id, 1)]),
                    );

                    // If controller has repeating cycle stat scaling
                    if let Some(scale) = controller_def.cycle_scale {
                        if controller_state.cycle_count > 0 {
                            if let Some(template) =
                                content.actor(&active_sched.schedule.template_id)
                            {
                                let multiplier =
                                    1.0 + scale * (controller_state.cycle_count as f32);
                                for (stat_id, base_val) in &template.initial_stats {
                                    let scaled = (*base_val as f32 * multiplier).round() as i32;
                                    state
                                        .combat
                                        .actor_stats
                                        .entry(info.instance_id.clone())
                                        .or_default()
                                        .insert(stat_id.clone(), scaled);
                                }
                            }
                        }
                    }

                    // Assign party orders
                    if let Some(party_order) = &active_sched.schedule.party_order {
                        if spawn_idx % batch_size == 0 {
                            current_batch_leader = Some(info.instance_id.clone());
                            state
                                .relations
                                .party_orders
                                .insert(info.instance_id, party_order.clone());
                        } else {
                            let leader_id = current_batch_leader.clone().or_else(|| {
                                let batch_start = (spawn_idx / batch_size) * batch_size + 1;
                                let candidate =
                                    format!("{}-{batch_start}", active_sched.schedule.template_id);
                                state
                                    .actors
                                    .spawned_actors
                                    .contains_key(&candidate)
                                    .then_some(candidate)
                            });
                            if let Some(leader) = leader_id {
                                state
                                    .relations
                                    .party_orders
                                    .insert(info.instance_id.clone(), "follow".to_string());
                                state.set_followed_actor(&info.instance_id, Some(&leader));
                            }
                        }
                    }
                }
                SpawnActorOutcome::CapacityExceeded { .. }
                | SpawnActorOutcome::TemplateNotFound => {
                    break;
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::content::loader::load_named_pack;

    #[test]
    fn test_soma_rout_on_stop_dismisses_spawned_actors() {
        let pack = load_named_pack("soma", Some("en")).expect("soma loads");
        let mut state = WorldState::new(&pack);

        // Spawn a test actor
        let outcome = state.spawn_actor(
            &pack,
            SpawnActorConfig {
                template_id: "frost_crawler",
                room_id: Some("exterior_gate"),
                stance: Some(crate::engine::state::ActorStance::Hostile),
                follows_player: false,
                scale_with_actor_id: None,
                scale_stat: None,
                max_active_instances: None,
            },
        );
        assert!(matches!(outcome, SpawnActorOutcome::Success(..)));
        assert_eq!(state.actors.spawned_actors.len(), 1);

        state.story_vars.set_unchecked("soma_awakened", "true");
        let lines = step_wave_controllers(&mut state, &pack);
        assert!(!lines.is_empty());
        assert_eq!(state.actors.spawned_actors.len(), 0);

        // Now test through CinderRuntime::from_state and run_turn("look")
        let runtime =
            crate::engine::runtime::CinderRuntime::new(pack.clone(), false).expect("runtime");
        let mut state = runtime.export_state().expect("export");
        state.spawn_actor(
            &pack,
            SpawnActorConfig {
                template_id: "frost_crawler",
                room_id: Some("exterior_gate"),
                stance: Some(crate::engine::state::ActorStance::Hostile),
                follows_player: false,
                scale_with_actor_id: None,
                scale_stat: None,
                max_active_instances: None,
            },
        );
        assert_eq!(state.actors.spawned_actors.len(), 1);
        state.story_vars.set_unchecked("soma_awakened", "true");
        let runtime = crate::engine::runtime::CinderRuntime::from_state(pack.clone(), state, false)
            .expect("from_state");
        let out = runtime.run_turn("look").expect("look");
        assert!(
            out.text()
                .contains("A terrible shudder runs through the air")
        );
        let state = runtime.export_state().expect("export after");
        assert_eq!(state.actors.spawned_actors.len(), 0);
    }
}
