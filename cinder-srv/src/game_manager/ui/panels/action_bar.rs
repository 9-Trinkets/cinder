use super::super::{
    ActionBarAction, PanelConfigData, PanelOptionData, PanelOptionGroups, PartyMember,
    droppable_inventory_items,
};
use super::overflow::item_panel_options;
use super::{
    build_equipment_panel_options, contextual_panel_config_data, msg, msg_fmt, title_case,
};
use cinder_core::content::types::{
    ActionSurface, ActionTone, ContentPack, PanelDataSource, PanelSelectAction,
};
use cinder_core::engine::state::WorldState;
use cinder_core::engine::turn_policies::{ActionStatus, action_status};

/// Builds the action bar actions along with options for the dynamic
/// `take` and `give` panels.
pub(crate) fn build_action_bar_items(
    content: &ContentPack,
    state: &WorldState,
    party: &[PartyMember],
) -> (
    Vec<ActionBarAction>,
    Vec<PanelOptionData>,
    Vec<PanelOptionData>,
) {
    let present_party: Vec<&PartyMember> = party.iter().filter(|m| m.in_room).collect();
    let panels = PanelOptionGroups {
        take: build_take_panel_options(content, state, &present_party),
        use_item: build_use_panel_options(content, state),
        give: build_give_panel_options(content, state, &present_party),
        drop: build_drop_panel_options(content, state),
        equipment: build_equipment_panel_options(content, state),
    };
    let mut action_bar_actions = build_standard_action_bar_actions(content, state, &panels);
    if let Some(party_action) = build_party_action(content, party) {
        action_bar_actions.push(party_action);
    }

    (action_bar_actions, panels.take, panels.give)
}

fn build_party_action(content: &ContentPack, party: &[PartyMember]) -> Option<ActionBarAction> {
    if party.is_empty() {
        return None;
    }
    let has_directives = content
        .settings
        .player_party()
        .is_some_and(|player_party| !player_party.directives().is_empty());
    if !has_directives {
        return None;
    }
    let (panel, panel_config) = if party.len() == 1 {
        (party[0].order_panel.clone(), None)
    } else {
        (
            "party".to_string(),
            Some(PanelConfigData {
                title: msg(content, "ui.party_orders_title", "Party Orders"),
                prompt: msg(
                    content,
                    "ui.party_orders_prompt",
                    "Choose a companion to issue orders to",
                ),
                data_source: PanelDataSource::ActorsInRoom,
                on_select: PanelSelectAction::ExecuteCommand,
                layout: None,
            }),
        )
    };
    Some(ActionBarAction {
        id: "party".to_string(),
        label: msg(content, "ui.party_action", "Party"),
        tone: ActionTone::Social,
        panel: Some(panel),
        panel_config,
        shortcut: None,
        cooldown_remaining: None,
        direct_command: None,
    })
}

fn build_standard_action_bar_actions(
    content: &ContentPack,
    state: &WorldState,
    panels: &PanelOptionGroups,
) -> Vec<ActionBarAction> {
    let mut actions: Vec<(usize, ActionBarAction)> = content
        .actions
        .iter()
        .filter_map(|a| {
            if !a.ui.has_surface(ActionSurface::Bar) {
                return None;
            }
            if let Some(options) = item_panel_options(&a.id, panels)
                && options.is_empty()
            {
                return None;
            }
            let cooldown_remaining = match action_status(content, state, a, &state.current_room_id)
            {
                ActionStatus::Available => None,
                ActionStatus::Cooldown { remaining_turns } => Some(remaining_turns),
                ActionStatus::Unavailable => return None,
            };
            Some((
                a.ui.order,
                ActionBarAction {
                    id: a.id.clone(),
                    label: a.label.clone(),
                    tone: a.ui.tone,
                    panel: a.ui.panel_key(&a.id).map(str::to_string),
                    panel_config: a
                        .ui
                        .panel_config
                        .as_ref()
                        .map(|config| contextual_panel_config_data(config, content, state)),
                    shortcut: a.ui.shortcut,
                    cooldown_remaining,
                    direct_command: None,
                },
            ))
        })
        .collect();
    actions.sort_by_key(|(order, a)| (a.shortcut.unwrap_or(u8::MAX), *order));
    actions.into_iter().map(|(_, a)| a).collect()
}

