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
    if let Some(pending) =
        pending_reply_broken_by_move(state, movement.actor_id, movement.from_room_id)
    {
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
    let is_followed_actor = state.relations.followed_actor_id.as_deref() == Some(movement.actor_id);
    let is_player = movement.actor_id == content.settings.combat.player_actor_id;
    let actor_name = movement
        .actor_name
        .or_else(|| state.actor_display_name(content, movement.actor_id))
        .unwrap_or_else(|| {
            if uuid::Uuid::parse_str(movement.actor_id).is_ok() {
                "An unknown creature"
            } else {
                movement.actor_id
            }
        });
    if let Some(command_text) = movement.command_text {
        if state.current_room_id == movement.from_room_id || is_followed_actor {
            lines.narration(command_text.to_string());
        } else if !is_followed_actor
            && state.current_room_id == movement.to_room_id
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
    } else if !is_followed_actor && state.current_room_id == movement.from_room_id {
        if let Some(destination) = content.room(movement.to_room_id) {
            lines.narration(content.render_template(
                &content.presentation.presentation_text.actor_departed,
                &[
                    ("actor_name", actor_name),
                    ("room_title", destination.title.as_str()),
                ],
            ));
        }
    } else if !is_followed_actor
        && state.current_room_id == movement.to_room_id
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

pub(crate) fn trigger_room_defenses(
    state: &mut WorldState,
    content: &ContentPack,
    triggering_actor_id: Option<&str>,
    room_id: &str,
    lines: &mut NarrativeLines,
) {
    trigger_room_mines(state, content, triggering_actor_id, room_id, lines);
    trigger_room_wire_snare(state, content, triggering_actor_id, room_id, lines);
    trigger_room_fire_patch(state, content, triggering_actor_id, room_id, lines);
}

pub(crate) fn trigger_room_mines(
    state: &mut WorldState,
    content: &ContentPack,
    triggering_actor_id: Option<&str>,
    room_id: &str,
    lines: &mut NarrativeLines,
) {
    if let Some(actor_id) = triggering_actor_id {
        let is_hostile = state
            .actor(content, actor_id)
            .map(|a| a.tags.iter().any(|t| t == "enemy" || t == "alien"))
            .unwrap_or(false);
        if !is_hostile {
            return;
        }
    }
    let has_mine = state
        .loose_room_items(room_id)
        .iter()
        .any(|(id, count)| id == "solar_spark_mine" && *count > 0);
    if !has_mine {
        return;
    }

    state.remove_item_from_storage(
        "solar_spark_mine",
        crate::content::types::ItemStorageTarget::CurrentRoom,
        room_id,
    );

    let room_title = content
        .room(room_id)
        .map(|r| r.title.as_str())
        .unwrap_or(room_id);

    if room_id == state.current_room_id {
        if let Some(actor_id) = triggering_actor_id {
            let actor_name = super::combat::actor_display_name(state, content, actor_id);
            lines.narration(format!(
                "A blinding golden solar flash erupts beneath {actor_name} with a high-pitched sparkle-boom! The Solar Spark Mine discharges a searing shockwave across the snow!"
            ));
        } else {
            lines.narration(format!(
                "The Solar Spark Mine detects alien bio-signatures and immediately detonates with a high-pitched sparkle-boom! A searing solar shockwave sweeps across {room_title}!"
            ));
        }
    } else if state.current_room_id == "watchtower_top" {
        lines.narration(format!(
            "From the watchtower roof ledge, you see a dazzling flash and hear the sharp crack of a Solar Spark Mine detonating down in {room_title}!"
        ));
    } else {
        lines.narration(format!(
            "A sharp blast and muffled detonation echoes from {room_title} as a perimeter mine detonates!"
        ));
    }

    let health_stat = &content.settings.combat.health_stat_id;
    let hostiles_in_room: Vec<String> = state
        .actors(content)
        .filter(|actor| {
            if state.actor_is_defeated(&actor.id, health_stat) {
                return false;
            }
            if state.actor_is_offstage(content, &actor.id) {
                return false;
            }
            if state.actor_room_id(&actor.id, &actor.room_id) != room_id {
                return false;
            }
            actor.tags.iter().any(|t| t == "enemy" || t == "alien")
                || state.stance(&actor.id) == crate::engine::state::ActorStance::Hostile
        })
        .map(|actor| actor.id.clone())
        .collect();

    if hostiles_in_room.len() > 1
        && (room_id == state.current_room_id || state.current_room_id == "watchtower_top")
    {
        lines.narration(format!(
            "The searing solar shockwave engulfs all {} hostiles in {}!",
            hostiles_in_room.len(),
            room_title
        ));
    }

    for target_id in &hostiles_in_room {
        let _ = state.adjust_actor_stat(content, target_id, health_stat, -30);
        let remaining_hp = state.actor_stat(target_id, health_stat);
        if remaining_hp <= 0 {
            super::combat::defeat_actor(state, content, target_id, room_id, lines);
        }
    }
}

pub(crate) fn trigger_room_wire_snare(
    state: &mut WorldState,
    content: &ContentPack,
    triggering_actor_id: Option<&str>,
    room_id: &str,
    lines: &mut NarrativeLines,
) {
    if let Some(actor_id) = triggering_actor_id {
        let is_hostile = state
            .actor(content, actor_id)
            .map(|a| a.tags.iter().any(|t| t == "enemy" || t == "alien"))
            .unwrap_or(false)
            || state.stance(actor_id) == crate::engine::state::ActorStance::Hostile;
        if !is_hostile {
            return;
        }
    }
    let has_wire = state
        .loose_room_items(room_id)
        .iter()
        .any(|(id, count)| id == "barbed_wire_spool" && *count > 0);
    if !has_wire {
        return;
    }

    let room_title = content
        .room(room_id)
        .map(|r| r.title.as_str())
        .unwrap_or(room_id);

    let health_stat = &content.settings.combat.health_stat_id;
    let targets: Vec<String> = if let Some(actor_id) = triggering_actor_id {
        vec![actor_id.to_string()]
    } else {
        state
            .actors(content)
            .filter(|actor| {
                if state.actor_is_defeated(&actor.id, health_stat) {
                    return false;
                }
                if state.actor_is_offstage(content, &actor.id) {
                    return false;
                }
                if state.actor_room_id(&actor.id, &actor.room_id) != room_id {
                    return false;
                }
                actor.tags.iter().any(|t| t == "enemy" || t == "alien")
                    || state.stance(&actor.id) == crate::engine::state::ActorStance::Hostile
            })
            .map(|actor| actor.id.clone())
            .collect()
    };

    if targets.is_empty() {
        return;
    }

    for target_id in &targets {
        let actor_name = super::combat::actor_display_name(state, content, target_id);
        if room_id == state.current_room_id {
            lines.narration(format!(
                "{actor_name} collides violently with the razor-sharp barbed wire! Coils of steel bite deep, thrashing and lacerating the creature!"
            ));
        } else if state.current_room_id == "watchtower_top" {
            lines.narration(format!(
                "From the watchtower roof ledge, you watch {actor_name} stumble and thrash violently into the barbed wire snare strung in {room_title}!"
            ));
        } else {
            lines.narration(format!(
                "The screech of tearing wire and thrashing echoes from {room_title} as a hostile strikes perimeter wire!"
            ));
        }

        let _ = state.adjust_actor_stat(content, target_id, health_stat, -10);
        let remaining_hp = state.actor_stat(target_id, health_stat);
        if remaining_hp <= 0 {
            super::combat::defeat_actor(state, content, target_id, room_id, lines);
        }

        // Increment hit counter for wire in this room
        let hits_key = format!("wire_hits_{room_id}");
        let hits: u32 = state
            .story_vars
            .get(&hits_key)
            .and_then(|s| s.parse().ok())
            .unwrap_or(0)
            + 1;
        if hits >= 3 {
            state.story_vars.remove(&hits_key);
            state.remove_item_from_storage(
                "barbed_wire_spool",
                crate::content::types::ItemStorageTarget::CurrentRoom,
                room_id,
            );
            if room_id == state.current_room_id || state.current_room_id == "watchtower_top" {
                lines.narration(format!(
                    "The strained barbed wire snare in {room_title} snaps slack under the strain, its mangled coils collapsing into the snow."
                ));
            }
        } else {
            state.story_vars.set_unchecked(&hits_key, &hits.to_string());
        }
    }
}

pub(crate) fn trigger_room_fire_patch(
    state: &mut WorldState,
    content: &ContentPack,
    triggering_actor_id: Option<&str>,
    room_id: &str,
    lines: &mut NarrativeLines,
) {
    if let Some(actor_id) = triggering_actor_id {
        let is_hostile = state
            .actor(content, actor_id)
            .map(|a| a.tags.iter().any(|t| t == "enemy" || t == "alien"))
            .unwrap_or(false)
            || state.stance(actor_id) == crate::engine::state::ActorStance::Hostile;
        if !is_hostile {
            return;
        }
    }
    let fire_key = format!("fire_patch_{room_id}");
    let _duration: u32 = match state.story_vars.get(&fire_key).and_then(|s| s.parse().ok()) {
        Some(d) if d > 0 => d,
        _ => return,
    };

    let room_title = content
        .room(room_id)
        .map(|r| r.title.as_str())
        .unwrap_or(room_id);

    let health_stat = &content.settings.combat.health_stat_id;
    let targets: Vec<String> = if let Some(actor_id) = triggering_actor_id {
        vec![actor_id.to_string()]
    } else {
        state
            .actors(content)
            .filter(|actor| {
                if state.actor_is_defeated(&actor.id, health_stat) {
                    return false;
                }
                if state.actor_is_offstage(content, &actor.id) {
                    return false;
                }
                if state.actor_room_id(&actor.id, &actor.room_id) != room_id {
                    return false;
                }
                actor.tags.iter().any(|t| t == "enemy" || t == "alien")
                    || state.stance(&actor.id) == crate::engine::state::ActorStance::Hostile
            })
            .map(|actor| actor.id.clone())
            .collect()
    };

    if targets.is_empty() {
        return;
    }

    for target_id in &targets {
        let actor_name = super::combat::actor_display_name(state, content, target_id);
        if room_id == state.current_room_id {
            lines.narration(format!(
                "{actor_name} wades directly into the roaring fire patch! Searing amber flames scorch bio-matter and ignite alien sludge!"
            ));
        } else if state.current_room_id == "watchtower_top" {
            lines.narration(format!(
                "From the watchtower roof ledge, you see {actor_name} engulfed in radiant flames as it crosses the burning snow of {room_title}!"
            ));
        } else {
            lines.narration(format!(
                "Crackling flames and shrieks echo from {room_title} as hostiles burn in the fire patch!"
            ));
        }

        let _ = state.adjust_actor_stat(content, target_id, health_stat, -8);
        let remaining_hp = state.actor_stat(target_id, health_stat);
        if remaining_hp <= 0 {
            super::combat::defeat_actor(state, content, target_id, room_id, lines);
        }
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
