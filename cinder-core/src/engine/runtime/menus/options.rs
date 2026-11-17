use super::super::{CinderRuntime, PanelOption};
use crate::content::types::PanelDataSource;
use crate::engine::state::{WorldState, display_actor_name};
use std::error::Error;

impl CinderRuntime {
    /// Builds the option list for a session action's panel, dispatching on the
    /// panel's `data_source`. All session menus (look, talk, move, follow) and
    /// the authored action panels are driven through this single generic entry
    /// point so option construction stays data-driven rather than bespoke.
    pub fn panel_options(
        &self,
        data_source: &PanelDataSource,
    ) -> Result<Vec<PanelOption>, Box<dyn Error>> {
        let state = self
            .state
            .lock()
            .map_err(|_| "failed to lock runtime state for panel options")?;
        let current_room_id = &state.current_room_id;
        let options = match data_source {
            PanelDataSource::ActorsInRoom => self.room_actors_panel_options(&state),
            PanelDataSource::Exits => self.room_exit_panel_options(&state, current_room_id),
            PanelDataSource::Features => {
                self.current_room_feature_panel_options(&state, current_room_id)
            }
            PanelDataSource::LooseRoomItems => state
                .loose_room_items(current_room_id)
                .into_iter()
                .filter_map(|(item_id, _count)| {
                    let item = self.content.item(&item_id)?;
                    if !item.is_takeable() {
                        return None;
                    }
                    Some((item_id.clone(), item.label.clone()))
                })
                .chain(
                    state
                        .takeable_feature_items(&self.content, current_room_id)
                        .into_iter()
                        .map(|(_, item_id, _)| {
                            let title = self.content.item_label(&item_id).to_string();
                            (item_id, title)
                        }),
                )
                .map(|(item_id, title)| PanelOption {
                    id: item_id.clone(),
                    title,
                    command: format!("take {item_id}"),
                    menu_text: String::new(),
                    group: None,
                })
                .collect(),
            PanelDataSource::InventoryItems => self.inventory_panel_options(&state),
            PanelDataSource::CraftableItems => Vec::new(),
            PanelDataSource::ActorInteractions => self.interaction_panel_options(&state, true),
            PanelDataSource::FeatureInteractions => self.interaction_panel_options(&state, false),
            PanelDataSource::FollowActors => self.follow_actor_panel_options(&state),
            PanelDataSource::TeleportAnchors => self.teleport_anchors_panel_options(&state),
            PanelDataSource::RangedTargets => self.ranged_targets_panel_options(&state),
        };
        Ok(options)
    }

