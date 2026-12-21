use crate::content::types::{Condition, ContentPack, WaveControllerDefinition};
use crate::engine::conditions::{ConditionContext, all_hold};
use crate::engine::narrative::{NarrativeLine, NarrativeLines};
use crate::engine::state::{ActorStance, WaveControllerState, WaveControllerStatus, WorldState};
use crate::engine::turn_policies::story_var_is_truthy;
use crate::engine::waves::activation::activate_wave;
use crate::engine::waves::schedule::dispatch_active_schedules;

fn conditions_hold(state: &WorldState, content: &ContentPack, conditions: &[Condition]) -> bool {
    all_hold(
        conditions,
        &ConditionContext::new(content, state, &state.current_room_id),
    )
}

/// Advances all active wave controllers and activates any pending controllers
/// whose start conditions are met. Returns narrative lines emitted by wave transitions or routs.
pub fn step_wave_controllers(state: &mut WorldState, content: &ContentPack) -> Vec<NarrativeLine> {
    let mut lines = NarrativeLines::default();

    start_pending_controllers(state, content, &mut lines);
    step_active_controllers(state, content, &mut lines);

    lines.0
}

fn start_pending_controllers(
    state: &mut WorldState,
    content: &ContentPack,
    lines: &mut NarrativeLines,
) {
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

        if !start_conditions_met {
            continue;
        }

        let now = state.clock.current_time_seconds;
        let is_delayed = controller_def.initial_delay_seconds > 0;
        let status = if is_delayed {
            WaveControllerStatus::Delayed
        } else {
            WaveControllerStatus::Active
        };

        let mut controller_state = WaveControllerState {
            id: controller_def.id.clone(),
            status,
            started_at_seconds: now,
            current_wave_index: 0,
            current_wave_started_at: now,
            cycle_count: 0,
            active_schedules: Vec::new(),
        };

        if !is_delayed {
            activate_wave(
                state,
                content,
                lines,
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

fn step_active_controllers(
    state: &mut WorldState,
    content: &ContentPack,
    lines: &mut NarrativeLines,
) {
    let controller_ids: Vec<String> = state.wave_controllers.keys().cloned().collect();
    for controller_id in controller_ids {
        let Some(controller_def) = content.waves.controller(&controller_id).cloned() else {
            continue;
        };

        let mut controller_state = state.wave_controllers.get(&controller_id).cloned().unwrap();

        if controller_state.status == WaveControllerStatus::Completed {
            continue;
        }

        if check_and_apply_stop_conditions(
            state,
            content,
            lines,
            &controller_def,
            &mut controller_state,
        ) {
            state
                .wave_controllers
                .insert(controller_id, controller_state);
            continue;
        }

        advance_delayed_controller(
            state,
            content,
            lines,
            &controller_def,
            &mut controller_state,
        );
        advance_active_wave(
            state,
            content,
            lines,
            &controller_def,
            &mut controller_state,
        );
        advance_cooldown_controller(
            state,
            content,
            lines,
            &controller_def,
            &mut controller_state,
        );

        dispatch_active_schedules(
            state,
            content,
            lines,
            &mut controller_state,
            &controller_def,
        );

        state
            .wave_controllers
            .insert(controller_id, controller_state);
    }
}

fn check_and_apply_stop_conditions(
    state: &mut WorldState,
    content: &ContentPack,
    lines: &mut NarrativeLines,
    controller_def: &WaveControllerDefinition,
    controller_state: &mut WaveControllerState,
) -> bool {
    let stop_var_met = controller_def
        .stop_story_var
        .as_ref()
        .is_some_and(|var| story_var_is_truthy(state, var));
    let stop_conds_met = !controller_def.stop_conditions.is_empty()
        && conditions_hold(state, content, &controller_def.stop_conditions);

    if !stop_var_met && !stop_conds_met {
        return false;
    }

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
                rel.stance != ActorStance::Allied && !rel.follows_player
            })
            .cloned()
            .collect();
        for id in non_allied_spawned {
            state.dismiss_spawned_actor(&id);
        }
    }

    if let Some(rout_msg) = &controller_def.rout_message
        && let Some(rendered) = content.render_message(rout_msg, &[])
    {
        lines.narration(rendered);
    }

    true
}

fn advance_delayed_controller(
    state: &mut WorldState,
    content: &ContentPack,
    lines: &mut NarrativeLines,
    controller_def: &WaveControllerDefinition,
    controller_state: &mut WaveControllerState,
) {
    if controller_state.status != WaveControllerStatus::Delayed {
        return;
    }

    let delay_until = controller_state
        .started_at_seconds
        .saturating_add(controller_def.initial_delay_seconds);
    if state.clock.current_time_seconds >= delay_until {
        controller_state.status = WaveControllerStatus::Active;
        controller_state.current_wave_started_at = state.clock.current_time_seconds;
        activate_wave(state, content, lines, controller_state, controller_def, 0);
    }
}

