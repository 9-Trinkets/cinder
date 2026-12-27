use super::recycler::{is_recycler_managed_interaction, recycler_panel_options};
use crate::content::types::{CommandEffect, PanelDataSource};
use crate::engine::runtime::{CinderRuntime, PanelOption};
use crate::engine::state::{WorldState, display_actor_name};
use std::collections::BTreeSet;

impl CinderRuntime {
    fn interaction_verb(&self, source: PanelDataSource, fallback: &'static str) -> &str {
        self.content
            .actions
            .iter()
            .find(|action| {
                action.player_enabled
                    && action.has_effect(CommandEffect::UseInteraction)
                    && action
                        .ui
                        .panel_config
                        .as_ref()
                        .is_some_and(|cfg| cfg.data_source == source)
            })
            .or_else(|| {
                self.content.actions.iter().find(|action| {
                    action.player_enabled
                        && action.has_effect(CommandEffect::UseInteraction)
                        && action.ui.panel_config.as_ref().is_some_and(|cfg| {
                            cfg.data_source == PanelDataSource::InteractionTargets
                        })
                })
            })
            .and_then(|action| action.phrases.first().map(String::as_str))
            .unwrap_or(fallback)
    }

    /// The interactions on offer from the room's actors or features.
    pub(crate) fn interaction_panel_options(
        &self,
        state: &WorldState,
        actors: bool,
        movement_only: bool,
    ) -> Vec<PanelOption> {
        let target_source = if actors {
            PanelDataSource::ActorInteractions
        } else {
            PanelDataSource::FeatureInteractions
        };
        let default_verb = if actors { "say" } else { "do" };
        let verb = self.interaction_verb(target_source, default_verb);
        let mut options: Vec<PanelOption> =
            crate::engine::interactions::room_interactions(&self.content, state)
                .into_iter()
                .filter(|offered| {
                    offered.is_actor() == actors
                        && (actors || offered.interaction.moves_player() == movement_only)
                })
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

    pub(crate) fn interaction_target_panel_options(&self, state: &WorldState) -> Vec<PanelOption> {
        let mut options: Vec<PanelOption> = self
            .in_room_actor_ids(state)
            .map(|(actor, _)| {
                let title = display_actor_name(state, actor);
                PanelOption {
                    id: format!("actor:{}", actor.id),
                    title: title.clone(),
                    command: String::new(),
                    menu_text: title,
                    group: None,
                }
            })
            .collect();
        let mut seen_features = BTreeSet::new();
        options.extend(
            crate::engine::interactions::room_interactions(&self.content, state)
                .into_iter()
                .filter_map(|offered| {
                    if offered.is_actor()
                        || offered.interaction.moves_player()
                        || !seen_features.insert(offered.owner_id().to_string())
                    {
                        return None;
                    }
                    Some(PanelOption {
                        id: format!("feature:{}", offered.owner_id()),
                        title: offered.owner_label().to_string(),
                        command: String::new(),
                        menu_text: offered.owner_label().to_string(),
                        group: None,
                    })
                }),
        );
        super::sort_panel_options(&mut options);
        options
    }
}
