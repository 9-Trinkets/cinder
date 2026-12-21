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

fn resolve_moving_actor_name<'a>(
    state: &'a WorldState,
    content: &'a ContentPack,
    movement: &ActorMoveTransitionContext<'a>,
) -> &'a str {
    movement
        .actor_name
        .or_else(|| state.actor_display_name(content, movement.actor_id))
        .unwrap_or_else(|| {
            if uuid::Uuid::parse_str(movement.actor_id).is_ok() {
                "An unknown creature"
            } else {
                movement.actor_id
            }
        })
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

pub(crate) fn trigger_room_defenses(
    state: &mut WorldState,
    content: &ContentPack,
    triggering_actor_id: Option<&str>,
    room_id: &str,
    lines: &mut NarrativeLines,
) {
    if let Some(actor_id) = triggering_actor_id {
        if !is_hostile_actor(state, content, actor_id) {
            return;
        }
    }
    trigger_loose_hazards(state, content, triggering_actor_id, room_id, lines);
    trigger_lingering_hazards(state, content, triggering_actor_id, room_id, lines);
}

fn is_hostile_actor(state: &WorldState, content: &ContentPack, actor_id: &str) -> bool {
    state
        .actor(content, actor_id)
        .map(|a| a.tags.iter().any(|t| t == "enemy" || t == "alien"))
        .unwrap_or(false)
        || state.stance(actor_id) == crate::engine::state::ActorStance::Hostile
}

fn hostiles_in_room(state: &WorldState, content: &ContentPack, room_id: &str) -> Vec<String> {
    let health_stat = &content.settings.combat.health_stat_id;
    state
        .actors(content)
        .filter(|actor| {
            !state.actor_is_defeated(&actor.id, health_stat)
                && !state.actor_is_offstage(content, &actor.id)
                && state.actor_room_id(&actor.id, &actor.room_id) == room_id
                && (actor.tags.iter().any(|t| t == "enemy" || t == "alien")
                    || state.stance(&actor.id) == crate::engine::state::ActorStance::Hostile)
        })
        .map(|actor| actor.id.clone())
        .collect()
}

fn render_hazard_msg(content: &ContentPack, msg_or_key: &str, params: &[(&str, &str)]) -> String {
    if let Some(rendered) = content.render_message(msg_or_key, params) {
        rendered
    } else {
        let mut text = msg_or_key.to_string();
        for (k, v) in params {
            text = text.replace(&format!("{{{k}}}"), v);
        }
        text
    }
}

fn trigger_loose_hazards(
    state: &mut WorldState,
    content: &ContentPack,
    triggering_actor_id: Option<&str>,
    room_id: &str,
    lines: &mut NarrativeLines,
) {
    let loose_items: Vec<(String, u32)> = state
        .loose_room_items(room_id)
        .iter()
        .map(|(id, count)| (id.clone(), *count))
        .collect();

    for (item_id, count) in loose_items {
        if count == 0 {
            continue;
        }
        let Some(item_def) = content.item(&item_id) else {
            continue;
        };
        let Some(hazard) = &item_def.hazard else {
            continue;
        };
        trigger_loose_hazard(
            state,
            content,
            &item_id,
            hazard,
            triggering_actor_id,
            room_id,
            lines,
        );
    }
}

fn trigger_loose_hazard(
    state: &mut WorldState,
    content: &ContentPack,
    item_id: &str,
    hazard: &crate::content::types::ItemHazardDefinition,
    triggering_actor_id: Option<&str>,
    room_id: &str,
    lines: &mut NarrativeLines,
) {
    let targets = resolve_hazard_targets(state, content, hazard.aoe, triggering_actor_id, room_id);
    if targets.is_empty() {
        return;
    }

    narrate_hazard_activation(state, content, hazard, triggering_actor_id, room_id, lines);

    let room_title = content
        .room(room_id)
        .map(|r| r.title.as_str())
        .unwrap_or(room_id);

    if hazard.aoe
        && targets.len() > 1
        && (room_id == state.current_room_id || player_in_overlook_room(state, content))
    {
        if let Some(aoe_key) = &hazard.aoe_blast_message {
            let msg = render_hazard_msg(
                content,
                aoe_key,
                &[
                    ("count", &targets.len().to_string()),
                    ("room_title", room_title),
                ],
            );
            lines.narration(msg);
        }
    }

    apply_hazard_damage(state, content, &targets, hazard.damage, room_id, lines);
    update_hazard_durability(state, content, item_id, hazard, room_id, lines);
}

fn player_in_overlook_room(state: &WorldState, content: &ContentPack) -> bool {
    content
        .room(&state.current_room_id)
        .is_some_and(|room| room.overlook)
}

fn resolve_hazard_targets(
    state: &WorldState,
    content: &ContentPack,
    is_aoe: bool,
    triggering_actor_id: Option<&str>,
    room_id: &str,
) -> Vec<String> {
    if is_aoe {
        hostiles_in_room(state, content, room_id)
    } else if let Some(actor_id) = triggering_actor_id {
        vec![actor_id.to_string()]
    } else {
        hostiles_in_room(state, content, room_id)
    }
}

