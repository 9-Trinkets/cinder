mod hazard_cues;
mod hazards;
pub(crate) use hazards::{deploy_hazard_item, handle_room_hazard_triggered, trigger_room_defenses};

use crate::content::types::ContentPack;
use crate::engine::events::ObservationMode;
use crate::engine::hook_ids;
use crate::engine::hooks::{apply_narrating_world_hook_effects, apply_world_hook_effects};
use crate::engine::narrative::NarrativeLines;
use crate::engine::state::WorldState;
use serde_json::json;

use super::beat_advance::advance_objective_for_signal;
use super::observation::render_room_observation;
use super::tick::{advance_house_progress_objectives, pending_reply_broken_by_move};

pub(super) struct ActorMoveTransitionContext<'a> {
    pub(super) actor_id: &'a str,
    pub(super) actor_name: Option<&'a str>,
    pub(super) from_room_id: &'a str,
    pub(super) to_room_id: &'a str,
    pub(super) command_text: Option<&'a str>,
}

pub(super) fn apply_actor_move_transition(
    state: &mut WorldState,
    content: &ContentPack,
    movement: ActorMoveTransitionContext<'_>,
    lines: &mut NarrativeLines,
) {
    clear_broken_pending_reply(state, content, movement.actor_id, movement.from_room_id);
    let is_followed_actor = state.relations.followed_actor_id.as_deref() == Some(movement.actor_id);
    let is_player = movement.actor_id == content.settings.combat.player_actor_id;
    let actor_name = resolve_moving_actor_name(state, content, &movement);
    narrate_actor_move_transition(
        state,
        content,
        &movement,
        actor_name,
        is_followed_actor,
        lines,
    );

    state.mark_actor_room_visited(movement.actor_id, movement.to_room_id);
    state.actors.actor_room_overrides.insert(
        movement.actor_id.to_string(),
        movement.to_room_id.to_string(),
    );
    if is_followed_actor || is_player {
        state.current_room_id = movement.to_room_id.to_string();
        if is_player {
            super::handlers::sync_followers_to_room(
                state,
                content,
                movement.from_room_id,
                movement.to_room_id,
                lines,
            );
        }
        if let Some(observation) = render_room_observation(
            content,
            state,
            movement.to_room_id,
            ObservationMode::Summary,
        ) {
            lines.extend(observation.0);
        }
    }
    let tags = state
        .actor(content, movement.actor_id)
        .map(|a| a.tags.as_slice())
        .unwrap_or(&[]);
    apply_narrating_world_hook_effects(
        state,
        content,
        hook_ids::ACTOR_MOVED,
        json!({
            "actor_id": movement.actor_id,
            "tags": tags,
            "from_room_id": movement.from_room_id,
            "to_room_id": movement.to_room_id,
        }),
        lines,
    )
    .unwrap_or_else(|error| eprintln!("[cinder] hook warning (actor.moved): {error}"));
    lines.extend_lines(advance_objective_for_signal(
        state,
        content,
        &format!(
            "actor_entered:{}:{}",
            movement.actor_id, movement.to_room_id
        ),
    ));
    lines.extend_lines(advance_house_progress_objectives(state, content));
    sync_followers_of_actor(
        state,
        content,
        movement.actor_id,
        movement.from_room_id,
        movement.to_room_id,
        lines,
    );
    // Re-check encirclement now that the actor occupies the destination room, so
    // a completed sigil ring converts enemies that walk into it after the fact.
    super::surround::trigger_surrounded_hooks_on_room_entry(
        state,
        content,
        movement.to_room_id,
        lines,
    );
    trigger_room_defenses(
        state,
        content,
        Some(movement.actor_id),
        movement.to_room_id,
        lines,
    );
}

fn clear_broken_pending_reply(
    state: &mut WorldState,
    content: &ContentPack,
    actor_id: &str,
    from_room_id: &str,
) {
    let Some(pending) = pending_reply_broken_by_move(state, actor_id, from_room_id) else {
        return;
    };
    apply_world_hook_effects(
        state,
        content,
        hook_ids::BROKEN_REPLY,
        json!({
            "event_kind": "broken_reply",
            "participant_a_id": pending.speaker_id,
            "participant_b_id": pending.listener_id,
        }),
    )
    .unwrap_or_else(|error| eprintln!("[cinder] hook warning (broken_reply): {error}"));
    state.clear_pending_reply(&pending.speaker_id, &pending.listener_id);
}

