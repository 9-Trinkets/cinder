use std::collections::BTreeSet;

use crate::content::types::ContentPack;
use crate::engine::narrative::NarrativeLines;
use crate::engine::state::{ActorStance, GamePhase, WorldState};

/// Evaluates Clue 2: when Bumble is damaged (< 50% HP) and combat is over in the room,
/// Pip comforts Bumble and Soma overhears real human voices (Pyotr and Arthur) through the sackcloth hoods.
pub fn evaluate_bot_comfort_scene(
    state: &mut WorldState,
    content: &ContentPack,
    lines: &mut NarrativeLines,
) {
    if state.phase != GamePhase::Active {
        return;
    }
    if state.story_vars.get("clue_bot_found").is_some() {
        return;
    }
    if content.actor("bot_pip").is_none() || content.actor("bot_bumble").is_none() {
        return;
    }

    let health_stat = &content.settings.combat.health_stat_id;
    let bumble_hp = state.actor_stat("bot_bumble", health_stat);
    let bumble_max_hp = content
        .actor("bot_bumble")
        .and_then(|a| a.initial_stats.get(health_stat).copied())
        .unwrap_or(25);

    // Bumble must be alive and below 50% health
    if bumble_hp <= 0 || bumble_hp > bumble_max_hp / 2 {
        return;
    }

    // Pip must be alive to comfort Bumble
    if state.actor_stat("bot_pip", health_stat) <= 0 {
        return;
    }

    // Player, Pip, and Bumble must be in the same room
    let player_room = state.current_room_id.clone();
    let pip_room = state.actor_current_room_id(content, "bot_pip");
    let bumble_room = state.actor_current_room_id(content, "bot_bumble");
    if player_room != pip_room || player_room != bumble_room {
        return;
    }

    // Combat must be over in this room (no living hostiles present)
    let hostiles_in_room = content
        .actors
        .iter()
        .chain(state.actors.spawned_actors.values())
        .map(|a| a.id.clone())
        .collect::<BTreeSet<_>>()
        .into_iter()
        .any(|id| {
            state.stance(&id) == ActorStance::Hostile
                && state.actor_stat(&id, health_stat) > 0
                && !state.actor_is_offstage(content, &id)
                && state.actor_current_room_id(content, &id) == player_room
        });

    if hostiles_in_room {
        return;
    }

    // Trigger the scene and mark Clue 2 as discovered
    state.story_vars.set_unchecked("clue_bot_found", "true");
    lines.extend_lines(
        crate::engine::reducer::beat_advance::advance_objective_for_signal(
            state,
            content,
            "clue_bot_found",
        ),
    );

    if content.message("soma.clue_bot_intro").is_some() {
        if let Some(intro) = content.render_message("soma.clue_bot_intro", &[]) {
            lines.narration(intro);
        }
        crate::engine::reducer::handlers::push_message(
            lines,
            content,
            "soma.clue_bot_pip_speech",
            &[],
        );
        if let Some(bumble_intro) = content.render_message("soma.clue_bot_bumble_intro", &[]) {
            lines.narration(bumble_intro);
        }
        crate::engine::reducer::handlers::push_message(
            lines,
            content,
            "soma.clue_bot_bumble_speech",
            &[],
        );
    } else if let Some(scene) = content.render_message("soma.clue_bot_scene", &[]) {
        lines.narration(scene);
    }
    if let Some(reaction) = content.render_message("soma.clue_bot_soma_reaction", &[]) {
        lines.narration(reaction);
    }
}
