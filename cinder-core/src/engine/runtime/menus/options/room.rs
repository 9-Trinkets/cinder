use super::sort_panel_options;
use crate::content::types::ActorDefinition;
use crate::engine::runtime::{CinderRuntime, PanelOption};
use crate::engine::state::{WorldState, display_actor_name};

impl CinderRuntime {
    /// Non-player, non-defeated actors currently present in the given room.
    pub(crate) fn room_actors_panel_options(&self, state: &WorldState) -> Vec<PanelOption> {
        self.in_room_actor_ids(state)
            .map(|(actor, room_id)| {
                let _ = room_id;
                let actor_name = display_actor_name(state, actor);
                PanelOption {
                    id: format!("actor:{}", actor.id),
                    title: actor_name.clone(),
                    command: format!("talk to {}", actor.id),
                    menu_text: actor_name,
                    group: None,
                }
            })
            .collect()
    }

    /// Living hostiles on stage available for ranged targeting within the current minimap.
    pub(crate) fn ranged_targets_panel_options(&self, state: &WorldState) -> Vec<PanelOption> {
        let current_map = self.content.map_for_room(&state.current_room_id);
        state
            .actors(&self.content)
            .filter_map(|actor| {
                if self.content.is_player_actor(&actor.id) {
                    return None;
                }
                if state.stance(&actor.id) != crate::engine::state::ActorStance::Hostile {
                    return None;
                }
                if state.actor_is_defeated(&actor.id, &self.content.settings.combat.health_stat_id)
                {
                    return None;
                }
                if state.actor_is_offstage(&self.content, &actor.id) {
                    return None;
                }
                let room_id = state.actor_room_id(&actor.id, &actor.room_id);
                // Player can only snipe targets that show up on the current minimap
                if let Some(map) = current_map {
                    if !map.rooms.iter().any(|r| r.room_id == room_id) {
                        return None;
                    }
                }
                let actor_name = display_actor_name(state, actor);
                let room_title = self
                    .content
                    .room(room_id)
                    .map(|r| r.title.as_str())
                    .unwrap_or(room_id);
                Some(PanelOption {
                    id: format!("actor:{}", actor.id),
                    title: actor_name.clone(),
                    command: format!("snipe {}", actor.id),
                    menu_text: actor_name,
                    group: Some(room_title.to_string()),
                })
            })
            .collect()
    }

    /// Ids of in-room, alive, non-player actors. Shared between look, talk,
    /// and follow so the actor-iteration predicate lives in one place.
    pub(crate) fn in_room_actor_ids<'a>(
        &'a self,
        state: &'a WorldState,
    ) -> impl Iterator<Item = (&'a ActorDefinition, &'a str)> {
        let current_room_id = &state.current_room_id;
        state.actors(&self.content).filter_map(move |actor| {
            if self.content.is_player_actor(&actor.id) {
                return None;
            }
            let actor_room = state.actor_room_id(&actor.id, &actor.room_id);
            if actor_room == current_room_id
                && !state.actor_is_defeated(&actor.id, &self.content.settings.combat.health_stat_id)
            {
                Some((actor, actor_room))
            } else {
                None
            }
        })
    }

    pub(crate) fn room_exit_panel_options(
        &self,
        state: &WorldState,
        current_room_id: &str,
    ) -> Vec<PanelOption> {
        let Some(current_room) = self.content.room(current_room_id) else {
            return Vec::new();
        };
        let exit_ids: Vec<String> = current_room
            .exits
            .iter()
            .filter(|e| self.content.exit_is_open(state, current_room_id, e))
            .map(|e| e.room_id.clone())
            .collect();
        let rooms_iter = self
            .content
            .rooms
            .iter()
            .filter(move |room| exit_ids.contains(&room.id));
        let mut options = rooms_iter
            .map(|room| {
                let exit_def = current_room.exits.iter().find(|e| e.room_id == room.id);
                let exit_label = exit_def.map(|e| e.label.as_str()).unwrap_or(&room.id);
                let title = exit_def
                    .and_then(|e| e.menu_label.clone())
                    .unwrap_or_else(|| room.title.clone());
                PanelOption {
                    id: room.id.clone(),
                    title: title.clone(),
                    command: format!("go {exit_label}"),
                    menu_text: room.title.clone(),
                    group: None,
                }
            })
            .collect::<Vec<_>>();
        sort_panel_options(&mut options);
        options
    }

    pub(crate) fn current_room_feature_panel_options(
        &self,
        state: &WorldState,
        current_room_id: &str,
    ) -> Vec<PanelOption> {
        let Some(room) = self.content.room(current_room_id) else {
            return Vec::new();
        };
        room.features
            .iter()
            .filter(|feature| {
                state
                    .feature_state(&self.content, current_room_id, &feature.id)
                    .as_deref()
                    != Some("absent")
            })
            .map(|feature| {
                let title = self.content.feature_label(state, current_room_id, feature);
                let alias = feature
                    .aliases
                    .first()
                    .map(|a| a.as_str())
                    .unwrap_or(&feature.label);
                PanelOption {
                    id: format!("feature:{}", feature.id),
                    title,
                    command: format!("x {alias}"),
                    menu_text: String::new(),
                    group: None,
                }
            })
            .collect()
    }

    pub(crate) fn follow_actor_panel_options(&self, state: &WorldState) -> Vec<PanelOption> {
        let nobody_label = self.content.ui_text.follow_nobody_option.clone();
        let mut options = vec![PanelOption {
            id: "none".to_string(),
            title: nobody_label.clone(),
            command: "unfollow".to_string(),
            menu_text: nobody_label,
            group: None,
        }];
        options.extend(
            self.content
                .actors
                .iter()
                .filter(|actor| !self.content.is_player_actor(&actor.id))
                .map(|actor| {
                    let room_id = state.actor_room_id(&actor.id, &actor.room_id);
                    let room_title = self
                        .content
                        .room(room_id)
                        .map(|room| room.title.clone())
                        .unwrap_or_else(|| room_id.to_string());
                    let actor_name = display_actor_name(state, actor);
                    PanelOption {
                        id: actor.id.clone(),
                        title: actor_name.clone(),
                        command: format!("follow {}", actor.id),
                        menu_text: format!("{} ({room_title})", actor_name),
                        group: None,
                    }
                }),
        );
        options
    }

    pub(crate) fn teleport_anchors_panel_options(&self, state: &WorldState) -> Vec<PanelOption> {
        let chalk_enabled = self.content.teleports.max_chalk_anchors != Some(0);
        let mut options = Vec::new();
        for anchor in &self.content.teleports.permanent_anchors {
            if anchor.room_id == state.current_room_id
                || !self.content.teleport_anchor_is_armed(state, anchor)
            {
                continue;
            }
            let group = anchor
                .group
                .clone()
                .or_else(|| chalk_enabled.then(|| "permanent".to_string()));
            options.push(PanelOption {
                id: anchor.room_id.clone(),
                title: anchor.title.clone(),
                command: format!("teleport {}", anchor.room_id),
                menu_text: anchor.subtitle.clone().unwrap_or_default(),
                group,
            });
        }
        for room_id in &state.chalk_anchors {
            if room_id == &state.current_room_id {
                continue;
            }
            let room_title = self
                .content
                .room(room_id)
                .map(|r| r.title.as_str())
                .unwrap_or(room_id);
            options.push(PanelOption {
                id: room_id.clone(),
                title: room_title.to_string(),
                command: format!("teleport {room_id}"),
                menu_text: String::new(),
                group: Some("ephemeral".to_string()),
            });
        }
        options
    }
}