fn display_name_or_unknown<'a>(
    state: &'a WorldState,
    content: &'a ContentPack,
    actor_id: &'a str,
) -> &'a str {
    state
        .actor_display_name(content, actor_id)
        .unwrap_or_else(|| {
            if uuid::Uuid::parse_str(actor_id).is_ok() {
                "An unknown creature"
            } else {
                actor_id
            }
        })
}

fn resolve_moving_actor_name<'a>(
    state: &'a WorldState,
    content: &'a ContentPack,
    movement: &ActorMoveTransitionContext<'a>,
) -> &'a str {
    movement
        .actor_name
        .unwrap_or_else(|| display_name_or_unknown(state, content, movement.actor_id))
}

fn narrate_actor_move_transition(
    state: &WorldState,
    content: &ContentPack,
    movement: &ActorMoveTransitionContext<'_>,
    actor_name: &str,
    is_followed_actor: bool,
    lines: &mut NarrativeLines,
) {
    let in_origin = state.current_room_id == movement.from_room_id;
    let in_destination = state.current_room_id == movement.to_room_id;

    if let Some(command_text) = movement.command_text {
        if in_origin || is_followed_actor {
            lines.narration(command_text.to_string());
            return;
        }
    } else if !is_followed_actor && in_origin {
        if let Some(destination) = content.room(movement.to_room_id) {
            lines.narration(content.render_template(
                &content.presentation.presentation_text.actor_departed,
                &[
                    ("actor_name", actor_name),
                    ("room_title", destination.title.as_str()),
                ],
            ));
        }
        return;
    }

    if !is_followed_actor
        && in_destination
        && let Some(origin) = content.room(movement.from_room_id)
    {
        lines.narration(content.render_template(
            &content.presentation.presentation_text.actor_arrived,
            &[
                ("actor_name", actor_name),
                ("room_title", origin.title.as_str()),
            ],
        ));
    }
}

fn sync_followers_of_actor(
    state: &mut WorldState,
    content: &ContentPack,
    leader_id: &str,
    from_room_id: &str,
    to_room_id: &str,
    lines: &mut NarrativeLines,
) {
    let mut visited = std::collections::BTreeSet::new();
    visited.insert(leader_id.to_string());
    sync_followers_of_actor_inner(
        state,
        content,
        leader_id,
        from_room_id,
        to_room_id,
        lines,
        &mut visited,
    );
}

fn sync_followers_of_actor_inner(
    state: &mut WorldState,
    content: &ContentPack,
    leader_id: &str,
    from_room_id: &str,
    to_room_id: &str,
    lines: &mut NarrativeLines,
    visited: &mut std::collections::BTreeSet<String>,
) {
    let followers = state.followers_of(content, leader_id);
    let health_stat_id = if content.settings.combat.health_stat_id.is_empty() {
        "hp"
    } else {
        &content.settings.combat.health_stat_id
    };
    for follower_id in followers {
        if !visited.insert(follower_id.clone())
            || state.actor_is_offstage(content, &follower_id)
            || state.actor_is_defeated(&follower_id, health_stat_id)
            || state.actor_current_room_id(content, &follower_id) != from_room_id
        {
            continue;
        }
        state.mark_actor_room_visited(&follower_id, to_room_id);
        state
            .actors
            .actor_room_overrides
            .insert(follower_id.clone(), to_room_id.to_string());
        if state.current_room_id == to_room_id
            && let Some(origin) = content.room(from_room_id)
        {
            let actor_name = display_name_or_unknown(state, content, &follower_id);
            lines.narration(content.render_template(
                &content.presentation.presentation_text.actor_arrived,
                &[
                    ("actor_name", actor_name),
                    ("room_title", origin.title.as_str()),
                ],
            ));
        }
        if state.current_room_id == from_room_id
            && let Some(destination) = content.room(to_room_id)
        {
            let actor_name = display_name_or_unknown(state, content, &follower_id);
            lines.narration(content.render_template(
                &content.presentation.presentation_text.actor_departed,
                &[
                    ("actor_name", actor_name),
                    ("room_title", destination.title.as_str()),
                ],
            ));
        }
        lines.extend_lines(advance_objective_for_signal(
            state,
            content,
            &format!("actor_entered:{follower_id}:{to_room_id}"),
        ));
        sync_followers_of_actor_inner(
            state,
            content,
            &follower_id,
            from_room_id,
            to_room_id,
            lines,
            visited,
        );
    }
}
