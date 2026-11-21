use crate::engine::runtime::{CinderRuntime, PanelOption};
use crate::engine::state::{WorldState, display_actor_name};
use std::error::Error;

impl CinderRuntime {
    pub(crate) fn inventory_panel_options(&self, state: &WorldState) -> Vec<PanelOption> {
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
}
