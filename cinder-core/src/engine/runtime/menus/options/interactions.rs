use super::recycler::recycler_panel_options;
use crate::engine::runtime::{CinderRuntime, PanelOption};
use crate::engine::state::WorldState;

impl CinderRuntime {
    /// The interactions on offer from the room's actors (`say`) or features (`do`).
    pub(crate) fn interaction_panel_options(
        &self,
        state: &WorldState,
        actors: bool,
    ) -> Vec<PanelOption> {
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

        if !actors {
            let recycler_feature = self.content.room(&state.current_room_id).and_then(|r| {
                r.features
                    .iter()
                    .find(|f| f.recycler.is_some() || f.id == "reclamation_furnace")
            });

            if let Some(feature) = recycler_feature {
                let burn_prefix = format!("{}:burn_", feature.id);
                let recycle_prefix = format!("{}:recycle", feature.id);
                options.retain(|opt| {
                    !opt.id.starts_with(&burn_prefix) && !opt.id.starts_with(&recycle_prefix)
                });
                options.extend(recycler_panel_options(
                    self,
                    state,
                    feature,
                    feature.recycler.as_ref(),
                    verb,
                ));
            }
        }

        options
    }
}