    /// The interactions on offer from the room's actors (`say`) or features (`do`).
    fn interaction_panel_options(&self, state: &WorldState, actors: bool) -> Vec<PanelOption> {
        let verb = if actors { "say" } else { "do" };
        let mut options: Vec<PanelOption> =
            crate::engine::interactions::room_interactions(&self.content, state)
                .into_iter()
                .filter(|offered| offered.is_actor() == actors)
                .map(|offered| PanelOption {
                    id: format!("{}:{}", offered.owner_id(), offered.interaction.id),
                    title: offered.interaction.label.clone(),
                    command: format!("{verb} {}:{}", offered.owner_id(), offered.interaction.id),
                    menu_text: String::new(),
                    group: None,
                })
                .collect();

        let has_furnace = self
            .content
            .feature(&state.current_room_id, "reclamation_furnace")
            .is_some();
        if !actors && has_furnace {
            options.retain(|opt| !opt.id.starts_with("reclamation_furnace:burn_"));

            let mut carried_husks = Vec::new();
            for (item_id, count) in &state.inventory.player_inventory {
                if *count == 0 {
                    continue;
                }
                if let Some(item) = self.content.item(item_id) {
                    let is_husk = item.tags.iter().any(|t| {
                        t == "husk"
                            || t == "slime_mite_husk"
                            || t == "slime_stalker_husk"
                            || t == "burnable"
                    }) || item.id.starts_with("husk")
                        || item.label.to_ascii_lowercase().contains("husk");
                    if is_husk {
                        for _ in 0..*count {
                            carried_husks.push((item_id.clone(), item));
                        }
                    }
                }
            }

            carried_husks.sort_by(|a, b| a.0.cmp(&b.0));

            if carried_husks.len() > 1 {
                options.push(PanelOption {
                    id: "reclamation_furnace:burn_all_husks".to_string(),
                    title: format!(
                        "Feed all husks into furnace ({} husks)",
                        carried_husks.len()
                    ),
                    command: format!("{verb} reclamation_furnace:burn_all_husks"),
                    menu_text: String::new(),
                    group: None,
                });
            }

            for (item_id, item) in carried_husks {
                let archetype = if item
                    .tags
                    .iter()
                    .any(|t| t == "slime_stalker_husk" || t == "slime_stalker")
                    || item.id.contains("stalker")
                {
                    "stalker"
                } else if item.tags.iter().any(|t| t == "frost_crawler_husk")
                    || item.id.contains("crawler")
                {
                    "crawler"
                } else if item.tags.iter().any(|t| t == "chitin_burrower_husk")
                    || item.id.contains("burrower")
                {
                    "burrower"
                } else if item.tags.iter().any(|t| t == "spore_hulk_husk")
                    || item.id.contains("hulk")
                {
                    "hulk"
                } else if item.tags.iter().any(|t| t == "thorn_strider_husk")
                    || item.id.contains("strider")
                {
                    "strider"
                } else {
                    "mite"
                };

                let title = format!("Feed {} into furnace", item.label);

                let interaction_id = if item.tags.iter().any(|t| t == "slime_mite_husk_1") {
                    "burn_mite_husk_1".to_string()
                } else if item.tags.iter().any(|t| t == "slime_mite_husk_2") {
                    "burn_mite_husk_2".to_string()
                } else if item.tags.iter().any(|t| t == "slime_stalker_husk_1") {
                    "burn_stalker_husk_1".to_string()
                } else if archetype == "mite"
                    && item_id == "slime_mite_husk"
                    && state.story_vars.get("mission_0_completed") != Some(&"true".to_string())
                {
                    if state.story_vars.get("mission_0_first_husk_burned")
                        != Some(&"true".to_string())
                    {
                        "burn_morning_mite_husk_1".to_string()
                    } else {
                        "burn_morning_mite_husk_2".to_string()
                    }
                } else {
                    format!("burn_{archetype}_husk:{item_id}")
                };

                options.push(PanelOption {
                    id: format!("reclamation_furnace:{interaction_id}"),
                    title,
                    command: format!("{verb} reclamation_furnace:{interaction_id}"),
                    menu_text: String::new(),
                    group: None,
                });
            }
        }

        options
    }

