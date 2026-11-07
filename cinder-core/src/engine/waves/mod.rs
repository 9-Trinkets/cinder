//! Unified dynamic wave and siege execution engine.
//!
//! Drives clock-driven waves, periodic squad dispatches, lane progression,
//! repeatable survival scaling, and objective-based rout conditions.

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
            if let Some(current_wave) = controller_def
                .waves
                .get(controller_state.current_wave_index)
            {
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
    let Some(wave) = controller_def.waves.get(wave_idx) else {
        return;
    };

    // Record stage started minutes for compatibility with clock queries
    state
        .stage_started_minutes
        .insert(wave.id.clone(), state.clock.current_time_minutes);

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

    // Generate dynamic husks via the generator at the beginning of each wave,
    // inserting them into the ContentPack and saving them to the dynamic store.
    for spawn_def in &wave.spawns {
        let archetype = &spawn_def.template_id;
        let count = spawn_def.total_count;
        if count > 0 {
            let key = format!("dynamic_husk_count:{archetype}");
            let start_index: usize = state
                .story_vars
                .get(&key)
                .and_then(|v| v.parse().ok())
                .unwrap_or(0);
            let next_index = start_index + count;
            state
                .story_vars
                .set_unchecked(&key, &next_index.to_string());
            let items = crate::content::dynamic_generator::generate_dynamic_husks(
                archetype,
                count,
                start_index,
            );
            content.insert_dynamic_items(items);
        }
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
            let key = "dynamic_husk_count:slime_mite";
            let start_index: usize = state
                .story_vars
                .get(key)
                .and_then(|v| v.parse().ok())
                .unwrap_or(0);
            state
                .story_vars
                .set_unchecked(key, &(start_index + 2).to_string());
            let items = crate::content::dynamic_generator::generate_dynamic_husks(
                "slime_mite",
                2,
                start_index,
            );
            content.insert_dynamic_items(items);
            let husk1_id = format!("slime_mite_husk_{}", start_index + 1);
            let husk2_id = format!("slime_mite_husk_{}", start_index + 2);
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
            let key = "dynamic_husk_count:slime_stalker";
            let start_index: usize = state
                .story_vars
                .get(key)
                .and_then(|v| v.parse().ok())
                .unwrap_or(0);
            state
                .story_vars
                .set_unchecked(key, &(start_index + 1).to_string());
            let items = crate::content::dynamic_generator::generate_dynamic_husks(
                "slime_stalker",
                1,
                start_index,
            );
            content.insert_dynamic_items(items);
            let husk_id = format!("slime_stalker_husk_{}", start_index + 1);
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
                    stance: None,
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
                    let sched_husk_key = format!("sched_husk_dispatched:{}", active_sched.id);
                    let idx: usize = state
                        .story_vars
                        .get(&sched_husk_key)
                        .and_then(|v| v.parse().ok())
                        .unwrap_or(0);
                    state
                        .story_vars
                        .set_unchecked(&sched_husk_key, &(idx + 1).to_string());
                    let archetype = &active_sched.schedule.template_id;
                    let candidate_husk = format!("{archetype}_husk_{}", idx + 1);
                    if content.item(&candidate_husk).is_some() {
                        state.inventory.actor_inventories.insert(
                            info.instance_id.clone(),
                            std::collections::HashMap::from([(candidate_husk, 1)]),
                        );
                    }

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
