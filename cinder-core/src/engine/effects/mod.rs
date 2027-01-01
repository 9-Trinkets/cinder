mod actors;
mod movement;
mod narrative;
mod world;

#[cfg(test)]
mod effects_tests;

use crate::content::types::{ContentPack, WorldEffect};
use crate::engine::narrative::{NarrativeLine, NarrativeLines};
use crate::engine::state::WorldState;
use serde_json::Value;

/// Execution context distinguishing hook-driven effects from stage/beat/interaction effects.
#[derive(Debug, Clone, Copy, Default)]
pub(crate) struct EffectContext<'a> {
    /// Hook input payload, used when effects like `NarrateMessage` inspect context fields.
    pub(crate) input: Option<&'a Value>,
    /// Whether `SetStoryVar` should immediately dispatch `advance_objective_for_signal(key)`.
    /// True for hooks; false inside `beat_advance` (where `advance_story_var_objectives` runs
    /// once the batch settles so stage transitions aren't overwritten).
    pub(crate) dispatch_story_var_signals: bool,
}

impl<'a> EffectContext<'a> {
    pub(crate) const fn stage() -> Self {
        Self {
            input: None,
            dispatch_story_var_signals: false,
        }
    }

    pub(crate) const fn hook(input: &'a Value) -> Self {
        Self {
            input: Some(input),
            dispatch_story_var_signals: true,
        }
    }
}

/// Applies a batch of effects in stage/interaction context, logging any individual error.
pub(crate) fn apply_stage_effects(
    state: &mut WorldState,
    content: &ContentPack,
    effects: &[WorldEffect],
    lines: &mut NarrativeLines,
) {
    apply_world_effects(state, content, effects, EffectContext::stage(), Some(lines));
}

/// Applies a batch of effects in stage context into a raw `Vec<NarrativeLine>`.
pub(crate) fn apply_stage_effects_into(
    state: &mut WorldState,
    content: &ContentPack,
    effects: &[WorldEffect],
    messages: &mut Vec<NarrativeLine>,
) {
    let mut lines = NarrativeLines(std::mem::take(messages));
    apply_stage_effects(state, content, effects, &mut lines);
    *messages = lines.0;
}

/// Applies a batch of effects, logging errors without aborting the remaining effects.
pub(crate) fn apply_world_effects(
    state: &mut WorldState,
    content: &ContentPack,
    effects: &[WorldEffect],
    ctx: EffectContext<'_>,
    mut lines: Option<&mut NarrativeLines>,
) {
    for effect in effects {
        if let Err(error) = apply_world_effect(state, content, effect, ctx, lines.as_deref_mut()) {
            eprintln!("[cinder] effect error: {error}");
        }
    }
}

/// Applies a batch of effects, propagating the first error to the caller.
pub(crate) fn apply_world_effects_strict(
    state: &mut WorldState,
    content: &ContentPack,
    effects: &[WorldEffect],
    ctx: EffectContext<'_>,
    mut lines: Option<&mut NarrativeLines>,
) -> Result<(), String> {
    for effect in effects {
        apply_world_effect(state, content, effect, ctx, lines.as_deref_mut())?;
    }
    Ok(())
}

/// Applies a single [`WorldEffect`] against live engine state.
pub(crate) fn apply_world_effect(
    state: &mut WorldState,
    content: &ContentPack,
    effect: &WorldEffect,
    ctx: EffectContext<'_>,
    mut lines: Option<&mut NarrativeLines>,
) -> Result<(), String> {
    if actors::try_apply_actor_effect(state, content, effect, ctx, lines.as_deref_mut())? {
        return Ok(());
    }
    if world::try_apply_world_effect(state, content, effect, ctx, lines.as_deref_mut())? {
        return Ok(());
    }
    match effect {
        WorldEffect::MoveActors {
            actor_id,
            tag,
            stance,
            following_player,
            room_id,
        } => {
            movement::apply_move_actors(
                state,
                content,
                actor_id.as_deref(),
                tag.as_deref(),
                *stance,
                *following_player,
                room_id,
                lines,
            );
        }
        WorldEffect::NarrateMessage {
            key,
            vars,
            generate_commentary,
        } => {
            narrative::apply_narrate_message(
                content,
                ctx.input,
                key,
                vars,
                *generate_commentary,
                lines,
            );
        }
        WorldEffect::ActorSpeech(speech) => {
            narrative::apply_actor_speech(state, content, speech, lines);
        }
        WorldEffect::RestorePlayerPartyResources {
            fee,
            restored_message,
            already_full_message,
            insufficient_funds_message,
        } => {
            let message = if *fee == 0 {
                state.restore_player_party_resources(content);
                restored_message
            } else if !state.player_party_needs_restoration(content) {
                already_full_message
            } else if try_charge_party_restoration(state, content, *fee)? {
                state.restore_player_party_resources(content);
                restored_message
            } else {
                insufficient_funds_message
            };
            narrative::push_effect_message(content, message, lines);
        }
        _ => {}
    }
    Ok(())
}

fn try_charge_party_restoration(
    state: &mut WorldState,
    content: &ContentPack,
    fee: u32,
) -> Result<bool, String> {
    let currency = crate::engine::shop::currency_settings(content)
        .ok_or("paid party restoration requires a configured currency")?;
    let stat = &currency.stat_id;
    let minimum = content
        .stats
        .actor
        .get(stat)
        .and_then(|def| def.min)
        .unwrap_or(0)
        .max(0);
    let player = state.player_actor_id.clone();
    let fee = i32::try_from(fee).map_err(|_| "party restoration fee is too large")?;
    if !state
        .actor_stat(&player, stat)
        .checked_sub(fee)
        .is_some_and(|balance| balance >= minimum)
    {
        return Ok(false);
    }
    state.adjust_actor_stat(content, &player, stat, -fee)?;
    Ok(true)
}
