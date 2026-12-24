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

    register_wave_spawns(state, controller_state, &wave);

    if wave_idx == 0 {
        seed_initial_dynamic_drops(state, content);
    }
}

fn register_wave_spawns(
    state: &mut WorldState,
    controller_state: &mut WaveControllerState,
    wave: &WaveDefinition,
) {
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
            started_at_seconds: state.clock.current_time_seconds,
            dispatched_count: 0,
            stopped: false,
        });
    }
}

pub(crate) fn seed_initial_dynamic_drops(state: &mut WorldState, content: &ContentPack) {
    for template in &content.dynamic_drops.templates {
        if template.seed_actor_tags.is_empty() && template.seed_actor_ids.is_empty() {
            continue;
        }
        let seeded_key = format!("initial_dynamic_drops_seeded:{}", template.archetype);
        if state.story_vars.get(&seeded_key).is_some() {
            continue;
        }

        let mut actor_ids: Vec<String> = state
            .onstage_actors(content)
            .filter(|actor| {
                template.seed_actor_ids.iter().any(|id| id == &actor.id)
                    || actor
                        .tags
                        .iter()
                        .any(|tag| template.seed_actor_tags.iter().any(|wanted| wanted == tag))
            })
            .map(|actor| actor.id.clone())
            .collect();
        actor_ids.sort();
        if actor_ids.is_empty() {
            continue;
        }

        state.story_vars.set_unchecked(&seeded_key, "true");
        for (idx, actor_id) in actor_ids.into_iter().enumerate() {
            if let Some(drop_item) = content
                .dynamic_drops
                .generate_single(&template.archetype, idx + 1)
            {
                let drop_id = drop_item.id.clone();
                state
                    .dynamic_items
                    .insert(drop_id.clone(), drop_item.clone());
                content.insert_dynamic_item(drop_item);
                state
                    .inventory
                    .actor_inventories
                    .insert(actor_id, std::collections::HashMap::from([(drop_id, 1)]));
            }
        }
    }
}