fn wave_completed(
    state: &WorldState,
    content: &ContentPack,
    controller_state: &WaveControllerState,
    current_wave: &crate::content::types::WaveDefinition,
) -> bool {
    if current_wave.duration_seconds > 0 {
        let elapsed = state
            .clock
            .current_time_seconds
            .saturating_sub(controller_state.current_wave_started_at);
        return elapsed >= current_wave.duration_seconds;
    }

    if controller_state.active_schedules.is_empty() {
        return false;
    }

    if !controller_state
        .active_schedules
        .iter()
        .all(|sched| sched.dispatched_count >= sched.schedule.total_count)
    {
        return false;
    }

    let health_stat = &content.settings.combat.health_stat_id;
    let any_living_hostile = state.actors.spawned_actors.iter().any(|(actor_id, actor)| {
        let rel = state.relationship(actor_id);
        if rel.stance == ActorStance::Allied || rel.follows_player {
            return false;
        }
        if state.actor_is_defeated(actor_id, health_stat) {
            return false;
        }
        controller_state.active_schedules.iter().any(|sched| {
            let template_id = &sched.schedule.template_id;
            let prefix = format!("{template_id}-");
            let template_tag = format!("template:{template_id}");
            actor_id == template_id
                || actor_id.starts_with(&prefix)
                || actor
                    .tags
                    .iter()
                    .any(|t| t == template_id || t == &template_tag)
        })
    });

    !any_living_hostile
}

fn advance_active_wave(
    state: &mut WorldState,
    content: &ContentPack,
    lines: &mut NarrativeLines,
    controller_def: &WaveControllerDefinition,
    controller_state: &mut WaveControllerState,
) {
    if controller_state.status != WaveControllerStatus::Active {
        return;
    }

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

    let Some(current_wave) = current_wave_opt else {
        return;
    };

    if !wave_completed(state, content, controller_state, &current_wave) {
        return;
    }

    // Stop active schedules from the completed wave
    for sched in &mut controller_state.active_schedules {
        sched.stopped = true;
    }

    let wave_num = controller_state.current_wave_index + 1;
    let pack_prefix = content.settings.title.to_lowercase();
    state
        .story_vars
        .set_unchecked(&format!("{pack_prefix}_wave_{wave_num}_completed"), "true");
    state
        .story_vars
        .set_unchecked(&format!("wave_completed_{}", current_wave.id), "true");
    state.story_vars.set_unchecked(
        &format!("{pack_prefix}_wave_completed"),
        &wave_num.to_string(),
    );

    let cooldown = current_wave
        .cooldown_seconds
        .unwrap_or(controller_def.wave_cooldown_seconds);

    if cooldown > 0 {
        controller_state.status = WaveControllerStatus::Cooldown;
        controller_state.current_wave_started_at = state.clock.current_time_seconds;
        state
            .story_vars
            .set_unchecked(&format!("{pack_prefix}_wave_phase"), "cooldown");

        if let Some(ref cooldown_msg) = controller_def.cooldown_message {
            crate::engine::reducer::handlers::push_message(lines, content, cooldown_msg, &[]);
        }
        crate::engine::reducer::combat::check_and_dispatch_supply_drops(
            state,
            content,
            state.actor_level("player"),
            lines,
        );
        return;
    }

    advance_to_next_wave(state, content, lines, controller_def, controller_state);
}

fn advance_cooldown_controller(
    state: &mut WorldState,
    content: &ContentPack,
    lines: &mut NarrativeLines,
    controller_def: &WaveControllerDefinition,
    controller_state: &mut WaveControllerState,
) {
    if controller_state.status != WaveControllerStatus::Cooldown {
        return;
    }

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

    let cooldown = current_wave_opt
        .and_then(|w| w.cooldown_seconds)
        .unwrap_or(controller_def.wave_cooldown_seconds);

    let elapsed = state
        .clock
        .current_time_seconds
        .saturating_sub(controller_state.current_wave_started_at);

    if elapsed >= cooldown {
        advance_to_next_wave(state, content, lines, controller_def, controller_state);
    }
}

fn advance_to_next_wave(
    state: &mut WorldState,
    content: &ContentPack,
    lines: &mut NarrativeLines,
    controller_def: &WaveControllerDefinition,
    controller_state: &mut WaveControllerState,
) {
    let pack_prefix = content.settings.title.to_lowercase();
    state
        .story_vars
        .set_unchecked(&format!("{pack_prefix}_wave_phase"), "active");

    let next_idx = controller_state.current_wave_index + 1;
    if next_idx < controller_def.waves.len() {
        controller_state.status = WaveControllerStatus::Active;
        controller_state.current_wave_index = next_idx;
        controller_state.current_wave_started_at = state.clock.current_time_seconds;
        activate_wave(
            state,
            content,
            lines,
            controller_state,
            controller_def,
            next_idx,
        );
    } else if controller_def.dynamic_expansion {
        controller_state.status = WaveControllerStatus::Active;
        controller_state.cycle_count += 1;
        controller_state.current_wave_index = next_idx;
        controller_state.current_wave_started_at = state.clock.current_time_seconds;
        activate_wave(
            state,
            content,
            lines,
            controller_state,
            controller_def,
            next_idx,
        );
    } else if controller_def.repeating {
        controller_state.status = WaveControllerStatus::Active;
        controller_state.cycle_count += 1;
        controller_state.current_wave_index = 0;
        controller_state.current_wave_started_at = state.clock.current_time_seconds;
        activate_wave(state, content, lines, controller_state, controller_def, 0);
    } else {
        controller_state.status = WaveControllerStatus::Completed;
    }
}
