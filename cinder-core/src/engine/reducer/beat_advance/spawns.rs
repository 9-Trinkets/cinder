use crate::content::types::{BeatDefinition, ContentPack};
use crate::engine::narrative::NarrativeLine;
use crate::engine::reducer::handlers::rendered_message_line;
use crate::engine::state::{SpawnActorConfig, SpawnActorOutcome, WorldState};

pub(crate) fn dispatch_due_actor_spawns(state: &mut WorldState, content: &ContentPack) {
    for stage_id in state.active_objective_stage_ids.clone() {
        let Some(stage) = content
            .beats
            .stages
            .iter()
            .find(|stage| stage.id == stage_id)
        else {
            continue;
        };
        let started_at = state
            .stage_started_minutes
            .get(&stage_id)
            .copied()
            .unwrap_or(state.clock.current_time_minutes);
        let elapsed_minutes = state.clock.current_time_minutes.saturating_sub(started_at);
        dispatch_actor_spawns_for_stage(state, content, stage, elapsed_minutes);
    }
}

pub(crate) fn dispatch_actor_spawns_for_stage(
    state: &mut WorldState,
    content: &ContentPack,
    stage: &BeatDefinition,
    elapsed_minutes: u32,
) {
    let Some(schedule) = stage.actor_spawn_schedule.as_ref() else {
        return;
    };
    if !schedule.stop_story_var.is_empty()
        && crate::engine::turn_policies::story_var_is_truthy(state, &schedule.stop_story_var)
    {
        return;
    }
    let interval = schedule.interval_seconds.max(1);
    let due_batches = elapsed_minutes / interval + 1;
    let due_count = schedule
        .total_count
        .min(schedule.batch_size.saturating_mul(due_batches as usize));
    let instance_prefix = format!("{}-", schedule.template_id);
    let template_tag = format!("template:{}", schedule.template_id);
    let dispatched_count = state
        .actors
        .spawned_actors
        .iter()
        .filter(|(actor_id, actor)| {
            actor_id.starts_with(&instance_prefix)
                || actor
                    .tags
                    .iter()
                    .any(|t| t == &schedule.template_id || t == &template_tag)
        })
        .count();

    let mut current_batch_leader: Option<String> = None;
    for i in dispatched_count..due_count {
        match state.spawn_actor(
            content,
            SpawnActorConfig {
                template_id: &schedule.template_id,
                room_id: Some(&schedule.room_id),
                stance: None,
                follows_player: false,
                scale_with_actor_id: None,
                scale_stat: None,
                max_active_instances: None,
            },
        ) {
            SpawnActorOutcome::Success(info) => {
                if let Some(party_order) = &schedule.party_order {
                    let batch_size = schedule.batch_size.max(1);
                    if i % batch_size == 0 {
                        current_batch_leader = Some(info.instance_id.clone());
                        state
                            .relations
                            .party_orders
                            .insert(info.instance_id, party_order.clone());
                    } else {
                        let leader_id = current_batch_leader.clone().or_else(|| {
                            let batch_start = (i / batch_size) * batch_size + 1;
                            let candidate = format!("{}-{batch_start}", schedule.template_id);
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

pub(crate) fn route_stopped_spawn_schedules(
    state: &mut WorldState,
    content: &ContentPack,
) -> Vec<NarrativeLine> {
    let mut messages = Vec::new();
    for stage in &content.beats.stages {
        let Some(schedule) = stage.actor_spawn_schedule.as_ref() else {
            continue;
        };
        let schedule_started = state
            .active_objective_stage_ids
            .iter()
            .any(|stage_id| stage_id == &stage.id)
            || state.completed_stage_ids.contains(&stage.id);
        if !schedule_started
            || !schedule.rout_on_stop
            || schedule.stop_story_var.is_empty()
            || !crate::engine::turn_policies::story_var_is_truthy(state, &schedule.stop_story_var)
        {
            continue;
        }
        let routed_key = format!("spawn_schedule_routed:{}", stage.id);
        if crate::engine::turn_policies::story_var_is_truthy(state, &routed_key) {
            continue;
        }
        let count = state.despawn_template_instances(&schedule.template_id);
        state.story_vars.set_unchecked(&routed_key, "true");
        if count > 0
            && !schedule.rout_message.is_empty()
            && let Some(line) = rendered_message_line(
                content,
                &schedule.rout_message,
                &[("count", count.to_string().as_str())],
            )
        {
            messages.push(line);
        }
    }
    messages
}
