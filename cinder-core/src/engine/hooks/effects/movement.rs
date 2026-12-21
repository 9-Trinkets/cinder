use super::WorldHookEffect;
use crate::content::types::ContentPack;
use crate::engine::narrative::NarrativeLines;
use crate::engine::state::{ActorStance, WorldState};

impl WorldHookEffect {
    #[allow(clippy::too_many_arguments)]
    pub(super) fn apply_move_actors(
        &self,
        state: &mut WorldState,
        content: &ContentPack,
        actor_id: Option<&str>,
        tag: Option<&str>,
        stance: Option<ActorStance>,
        following_player: bool,
        room_id: &str,
        lines: Option<&mut NarrativeLines>,
    ) {
        let target_room_id = if room_id == "player" || room_id == "current_room" {
            state.current_room_id.clone()
        } else {
            room_id.to_string()
        };

        if let Some(tag) = tag {
            Self::apply_move_tagged_actors(state, content, tag, stance, &target_room_id);
        }

        if following_player {
            Self::apply_move_following_actors(state, content, &target_room_id);
        }

        if let Some(actor_id) = actor_id {
            self.apply_move_single_actor(state, content, actor_id, &target_room_id, lines);
        }
    }

    fn apply_move_tagged_actors(
        state: &mut WorldState,
        content: &ContentPack,
        tag: &str,
        stance: Option<ActorStance>,
        target_room_id: &str,
    ) {
        let health_stat_id = &content.settings.combat.health_stat_id;
        let matching_actors: Vec<String> = state
            .actors(content)
            .filter(|actor| {
                !content.is_player_actor(&actor.id)
                    && actor.tags.iter().any(|actor_tag| actor_tag.as_str() == tag)
                    && !state.actor_is_defeated(&actor.id, health_stat_id)
                    && !state.actor_is_offstage(content, &actor.id)
                    && !state.actor_is_imprisoned(content, &actor.id)
                    && stance.map_or(true, |s| state.stance(&actor.id) == s)
            })
            .map(|actor| actor.id.clone())
            .collect();

        for id in matching_actors {
            state.mark_actor_room_visited(&id, target_room_id);
            state.set_actor_room(&id, target_room_id);
        }
    }

    /// Moves every living actor that follows the player to `target_room_id`.
    fn apply_move_following_actors(
        state: &mut WorldState,
        content: &ContentPack,
        target_room_id: &str,
    ) {
        let health_stat_id = &content.settings.combat.health_stat_id;
        let party: Vec<String> = state
            .actors(content)
            .filter(|actor| {
                !content.is_player_actor(&actor.id)
                    && state.follows_player(&actor.id)
                    && !state.actor_is_defeated(&actor.id, health_stat_id)
                    && !state.actor_is_offstage(content, &actor.id)
                    && !state.actor_is_imprisoned(content, &actor.id)
            })
            .map(|actor| actor.id.clone())
            .collect();
        for id in party {
            state.mark_actor_room_visited(&id, target_room_id);
            state.set_actor_room(&id, target_room_id);
        }
    }

    fn apply_move_single_actor(
        &self,
        state: &mut WorldState,
        content: &ContentPack,
        actor_id: &str,
        target_room_id: &str,
        lines: Option<&mut NarrativeLines>,
    ) {
        let is_player =
            actor_id == "player" || actor_id == content.settings.combat.player_actor_id.as_str();
        if is_player {
            self.apply_move_player(state, content, target_room_id, lines);
        } else {
            state.mark_actor_room_visited(actor_id, target_room_id);
            state.set_actor_room(actor_id, target_room_id);
        }
    }

    fn apply_move_player(
        &self,
        state: &mut WorldState,
        content: &ContentPack,
        target_room_id: &str,
        lines: Option<&mut NarrativeLines>,
    ) {
        let from_room_id = state.current_room_id.clone();
        if from_room_id == target_room_id {
            return;
        }
        let first_visit =
            !state.actor_has_visited_room(&content.settings.combat.player_actor_id, target_room_id);
        state.current_room_id = target_room_id.to_string();
        state.mark_actor_room_visited(&content.settings.combat.player_actor_id, target_room_id);
        state.set_actor_room(&content.settings.combat.player_actor_id, target_room_id);
        state.set_actor_room("player", target_room_id);
        if let Some(lines) = lines {
            lines.extend_lines(
                crate::engine::reducer::beat_advance::advance_objective_for_signal(
                    state,
                    content,
                    &format!("room_left:{from_room_id}"),
                ),
            );
            lines.extend_lines(
                crate::engine::reducer::beat_advance::advance_objective_for_signal(
                    state,
                    content,
                    &format!("room_entered:{target_room_id}"),
                ),
            );
            lines.extend_lines(
                crate::engine::reducer::beat_advance::advance_objective_for_signal(
                    state,
                    content,
                    &format!("player_moved:{target_room_id}"),
                ),
            );
            lines.extend_lines(
                crate::engine::reducer::beat_advance::advance_objective_for_signal(
                    state,
                    content,
                    "player_moved",
                ),
            );
            let _ = crate::engine::hooks::apply_narrating_world_hook_effects(
                state,
                content,
                crate::engine::hook_ids::PLAYER_MOVED,
                serde_json::json!({
                    "from_room_id": from_room_id,
                    "to_room_id": target_room_id,
                    "first_visit": first_visit,
                    "story_vars": state.story_vars.to_map(),
                }),
                lines,
            );
        }
    }
}