fn build_take_panel_options(
    content: &ContentPack,
    state: &WorldState,
    present_party: &[&PartyMember],
) -> Vec<PanelOptionData> {
    if !content.player_can_take_items() {
        return vec![];
    }

    let loose = takeable_loose_items(content, state);
    let has_companion_items = present_party
        .iter()
        .any(|m| !m.inventory.is_empty() || !m.equipped_items.is_empty());
    let ground_subtitle =
        has_companion_items.then(|| msg(content, "ui.on_the_ground", "On the ground"));

    let mut options = Vec::new();
    append_bulk_take_options(content, &loose, ground_subtitle.as_deref(), &mut options);
    append_ground_take_options(content, &loose, ground_subtitle.as_deref(), &mut options);
    append_feature_take_options(content, state, &mut options);
    append_companion_take_options(content, present_party, &mut options);
    options
}

fn append_bulk_take_options(
    content: &ContentPack,
    loose: &[(String, u32)],
    ground_subtitle: Option<&str>,
    options: &mut Vec<PanelOptionData>,
) {
    let total_loose_count: u32 = loose.iter().map(|(_, c)| *c).sum();
    if total_loose_count <= 1 {
        return;
    }

    let group_counts: Vec<(&cinder_core::content::types::BulkTakeGroupDefinition, u32)> = content
        .settings
        .bulk_take_groups
        .iter()
        .map(|group| {
            let count = loose
                .iter()
                .filter(|(id, _)| {
                    content
                        .item(id)
                        .is_some_and(|item| group.matches_item(item))
                })
                .map(|(_, c)| *c)
                .sum();
            (group, count)
        })
        .collect();

    let all_matching_group = group_counts
        .iter()
        .find(|(_, count)| *count == total_loose_count)
        .map(|(group, _)| *group);

    let take_all_label = match all_matching_group {
        Some(group) => group.label.clone(),
        None => "Take All".to_string(),
    };

    options.push(simple_panel_option(
        "take_all".to_string(),
        take_all_label,
        ground_subtitle.map(ToString::to_string),
        Some("take all".to_string()),
        Some(total_loose_count),
    ));

    for (group, group_count) in group_counts {
        if group_count > 0 && group_count < total_loose_count {
            options.push(simple_panel_option(
                format!("take_all_{}", group.id),
                group.label.clone(),
                ground_subtitle.map(ToString::to_string),
                Some(group.command.clone()),
                Some(group_count),
            ));
        }
    }
}

fn append_ground_take_options(
    content: &ContentPack,
    loose: &[(String, u32)],
    ground_subtitle: Option<&str>,
    options: &mut Vec<PanelOptionData>,
) {
    for (item_id, count) in loose {
        options.push(simple_panel_option(
            format!("ground:{item_id}"),
            title_case(content.item_label(item_id)),
            ground_subtitle.map(ToString::to_string),
            Some(format!("take {item_id}")),
            (*count > 1).then_some(*count),
        ));
    }
}

fn append_feature_take_options(
    content: &ContentPack,
    state: &WorldState,
    options: &mut Vec<PanelOptionData>,
) {
    // Items held by features of the room, such as books on a shelf
    for (feature_id, item_id, count) in
        state.takeable_feature_items(content, &state.current_room_id)
    {
        let feature_label = content
            .feature(&state.current_room_id, &feature_id)
            .map(|feature| title_case(&feature.label));
        options.push(simple_panel_option(
            format!("feature:{feature_id}:{item_id}"),
            title_case(content.item_label(&item_id)),
            feature_label,
            Some(format!("take {item_id}")),
            (count > 1).then_some(count),
        ));
    }
}

fn append_companion_take_options(
    content: &ContentPack,
    present_party: &[&PartyMember],
    options: &mut Vec<PanelOptionData>,
) {
    for member in present_party {
        for item in &member.inventory {
            let item_ref = item.id.as_deref().unwrap_or(&item.label);
            let subtitle = msg_fmt(
                content,
                "ui.from_actor",
                &format!("From {}", member.label),
                &[("actor", &member.label)],
            );
            options.push(simple_panel_option(
                format!("member_inv:{}:{item_ref}", member.id),
                title_case(&item.label),
                Some(subtitle),
                Some(format!("take {item_ref} from {}", member.id)),
                (item.count > 1).then_some(item.count),
            ));
        }
        for item in &member.equipped_items {
            let item_ref = item.id.as_deref().unwrap_or(&item.label);
            let subtitle = msg_fmt(
                content,
                "ui.from_actor_equipped",
                &format!("From {} · {}", member.label, item.slot),
                &[("actor", &member.label), ("slot", &item.slot)],
            );
            options.push(simple_panel_option(
                format!("member_equip:{}:{item_ref}", member.id),
                title_case(&item.label),
                Some(subtitle),
                Some(format!("take {item_ref} from {}", member.id)),
                None,
            ));
        }
    }
}

