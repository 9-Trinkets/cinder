use super::super::PanelOptionData;
use cinder_core::content::types::{CommandEffect, ContentPack};
use cinder_core::engine::state::WorldState;
use cinder_core::engine::turn_policies::action_is_available;
use std::collections::BTreeMap;

pub(crate) fn build_skills_panel(
    content: &ContentPack,
    state: &WorldState,
    panels: &BTreeMap<String, Vec<PanelOptionData>>,
) -> Vec<PanelOptionData> {
    let mut options = Vec::new();
    for action in &content.actions {
        if !action.player_enabled
            || !action_is_available(content, state, action, &state.current_room_id)
        {
            continue;
        }
        if !action.skill_id.is_empty() {
            let Some(panel_key) = action.ui.panel_key(&action.id) else {
                continue;
            };
            let Some(targets) = panels.get(panel_key).filter(|targets| !targets.is_empty()) else {
                continue;
            };
            let direct_target = match targets.as_slice() {
                [target] if action.has_effect(CommandEffect::AttackTarget) && !target.disabled => {
                    target.command.as_ref()
                }
                _ => None,
            };
            let title = content
                .skill(&action.skill_id)
                .map(|skill| skill.label.clone())
                .unwrap_or_else(|| action.label.clone());
            options.push((
                action.ui.order,
                PanelOptionData {
                    id: action.id.clone(),
                    title,
                    subtitle: None,
                    command: direct_target.cloned(),
                    disabled: false,
                    selected: false,
                    group: None,
                    panel: direct_target.is_none().then(|| panel_key.to_string()),
                    prefill: None,
                    count: None,
                },
            ));
        } else if action.has_effect(CommandEffect::CastSkill)
            && let Some(panel_key) = action.ui.panel_key(&action.id)
            && let Some(castable) = panels.get(panel_key)
        {
            options.extend(
                castable
                    .iter()
                    .cloned()
                    .enumerate()
                    .map(|(index, option)| (action.ui.order + index, option)),
            );
        }
    }
    options.sort_by_key(|(order, option)| (*order, option.title.to_ascii_lowercase()));
    options.into_iter().map(|(_, option)| option).collect()
}
