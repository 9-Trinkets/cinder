use super::super::PanelOptionData;
use cinder_core::content::types::{ActionTone, ContentPack, PanelDataSource};
use cinder_core::engine::runtime::CinderRuntime;
use cinder_core::engine::state::WorldState;
use cinder_core::engine::turn_policies::action_is_available;
use std::collections::BTreeMap;

pub(crate) fn build_movement_panel(
    runtime: &CinderRuntime,
    content: &ContentPack,
    state: &WorldState,
    panels: &BTreeMap<String, Vec<PanelOptionData>>,
) -> Result<Vec<PanelOptionData>, String> {
    let mut options = super::options::map_exit_panel_options(runtime)?;
    options.extend(
        runtime
            .panel_options(&PanelDataSource::MovementInteractions)
            .map_err(|error| error.to_string())?
            .into_iter()
            .map(PanelOptionData::from),
    );

    for action in &content.actions {
        if action.id == "move"
            || !action.player_enabled
            || !action.skill_id.is_empty()
            || action.ui.tone != ActionTone::Move
            || !action_is_available(content, state, action, &state.current_room_id)
        {
            continue;
        }
        let Some(panel) = action.ui.panel_key(&action.id) else {
            continue;
        };
        if panels.get(panel).is_none_or(Vec::is_empty) {
            continue;
        }
        options.push(PanelOptionData {
            id: action.id.clone(),
            title: action.label.clone(),
            subtitle: None,
            command: None,
            disabled: false,
            selected: false,
            group: None,
            panel: Some(panel.to_string()),
            prefill: None,
            count: None,
        });
    }
    Ok(options)
}
