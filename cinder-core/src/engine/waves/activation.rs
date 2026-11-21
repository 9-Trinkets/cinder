use crate::content::dynamic_generator;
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
        let norm = dynamic_generator::normalize_archetype(raw).to_string();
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
        seed_initial_enemy_husks(state, content);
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

pub(crate) fn seed_initial_enemy_husks(state: &mut WorldState, content: &ContentPack) {
    if state.story_vars.get("initial_mites_husks_seeded").is_none() {
        let mut mite_ids: Vec<String> = state
            .onstage_actors(content)
            .filter(|a| {
                a.tags
                    .iter()
                    .any(|t| t == "slime_mite" || t == "template:slime_mite")
                    || a.id.contains("mite")
            })
            .map(|a| a.id.clone())
            .collect();
        mite_ids.sort();
        if !mite_ids.is_empty() {
            state
                .story_vars
                .set_unchecked("initial_mites_husks_seeded", "true");
            for (idx, mite_id) in mite_ids.into_iter().enumerate() {
                let husk = dynamic_generator::generate_single_husk("slime_mite", idx + 1);
                let husk_id = husk.id.clone();
                let _ = content.dynamic_store.save_item("default", &husk);
                state.dynamic_items.insert(husk_id.clone(), husk.clone());
                content.insert_dynamic_item(husk);
                state
                    .inventory
                    .actor_inventories
                    .insert(mite_id, std::collections::HashMap::from([(husk_id, 1)]));
            }
        }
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
        let husk = dynamic_generator::generate_single_husk("slime_stalker", 1);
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
