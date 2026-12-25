use super::recycler::{is_recycler_managed_interaction, recycler_panel_options};
use crate::content::types::{CommandEffect, PanelDataSource};
use crate::engine::runtime::{CinderRuntime, PanelOption};
use crate::engine::state::WorldState;

impl CinderRuntime {
    /// The interactions on offer from the room's actors or features.
    pub(crate) fn interaction_panel_options(
        &self,
        state: &WorldState,
        actors: bool,
    ) -> Vec<PanelOption> {
        let target_source = if actors {
            PanelDataSource::ActorInteractions
        } else {
            PanelDataSource::FeatureInteractions
        };
        let default_verb = if actors { "say" } else { "do" };
        let verb = self
            .content
            .actions
            .iter()
            .find(|action| {
                action.player_enabled
                    && action.has_effect(CommandEffect::UseInteraction)
                    && action
                        .ui
                        .panel_config
                        .as_ref()
                        .is_some_and(|cfg| cfg.data_source == target_source)
            })
            .and_then(|action| action.phrases.first().map(String::as_str))
            .unwrap_or(default_verb);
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

        if !actors {
            let recycler_features: Vec<_> = self
                .content
                .room(&state.current_room_id)
                .map(|r| r.features.iter().filter(|f| f.recycler.is_some()).collect())
                .unwrap_or_default();

            for feature in recycler_features {
                let feature_prefix = format!("{}:", feature.id);
                let recycler = feature.recycler.as_ref();
                options.retain(|opt| {
                    let Some(interaction_id) = opt.id.strip_prefix(&feature_prefix) else {
                        return true;
                    };
                    !is_recycler_managed_interaction(
                        &self.content,
                        feature,
                        recycler,
                        interaction_id,
                    )
                });
                options.extend(recycler_panel_options(self, state, feature, recycler, verb));
            }
        }

        options
    }
}