fn narrate_hazard_activation(
    state: &WorldState,
    content: &ContentPack,
    hazard: &crate::content::types::ItemHazardDefinition,
    triggering_actor_id: Option<&str>,
    room_id: &str,
    lines: &mut NarrativeLines,
) {
    let room_title = content
        .room(room_id)
        .map(|r| r.title.as_str())
        .unwrap_or(room_id);
    let actor_name = triggering_actor_id
        .map(|id| super::combat::actor_display_name(state, content, id))
        .unwrap_or_default();

    if room_id == state.current_room_id {
        if triggering_actor_id.is_some() {
            if let Some(trigger_key) = &hazard.trigger_message {
                lines.narration(render_hazard_msg(
                    content,
                    trigger_key,
                    &[("actor_name", &actor_name), ("room_title", room_title)],
                ));
            }
        } else if let Some(ambient_key) = hazard
            .ambient_trigger_message
            .as_ref()
            .or(hazard.trigger_message.as_ref())
        {
            lines.narration(render_hazard_msg(
                content,
                ambient_key,
                &[("actor_name", &actor_name), ("room_title", room_title)],
            ));
        }
    } else if player_in_overlook_room(state, content) && hazard.remote_watchtower_message.is_some()
    {
        lines.narration(render_hazard_msg(
            content,
            hazard.remote_watchtower_message.as_deref().unwrap(),
            &[("actor_name", &actor_name), ("room_title", room_title)],
        ));
    } else if let Some(echo_key) = &hazard.remote_echo_message {
        lines.narration(render_hazard_msg(
            content,
            echo_key,
            &[("actor_name", &actor_name), ("room_title", room_title)],
        ));
    }
}

fn apply_hazard_damage(
    state: &mut WorldState,
    content: &ContentPack,
    targets: &[String],
    damage: i32,
    room_id: &str,
    lines: &mut NarrativeLines,
) {
    let health_stat = &content.settings.combat.health_stat_id;
    for target_id in targets {
        let _ = state.adjust_actor_stat(content, target_id, health_stat, -damage);
        let remaining_hp = state.actor_stat(target_id, health_stat);
        if remaining_hp <= 0 {
            super::combat::defeat_actor(state, content, target_id, room_id, lines);
        }
    }
}

fn update_hazard_durability(
    state: &mut WorldState,
    content: &ContentPack,
    item_id: &str,
    hazard: &crate::content::types::ItemHazardDefinition,
    room_id: &str,
    lines: &mut NarrativeLines,
) {
    if hazard.durability <= 1 {
        state.remove_item_from_storage(
            item_id,
            crate::content::types::ItemStorageTarget::CurrentRoom,
            room_id,
        );
        return;
    }

    let hits_key = format!("hazard_hits_{room_id}_{item_id}");
    let legacy_hits_key = format!("wire_hits_{room_id}");
    let current_hits = state
        .story_vars
        .get(&hits_key)
        .or_else(|| state.story_vars.get(&legacy_hits_key))
        .and_then(|s| s.parse::<u32>().ok())
        .unwrap_or(0)
        + 1;

    if current_hits >= hazard.durability {
        state.story_vars.remove(&hits_key);
        state.story_vars.remove(&legacy_hits_key);
        state.remove_item_from_storage(
            item_id,
            crate::content::types::ItemStorageTarget::CurrentRoom,
            room_id,
        );
        if let Some(depleted_key) = &hazard.depleted_message {
            if room_id == state.current_room_id || player_in_overlook_room(state, content) {
                let room_title = content
                    .room(room_id)
                    .map(|r| r.title.as_str())
                    .unwrap_or(room_id);
                lines.narration(render_hazard_msg(
                    content,
                    depleted_key,
                    &[("room_title", room_title)],
                ));
            }
        }
    } else {
        state
            .story_vars
            .set_unchecked(&hits_key, &current_hits.to_string());
        if item_id == "barbed_wire_spool" {
            state
                .story_vars
                .set_unchecked(&legacy_hits_key, &current_hits.to_string());
        }
    }
}

fn trigger_lingering_hazards(
    state: &mut WorldState,
    content: &ContentPack,
    triggering_actor_id: Option<&str>,
    room_id: &str,
    lines: &mut NarrativeLines,
) {
    let fire_key = format!("fire_patch_{room_id}");
    let _duration: u32 = match state.story_vars.get(&fire_key).and_then(|s| s.parse().ok()) {
        Some(d) if d > 0 => d,
        _ => return,
    };

    let Some(hazard_item) = content
        .items
        .iter()
        .find(|i| i.hazard.as_ref().and_then(|h| h.linger_turns).is_some())
    else {
        return;
    };
    let Some(hazard) = &hazard_item.hazard else {
        return;
    };

    let targets = resolve_hazard_targets(state, content, false, triggering_actor_id, room_id);
    if targets.is_empty() {
        return;
    }

    for target_id in &targets {
        narrate_hazard_activation(state, content, hazard, Some(target_id), room_id, lines);
    }

    let damage = hazard.linger_damage.unwrap_or(hazard.damage);
    apply_hazard_damage(state, content, &targets, damage, room_id, lines);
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
        if !visited.insert(follower_id.clone()) {
            continue;
        }
        if state.actor_is_offstage(content, &follower_id) {
            continue;
        }
        if state.actor_is_defeated(&follower_id, health_stat_id) {
            continue;
        }
        let follower_room = state.actor_current_room_id(content, &follower_id);
        if follower_room != from_room_id {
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
            let actor_name = state
                .actor_display_name(content, &follower_id)
                .unwrap_or_else(|| {
                    if uuid::Uuid::parse_str(&follower_id).is_ok() {
                        "An unknown creature"
                    } else {
                        follower_id.as_str()
                    }
                });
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
            let actor_name = state
                .actor_display_name(content, &follower_id)
                .unwrap_or_else(|| {
                    if uuid::Uuid::parse_str(&follower_id).is_ok() {
                        "An unknown creature"
                    } else {
                        follower_id.as_str()
                    }
                });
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