/// Step 1: list droppable items. If 1 companion exists, auto-gives to them.
/// If multiple companions exist, UI prompts for recipient in step 2.
fn build_give_panel_options(
    content: &ContentPack,
    state: &WorldState,
    present_party: &[&PartyMember],
) -> Vec<PanelOptionData> {
    if present_party.is_empty() {
        return vec![];
    }

    droppable_inventory_items(state)
        .into_iter()
        .map(|item_id| {
            let command = (present_party.len() == 1)
                .then(|| format!("give {item_id} to {}", present_party[0].id));
            let count = state.item_count(&item_id);
            simple_panel_option(
                item_id.clone(),
                title_case(content.item_label(&item_id)),
                None,
                command,
                (count > 1).then_some(count),
            )
        })
        .collect()
}

fn simple_panel_option(
    id: String,
    title: String,
    subtitle: Option<String>,
    command: Option<String>,
    count: Option<u32>,
) -> PanelOptionData {
    PanelOptionData {
        id,
        title,
        subtitle,
        command,
        disabled: false,
        selected: false,
        group: None,
        panel: None,
        prefill: None,
        count,
    }
}

#[cfg(test)]
pub(crate) fn build_action_bar_and_take(
    content: &ContentPack,
    state: &WorldState,
) -> (Vec<ActionBarAction>, Vec<PanelOptionData>) {
    let (actions, take, _) = build_action_bar_items(content, state, &[]);
    (actions, take)
}

pub(crate) fn takeable_loose_items(
    content: &ContentPack,
    state: &WorldState,
) -> Vec<(String, u32)> {
    state
        .loose_room_items(&state.current_room_id)
        .into_iter()
        .filter(|(item_id, _)| content.item(item_id).is_none_or(|item| item.is_takeable()))
        .collect()
}

/// Option rows for the generic `drop <item>` overflow action.
pub(crate) fn build_drop_panel_options(
    content: &ContentPack,
    state: &WorldState,
) -> Vec<PanelOptionData> {
    if !content.player_can_drop_items() {
        return vec![];
    }
    droppable_inventory_items(state)
        .into_iter()
        .map(|item_id| {
            let count = state.item_count(&item_id);
            simple_panel_option(
                item_id.clone(),
                title_case(content.item_label(&item_id)),
                None,
                Some(format!("drop {item_id}")),
                (count > 1).then_some(count),
            )
        })
        .collect()
}

/// Option rows for the generic `use <item>` overflow action.
pub(crate) fn build_use_panel_options(
    content: &ContentPack,
    state: &WorldState,
) -> Vec<PanelOptionData> {
    super::super::usable_inventory_items(content, state)
        .into_iter()
        .map(|item_id| {
            let label = content.item_label(&item_id);
            let item = content.item(&item_id);
            let mut command = format!("use {item_id}");
            let (title, subtitle) = if let Some(item) = item
                && item.kind == cinder_core::content::types::ItemKind::Key
            {
                match cinder_core::engine::interactions::item_interactions(content, state, &item_id)
                    .into_iter()
                    .next()
                {
                    Some(interaction) => {
                        command = interaction.command;
                        (interaction.label, Some(title_case(label)))
                    }
                    None => (title_case(label), None),
                }
            } else if let Some(hazard) = item
                .and_then(|i| i.hazard.as_ref())
                .filter(|h| h.trigger == cinder_core::content::types::HazardTriggerMode::OnEnter)
            {
                let verb = hazard.verb.as_deref().unwrap_or("use");
                command = format!("{verb} {item_id}");
                let title = format!("{} {}", title_case(verb), title_case(label));
                let subtitle = hazard.ui_subtitle.clone();
                (title, subtitle)
            } else if let Some(use_label) = item.and_then(|i| i.use_label.as_ref()) {
                command = format!("use {item_id}");
                let subtitle = item.and_then(|i| i.use_subtitle.clone());
                (use_label.clone(), subtitle)
            } else if let Some(use_sub) = item.and_then(|i| i.use_subtitle.as_ref()) {
                command = format!("use {item_id}");
                (title_case(label), Some(use_sub.clone()))
            } else {
                (title_case(label), None)
            };

            let count = state.item_count(&item_id);
            let title = if count > 1 {
                msg_fmt(
                    content,
                    "ui.item_times",
                    &format!("{title} ×{count}"),
                    &[("title", &title), ("count", &count.to_string())],
                )
            } else {
                title
            };

            simple_panel_option(
                item_id.clone(),
                title,
                subtitle,
                Some(command),
                (count > 1).then_some(count),
            )
        })
        .collect()
}
