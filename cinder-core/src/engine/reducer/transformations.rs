use crate::content::types::{ActorTransformation, ContentPack, TransformationTrigger};
use crate::engine::narrative::NarrativeLines;
use crate::engine::reducer::beat_advance::advance_objective_for_signal;
use crate::engine::state::{ActorStance, GamePhase, WorldState};

/// Standard wake/evolution narration keys. The engine only *requests* these;
/// the pack owns their text. A transformation may override them with
/// `narration_keys`.
const WAKE_NARRATION_KEYS: [&str; 3] = [
    "transformation.wake.intro",
    "transformation.wake.fragment",
    "transformation.wake.reveal",
];

/// Applies the actor's content-declared transformation stages whose trigger
/// is met (job change, evolution, awakening, promotion, ...). Stage
/// application is recorded in state and its effects — rename, stance,
/// narration, and beat signals — are driven entirely by pack content.
pub fn maybe_apply_transformations(
    state: &mut WorldState,
    content: &ContentPack,
    actor_id: &str,
    lines: &mut NarrativeLines,
) -> bool {
    if content.is_player_actor(actor_id) {
        return false;
    }
    let Some(actor) = content.actor(actor_id) else {
        return false;
    };
    let mut applied = false;
    for transformation in &actor.transformations {
        if state.is_actor_transformed(actor_id, &transformation.id) {
            continue;
        }
        if !trigger_met(state, content, actor_id, transformation) {
            continue;
        }
        apply_transformation(state, content, actor_id, transformation, lines);
        applied = true;
    }
    applied
}

/// Applies pending transformation stages for every onstage actor.
///
/// Individual actors are otherwise only transformed when they join the party or
/// auto-equip an item, which leaves a stage triggered by a story variable or a
/// stat threshold unreached until the actor happens to equip something. The
/// engine runs this sweep at the end of every reducer event batch so those
/// triggers fire as soon as their condition becomes true. Applied stages are
/// recorded in state, so the sweep is idempotent and costs one pass over the
/// actors the pack keeps on the map.
///
/// Gated on an active game: act transitions reseed the cast, and narrating a
/// transformation into an act-boundary beat would be wrong.
pub fn apply_pending_transformations(
    state: &mut WorldState,
    content: &ContentPack,
    lines: &mut NarrativeLines,
) -> bool {
    if state.phase != GamePhase::Active {
        return false;
    }
    let actor_ids: Vec<String> = state
        .onstage_actors(content)
        .map(|actor| actor.id.clone())
        .collect();
    let mut applied = false;
    for actor_id in &actor_ids {
        applied |= maybe_apply_transformations(state, content, actor_id, lines);
    }
    applied
}

fn trigger_met(
    state: &WorldState,
    content: &ContentPack,
    actor_id: &str,
    transformation: &ActorTransformation,
) -> bool {
    match &transformation.trigger {
        TransformationTrigger::Always => true,
        TransformationTrigger::Stat { stat, gte } => {
            state.effective_actor_stat(content, actor_id, stat) >= *gte
        }
        TransformationTrigger::HealthBelowPercent { percent } => {
            let health_stat = &content.settings.combat.health_stat_id;
            let hp = state.actor_stat(actor_id, health_stat);
            let max_hp = state
                .effective_actor_stat_maximum(content, actor_id, health_stat)
                .max(1);
            hp > 0 && i64::from(hp) * 100 <= i64::from(max_hp) * i64::from(*percent)
        }
        TransformationTrigger::StoryVar { key, value } => state.story_vars.get(key) == Some(value),
    }
}

fn apply_transformation(
    state: &mut WorldState,
    content: &ContentPack,
    actor_id: &str,
    transformation: &ActorTransformation,
    lines: &mut NarrativeLines,
) {
    let original_name = content
        .actor(actor_id)
        .map(|actor| actor.name.clone())
        .unwrap_or_default();
    let fragment = transformation
        .rename
        .as_ref()
        .map(|rename| rename.fragment.clone())
        .unwrap_or_default();
    let woken_name = transformation
        .rename
        .as_ref()
        .map(|rename| rename.name.clone())
        .filter(|name| !name.is_empty())
        .unwrap_or_else(|| original_name.clone());

    state.set_transformation_applied(actor_id, &transformation.id);
    grant_awakening_skills(state, content, actor_id);

    if let Some(rename) = &transformation.rename
        && !rename.name.is_empty()
    {
        state
            .actors
            .actor_name_overrides
            .insert(actor_id.to_string(), rename.name.clone());
    }

    if let Some(stance_text) = &transformation.stance {
        let stance =
            serde_json::from_value::<ActorStance>(serde_json::Value::String(stance_text.clone()))
                .unwrap_or(ActorStance::Allied);
        state.set_actor_stance(content, actor_id, stance, transformation.follows_player);
    }

    apply_transformation_combat_shifts(state, content, actor_id, transformation);
    if !transformation.silent {
        narrate_transformation(
            content,
            transformation,
            &original_name,
            &woken_name,
            &fragment,
            lines,
        );
    }

    for signal in &transformation.signals {
        lines.extend_lines(advance_objective_for_signal(state, content, signal));
    }

    for (key, value) in &transformation.story_vars {
        let _ = state.story_vars.set(key, value);
    }
}

fn apply_transformation_combat_shifts(
    state: &mut WorldState,
    content: &ContentPack,
    actor_id: &str,
    transformation: &ActorTransformation,
) {
    for (stat, delta) in &transformation.stat_deltas {
        let _ = state.adjust_actor_stat(content, actor_id, stat, *delta);
    }
    if !transformation.resistance_overrides.is_empty() {
        state.combat.actor_resistance_overrides.insert(
            actor_id.to_string(),
            transformation.resistance_overrides.clone(),
        );
    }
    if let Some(kind) = transformation
        .attack_kind
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        state
            .combat
            .actor_attack_kind_overrides
            .insert(actor_id.to_string(), kind.to_string());
    }
}

fn narrate_transformation(
    content: &ContentPack,
    transformation: &ActorTransformation,
    original_name: &str,
    woken_name: &str,
    fragment: &str,
    lines: &mut NarrativeLines,
) {
    if let Some(inline) = transformation
        .inline_narration
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        let rendered = inline
            .replace("{actor_name}", original_name)
            .replace("{woken_name}", woken_name);
        lines.narration(rendered);
        return;
    }
    let vars = [
        ("actor_name", original_name),
        ("woken_name", woken_name),
        ("fragment", fragment),
    ];
    let keys: Vec<&str> = if transformation.narration_keys.is_empty() {
        WAKE_NARRATION_KEYS.to_vec()
    } else {
        transformation
            .narration_keys
            .iter()
            .map(String::as_str)
            .collect()
    };
    for key in keys {
        if key == "transformation.wake.fragment" && fragment.trim().is_empty() {
            continue;
        }
        if let Some(line) = content.render_message(key, &vars) {
            let trimmed = line.trim();
            if !trimmed.is_empty() && trimmed != "\"\"" {
                lines.narration(line);
            }
        }
    }
}

fn grant_awakening_skills(state: &mut WorldState, content: &ContentPack, actor_id: &str) {
    for skill in &content.skills.skills {
        if skill.granted_on_awakening {
            state.grant_actor_skill(actor_id, &skill.id);
        }
    }
}
