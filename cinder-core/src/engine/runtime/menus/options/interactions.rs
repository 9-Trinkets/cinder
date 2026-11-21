use super::furnace::furnace_burn_options;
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

        let has_furnace = self
            .content
            .feature(&state.current_room_id, "reclamation_furnace")
            .is_some();
        if !actors && has_furnace {
            options.retain(|opt| !opt.id.starts_with("reclamation_furnace:burn_"));
            options.extend(furnace_burn_options(self, state, verb));
        }

        options
    }
}
