mod cast;
mod interactions;
mod items;
mod recycler;
mod room;

#[cfg(test)]
mod option_tests;

use super::super::{CinderRuntime, PanelOption};
use crate::content::types::PanelDataSource;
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
            PanelDataSource::CraftableItems
            | PanelDataSource::MovementOptions
            | PanelDataSource::Skills
            | PanelDataSource::ItemActions
            | PanelDataSource::Shop => Vec::new(),
            PanelDataSource::ActorInteractions => {
                self.interaction_panel_options(&state, true, false)
            }
            PanelDataSource::InteractionTargets => self.interaction_target_panel_options(&state),
            PanelDataSource::FeatureInteractions => {
                self.interaction_panel_options(&state, false, false)
            }
            PanelDataSource::MovementInteractions => {
                self.interaction_panel_options(&state, false, true)
            }
            PanelDataSource::FollowActors => self.follow_actor_panel_options(&state),
            PanelDataSource::TeleportAnchors => self.teleport_anchors_panel_options(&state),
            PanelDataSource::RangedTargets => self.ranged_targets_panel_options(&state),
            PanelDataSource::CastableSkills => self.castable_skills_panel_options(&state),
        };
        Ok(options)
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

pub(crate) fn sort_panel_options(options: &mut [PanelOption]) {
    options.sort_by(|left, right| {
        left.title
            .to_ascii_lowercase()
            .cmp(&right.title.to_ascii_lowercase())
            .then_with(|| left.id.cmp(&right.id))
    });
}