    /// Non-player, non-defeated actors currently present in the given room.
    fn room_actors_panel_options(&self, state: &WorldState) -> Vec<PanelOption> {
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
    fn ranged_targets_panel_options(&self, state: &WorldState) -> Vec<PanelOption> {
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
                // Soma can only snipe targets that show up on the current minimap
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
    fn in_room_actor_ids<'a>(
        &'a self,
        state: &'a WorldState,
    ) -> impl Iterator<Item = (&'a crate::content::types::ActorDefinition, &'a str)> {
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

    fn room_exit_panel_options(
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

    fn current_room_feature_panel_options(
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
                let alias = feature
                    .aliases
                    .first()
                    .map(|a| a.as_str())
                    .unwrap_or(&feature.label);
                PanelOption {
                    id: format!("feature:{}", feature.id),
                    title: feature.label.clone(),
                    command: format!("x {alias}"),
                    menu_text: String::new(),
                    group: None,
                }
            })
            .collect()
    }

    fn inventory_panel_options(&self, state: &WorldState) -> Vec<PanelOption> {
        let mut items: Vec<(String, u32)> = state
            .inventory
            .player_inventory
            .iter()
            .filter(|(_, count)| **count > 0)
            .map(|(item_id, count)| (item_id.clone(), *count))
            .collect();
        items.sort_by(|a, b| a.0.cmp(&b.0));
        items
            .into_iter()
            .map(|(item_id, count)| {
                let base_title = self
                    .content
                    .item(&item_id)
                    .map(|item| item.label.clone())
                    .unwrap_or_else(|| item_id.clone());
                let title = if count > 1 {
                    format!("{base_title} ×{count}")
                } else {
                    base_title
                };
                PanelOption {
                    id: item_id.clone(),
                    title,
                    command: format!("drop {item_id}"),
                    menu_text: String::new(),
                    group: None,
                }
            })
            .collect()
    }

    /// The full list of interactable objects in the current room: the room
    /// itself, its features, present actors, and loose/owned items. Used by
    /// the "look" composite panel shown in `UiSnapshot.look_options`.
    pub fn room_interactable_options(&self) -> Result<Vec<PanelOption>, Box<dyn Error>> {
        let state = self
            .state
            .lock()
            .map_err(|_| "failed to lock runtime state for interactable options")?;
        let current_room_id = &state.current_room_id;
        let Some(room) = self.content.room(current_room_id) else {
            return Ok(Vec::new());
        };
        let mut options = Vec::new();
        options.push(PanelOption {
            id: "__room__".to_string(),
            title: room.title.clone(),
            command: "look".to_string(),
            menu_text: String::new(),
            group: None,
        });
        for feature in &room.features {
            if state
                .feature_state(&self.content, current_room_id, &feature.id)
                .as_deref()
                == Some("absent")
            {
                continue;
            }
            let alias = feature
                .aliases
                .first()
                .map(|a| a.as_str())
                .unwrap_or(&feature.label);
            options.push(PanelOption {
                id: format!("feature:{}", feature.id),
                title: feature.label.clone(),
                command: format!("x {alias}"),
                menu_text: String::new(),
                group: None,
            });
        }
        for (actor, _) in self.in_room_actor_ids(&state) {
            let actor_name = display_actor_name(&state, actor);
            options.push(PanelOption {
                id: format!("actor:{}", actor.id),
                title: actor_name,
                command: format!("look at {}", actor.id),
                menu_text: String::new(),
                group: None,
            });
        }
        let mut present_item_ids: std::collections::BTreeSet<String> =
            state.inventory.player_inventory.keys().cloned().collect();
        for (item_id, count) in state.loose_room_items(current_room_id) {
            if count > 0 {
                present_item_ids.insert(item_id);
            }
        }
        for item_id in &present_item_ids {
            let _ = self.content.item(item_id);
        }

        for item in self.content.all_items() {
            if self
                .content
                .room_consumables(current_room_id)
                .into_iter()
                .any(|candidate| {
                    candidate.consumable.id == item.id
                        && state.feature_item_count(
                            current_room_id,
                            &candidate.feature.id,
                            &candidate.consumable.id,
                        ) > 0
                })
            {
                continue;
            }
            if state.has_item(&item.id)
                || state.has_item_in_storage(
                    &item.id,
                    crate::content::types::ItemStorageTarget::CurrentRoom,
                    current_room_id,
                )
            {
                options.push(PanelOption {
                    id: format!("item:{}", item.id),
                    title: item.label.clone(),
                    command: format!("look at {}", item.id),
                    menu_text: String::new(),
                    group: None,
                });
            }
        }
        Ok(options)
    }

    fn follow_actor_panel_options(&self, state: &WorldState) -> Vec<PanelOption> {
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

    fn teleport_anchors_panel_options(&self, state: &WorldState) -> Vec<PanelOption> {
        let mut options = Vec::new();
        for anchor in &self.content.teleports.permanent_anchors {
            if !self.content.teleport_anchor_is_armed(state, anchor) {
                continue;
            }
            options.push(PanelOption {
                id: anchor.room_id.clone(),
                title: anchor.title.clone(),
                command: format!("teleport {}", anchor.room_id),
                menu_text: "permanent".to_string(),
                group: None,
            });
        }
        for room_id in &state.chalk_anchors {
            let room_title = self
                .content
                .room(room_id)
                .map(|r| r.title.as_str())
                .unwrap_or(room_id);
            options.push(PanelOption {
                id: room_id.clone(),
                title: room_title.to_string(),
                command: format!("teleport {room_id}"),
                menu_text: "ephemeral".to_string(),
                group: None,
            });
        }
        options
    }

    /// Builds the follow-actor option list: a "nobody" sentinel plus every
    /// non-player actor (annotated with its current room).
    pub fn follow_actor_options(&self) -> Result<Vec<PanelOption>, Box<dyn Error>> {
        let state = self
            .state
            .lock()
            .map_err(|_| "failed to lock runtime state for follow options")?;
        Ok(self.follow_actor_panel_options(&state))
    }
}

fn sort_panel_options(options: &mut [PanelOption]) {
    options.sort_by(|left, right| {
        left.title
            .to_ascii_lowercase()
            .cmp(&right.title.to_ascii_lowercase())
            .then_with(|| left.id.cmp(&right.id))
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn move_panel_options_are_sorted_by_title_then_id() {
        let mut options = vec![
            panel_option("west", "West"),
            panel_option("north-b", "North"),
            panel_option("east", "east"),
            panel_option("north-a", "North"),
        ];

        sort_panel_options(&mut options);

        assert_eq!(
            options
                .into_iter()
                .map(|option| option.id)
                .collect::<Vec<_>>(),
            vec!["east", "north-a", "north-b", "west"]
        );
    }

    fn panel_option(id: &str, title: &str) -> PanelOption {
        PanelOption {
            id: id.to_string(),
            title: title.to_string(),
            command: id.to_string(),
            menu_text: title.to_string(),
            group: None,
        }
    }
}
