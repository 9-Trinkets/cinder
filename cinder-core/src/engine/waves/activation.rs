use crate::content::types::{ContentPack, WaveControllerDefinition, WaveDefinition};
use crate::engine::narrative::NarrativeLines;
use crate::engine::state::{ActiveScheduleState, WaveControllerState, WorldState};

pub(crate) fn activate_wave(
    state: &mut WorldState,
    content: &ContentPack,
    lines: &mut NarrativeLines,
    controller_state: &mut WaveControllerState,
    controller_def: &WaveControllerDefinition,
    wave_idx: usize,
) {
    let Some(wave) = controller_def.waves.get(wave_idx).cloned() else {
        return;
    };

    // Record stage started minutes for compatibility with clock queries without
    // clobbering an existing stage start timestamp.
    state
        .stage_started_minutes
        .entry(wave.id.clone())
        .or_insert(state.clock.current_time_minutes);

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

    register_wave_spawns(state, controller_state, &wave);
}

fn register_wave_spawns(
    state: &mut WorldState,
    controller_state: &mut WaveControllerState,
    wave: &WaveDefinition,
) {
    let started_at = controller_state.current_wave_started_at;
    for spawn_def in &wave.spawns {
        let schedule_id = spawn_def
            .id
            .clone()
            .unwrap_or_else(|| spawn_def.template_id.clone());
        state
            .stage_started_minutes
            .entry(schedule_id.clone())
            .or_insert(state.clock.current_time_minutes);
        controller_state.active_schedules.push(ActiveScheduleState {
            id: schedule_id,
            schedule: spawn_def.clone(),
            started_at_seconds: started_at,
            dispatched_count: 0,
            stopped: false,
        });
    }
}
