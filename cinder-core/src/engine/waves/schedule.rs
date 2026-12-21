use crate::content::types::{ContentPack, WaveControllerDefinition};
use crate::engine::narrative::NarrativeLines;
use crate::engine::state::{
    ActiveScheduleState, SpawnActorConfig, SpawnActorOutcome, WaveControllerState, WorldState,
};

pub(crate) fn dispatch_active_schedules(
    state: &mut WorldState,
    content: &ContentPack,
    lines: &mut NarrativeLines,
    controller_state: &mut WaveControllerState,
    controller_def: &WaveControllerDefinition,
) {
    let cycle_count = controller_state.cycle_count;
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
            handle_lane_stop(state, content, lines, active_sched);
            continue;
        }

        let interval = active_sched.schedule.interval_seconds.max(1);
        let elapsed = state
            .clock
            .current_time_seconds
            .saturating_sub(active_sched.started_at_seconds);
        let due_batches = (elapsed / interval) as usize + 1;
        let due_count = active_sched
            .schedule
            .total_count
            .min(active_sched.schedule.batch_size.saturating_mul(due_batches));

        if active_sched.dispatched_count >= due_count {
            continue;
        }

        spawn_scheduled_batch(
            state,
            content,
            active_sched,
            cycle_count,
            controller_def,
            due_count,
        );
    }
}

fn handle_lane_stop(
    state: &mut WorldState,
    content: &ContentPack,
    lines: &mut NarrativeLines,
    active_sched: &mut ActiveScheduleState,
) {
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
}

fn spawn_scheduled_batch(
    state: &mut WorldState,
    content: &ContentPack,
    active_sched: &mut ActiveScheduleState,
    cycle_count: u32,
    controller_def: &WaveControllerDefinition,
    due_count: usize,
) {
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

                // Assign unique dynamic drop to this spawned instance if pack declares a template
                let archetype = &active_sched.schedule.template_id;
                let dynamic_drop = content.prefetch.pop_buffered_item(archetype).or_else(|| {
                    if content.dynamic_drops.template_for(archetype).is_some() {
                        content.prefetch.prefetch_items(archetype, 3);
                        content
                            .dynamic_drops
                            .generate_single(archetype, active_sched.dispatched_count)
                    } else {
                        None
                    }
                });
                if let Some(drop_item) = dynamic_drop {
                    let drop_id = drop_item.id.clone();
                    let _ = content.dynamic_store.save_item("default", &drop_item);
                    state
                        .dynamic_items
                        .insert(drop_id.clone(), drop_item.clone());
                    content.insert_dynamic_item(drop_item);
                    state.inventory.actor_inventories.insert(
                        info.instance_id.clone(),
                        std::collections::HashMap::from([(drop_id, 1)]),
                    );
                }

                // If controller has repeating cycle stat scaling
                if let Some(scale) = controller_def.cycle_scale
                    && cycle_count > 0
                    && let Some(template) = content.actor(&active_sched.schedule.template_id)
                {
                    let multiplier = 1.0 + scale * (cycle_count as f32);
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
            SpawnActorOutcome::CapacityExceeded { .. } | SpawnActorOutcome::TemplateNotFound => {
                break;
            }
        }
    }
}
