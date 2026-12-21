use crate::content::generator::WaveGenerationContext;
use crate::content::types::{
    ActorDefinition, ContentPack, WaveControllerDefinition, WaveDefinition,
};
use crate::engine::narrative::NarrativeLines;
use crate::engine::state::{ActiveScheduleState, WaveControllerState, WorldState};

pub(crate) fn hostile_archetypes(content: &ContentPack) -> Vec<String> {
    let mut archetypes = Vec::new();
    for actor in content
        .actors
        .iter()
        .filter(|a| a.initial_hostile || a.tags.iter().any(|t| t == "hostile" || t == "enemy"))
    {
        let raw = actor
            .tags
            .iter()
            .find_map(|t| t.strip_prefix("template:"))
            .or_else(|| {
                actor
                    .tags
                    .iter()
                    .find(|t| content.actor(t).is_some_and(|a| a.room_id.is_empty()))
                    .map(|s| s.as_str())
            })
            .unwrap_or(&actor.id);
        let norm = content.dynamic_drops.normalize_archetype(raw).to_string();
        if !archetypes.contains(&norm) && content.actor(&norm).is_some() {
            archetypes.push(norm);
        }
    }
    archetypes
}

pub(crate) fn activate_wave(
    state: &mut WorldState,
    content: &ContentPack,
    lines: &mut NarrativeLines,
    controller_state: &mut WaveControllerState,
    controller_def: &WaveControllerDefinition,
    wave_idx: usize,
) {
    let fallback_room = content
        .rooms
        .first()
        .map(|r| r.id.as_str())
        .unwrap_or(&state.current_room_id);
    let default_room = controller_def
        .waves
        .last()
        .and_then(|w| w.spawns.first())
        .map(|s| s.room_id.clone())
        .unwrap_or_else(|| fallback_room.to_string());
    let target_room = controller_def
        .waves
        .last()
        .and_then(|w| w.spawns.first())
        .and_then(|s| s.party_order.as_ref())
        .and_then(|order| order.strip_prefix("deploy "))
        .unwrap_or(fallback_room)
        .to_string();

    let wave = resolve_or_generate_wave(
        state,
        content,
        controller_state,
        controller_def,
        wave_idx,
        &default_room,
        &target_room,
    );

    for actor in &wave.actors {
        let _ = content.dynamic_store.save_actor("default", actor);
        content.insert_dynamic_actor(actor.clone());
        state.dynamic_actors.insert(actor.id.clone(), actor.clone());
    }

    let player_level = state.actor_level("player");

    prefetch_next_wave(
        content,
        controller_state,
        controller_def,
        wave_idx,
        default_room,
        target_room,
        player_level,
    );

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

    register_wave_spawns(state, content, controller_state, &wave);

    if wave_idx == 0 {
        seed_initial_dynamic_drops(state, content);
    }
}

fn resolve_or_generate_wave(
    state: &mut WorldState,
    content: &ContentPack,
    controller_state: &WaveControllerState,
    controller_def: &WaveControllerDefinition,
    wave_idx: usize,
    default_room: &str,
    target_room: &str,
) -> WaveDefinition {
    let wave_key = format!("{}_dynamic_{}", controller_def.id, wave_idx);
    if let Some(authored) = controller_def.waves.get(wave_idx) {
        return authored.clone();
    }
    if let Some(existing) = content.wave(&wave_key) {
        return existing.clone();
    }
    if let Some(mut popped) = content.prefetch.pop_wave() {
        popped.id = wave_key.clone();
        content.insert_dynamic_wave(popped.clone());
        state.dynamic_waves.insert(wave_key, popped.clone());
        return popped;
    }

    let duration_seconds = match wave_idx + 1 {
        2 | 4 | 5 | 7 | 8 => 90,
        3 | 6 | 9 => 240,
        _ => 120,
    };

    let ctx = WaveGenerationContext {
        wave_number: wave_idx + 1,
        category_index: controller_state.cycle_count as usize,
        player_level: state.actor_level("player"),
        difficulty_scale: 1.0
            + controller_def.cycle_scale.unwrap_or(0.25) * (controller_state.cycle_count as f32),
        duration_seconds,
        approach_rooms: vec![default_room.to_string()],
        target_room: target_room.to_string(),
        world_title: content.settings.title.clone(),
        world_description: content.settings.description.clone(),
        world_tags: content.settings.tags.clone(),
        known_hostile_archetypes: hostile_archetypes(content),
        alert_style: None,
        metadata: std::collections::HashMap::new(),
    };
    let mut generated = content.generator.generate_wave(&ctx).unwrap_or_else(|err| {
        eprintln!("Wave generation error: {err}");
        WaveDefinition {
            id: wave_key.clone(),
            duration_seconds,
            cooldown_seconds: None,
            on_start_effects: vec![],
            narrative_lines: vec![],
            start_message: Some(format!(
                "{}.wave_{}_alert",
                content.settings.title.to_lowercase(),
                wave_idx + 1
            )),
            spawns: vec![],
            actors: vec![],
        }
    });
    generated.id = wave_key.clone();
    content.insert_dynamic_wave(generated.clone());
    state.dynamic_waves.insert(wave_key, generated.clone());
    generated
}

fn prefetch_next_wave(
    content: &ContentPack,
    controller_state: &WaveControllerState,
    controller_def: &WaveControllerDefinition,
    wave_idx: usize,
    default_room: String,
    target_room: String,
    player_level: u32,
) {
    let next_wave_num = wave_idx + 2;
    let next_duration_seconds = match next_wave_num {
        3 | 6 | 9 => 240,
        _ => 90,
    };
    let next_ctx = WaveGenerationContext {
        wave_number: next_wave_num,
        category_index: controller_state.cycle_count as usize,
        player_level,
        difficulty_scale: 1.0
            + controller_def.cycle_scale.unwrap_or(0.25) * (controller_state.cycle_count as f32),
        duration_seconds: next_duration_seconds,
        approach_rooms: vec![default_room],
        target_room,
        world_title: content.settings.title.clone(),
        world_description: content.settings.description.clone(),
        world_tags: content.settings.tags.clone(),
        known_hostile_archetypes: hostile_archetypes(content),
        alert_style: None,
        metadata: std::collections::HashMap::new(),
    };
    content.prefetch.prefetch_wave(&next_ctx);
}

fn register_wave_spawns(
    state: &mut WorldState,
    content: &ContentPack,
    controller_state: &mut WaveControllerState,
    wave: &WaveDefinition,
) {
    for spawn_def in &wave.spawns {
        if content.actor(&spawn_def.template_id).is_none() {
            let synthesized = ActorDefinition {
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
                let _ = content.dynamic_store.save_item("default", &drop_item);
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
