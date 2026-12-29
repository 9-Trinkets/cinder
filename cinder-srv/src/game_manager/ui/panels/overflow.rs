use super::super::{
    OverflowAction, PanelConfigData, PanelOptionData, PanelOptionGroups, PartyMember, UiContext,
    append_stage_menu_overflow_actions,
};
use super::{contextual_panel_config_data, msg};
use cinder_core::content::types::{
    ActionDefinition, ActionSurface, ContentPack, PanelDataSource, PanelSelectAction,
};
use cinder_core::engine::state::WorldState;
use cinder_core::engine::turn_policies::action_is_available;

/// Display title for an overflow action button: the authored `label` (e.g.
/// "Read Worn Scroll").
pub(crate) fn overflow_action_title(action: &ActionDefinition) -> String {
    action.label.clone()
}

/// Returns the pre-built option slice for the 5 specialized item panels
/// (`take`, `use`, `give`, `drop`, `equipment`), or `None` for other actions.
pub(crate) fn item_panel_options<'a>(
    id: &str,
    panels: &'a PanelOptionGroups,
) -> Option<&'a [PanelOptionData]> {
    match id {
        "take" => Some(&panels.take),
        "use" => Some(&panels.use_item),
        "give" => Some(&panels.give),
        "drop" => Some(&panels.drop),
        "equipment" => Some(&panels.equipment),
        _ => None,
    }
}

fn localize_group(content: &ContentPack, group: &str) -> String {
    if !group.is_empty()
        && let Some(label) = content.render_message(&format!("help.group.{group}"), &[])
    {
        return label;
    }
    match group {
        "support" => content.ui_text.commands_group_support.clone(),
        "act" => content.ui_text.commands_group_act.clone(),
        "" | "other" => content.ui_text.commands_group_other.clone(),
        other => other.to_string(),
    }
}

/// Whether an action surfaces as an overflow button: driven purely by
/// `player_enabled`, `ActionSurface::Overflow`, not already shown on the bar,
/// and having available options/targets.
fn surfaces_in_overflow(
    action: &ActionDefinition,
    bar_ids: &[&str],
    content: &ContentPack,
    state: &WorldState,
    current_room_id: &str,
    panels: &PanelOptionGroups,
) -> bool {
    if !action.player_enabled
        || !action.ui.has_surface(ActionSurface::Overflow)
        || bar_ids.contains(&action.id.as_str())
    {
        return false;
    }
    if let Some(options) = item_panel_options(&action.id, panels) {
        return !options.is_empty();
    }
    action_is_available(content, state, action, current_room_id)
}

pub(crate) fn build_overflow_actions(
    ctx: &UiContext,
    bar_ids: &[&str],
    panels: &PanelOptionGroups,
    party: &[PartyMember],
) -> Result<Vec<OverflowAction>, String> {
    let (runtime, content, state) = (ctx.runtime, ctx.content, ctx.state);
    let current_room_id = if !state.current_room_id.is_empty() {
        state.current_room_id.clone()
    } else {
        runtime.current_room_id().unwrap_or_default()
    };

    let mut ordered: Vec<(usize, OverflowAction)> = content
        .actions
        .iter()
        .filter(|action| {
            surfaces_in_overflow(action, bar_ids, content, state, &current_room_id, panels)
        })
        .map(|action| {
            let group = action.group.clone();
            let group_label = Some(localize_group(content, &group));
            (
                action.ui.order,
                OverflowAction {
                    id: action.id.clone(),
                    label: overflow_action_title(action),
                    group,
                    group_label,
                    usage: action
                        .player_command
                        .as_ref()
                        .map(|player_command| player_command.usage.clone())
                        .unwrap_or_default(),
                    panel: action
                        .ui
                        .panel_key(&action.id)
                        .unwrap_or_default()
                        .to_string(),
                    panel_config: action
                        .ui
                        .panel_config
                        .as_ref()
                        .map(|config| contextual_panel_config_data(config, content, state)),
                },
            )
        })
        .collect();
    ordered.sort_by_key(|(order, _)| *order);
    let mut overflow_actions: Vec<OverflowAction> =
        ordered.into_iter().map(|(_, action)| action).collect();

    if let Some(party_action) = build_party_overflow_action(content, bar_ids, party) {
        overflow_actions.push(party_action);
    }

    if let Ok(active_stages) = runtime.active_stage_ids() {
        append_stage_menu_overflow_actions(
            &mut overflow_actions,
            content,
            &active_stages,
            state.active_menu_id.as_deref(),
            state,
        );
    }

    Ok(overflow_actions)
}

fn build_party_overflow_action(
    content: &ContentPack,
    bar_ids: &[&str],
    party: &[PartyMember],
) -> Option<OverflowAction> {
    if party.is_empty() || bar_ids.contains(&"party") {
        return None;
    }
    let has_directives = content
        .settings
        .player_party()
        .is_some_and(|player_party| !player_party.directives().is_empty());
    let has_room_items = party
        .iter()
        .any(|m| m.in_room && (!m.inventory.is_empty() || !m.equipped_items.is_empty()));
    if !has_directives && !has_room_items {
        return None;
    }
    Some(OverflowAction {
        id: "party".to_string(),
        label: msg(content, "ui.party_action", "Party"),
        group: "support".to_string(),
        group_label: Some(localize_group(content, "support")),
        usage: String::new(),
        panel: "party".to_string(),
        panel_config: Some(PanelConfigData {
            title: msg(content, "ui.party_orders_title", "Party"),
            prompt: msg(content, "ui.party_orders_prompt", "Choose a companion"),
            data_source: PanelDataSource::ActorsInRoom,
            on_select: PanelSelectAction::ExecuteCommand,
            layout: None,
        }),
    })
}
