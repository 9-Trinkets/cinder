use super::super::{ActionBarAction, PanelOptionData, PartyMember, droppable_inventory_items};
use super::{msg, msg_fmt, panel_config_data, title_case};
use cinder_core::content::types::ContentPack;
use cinder_core::engine::state::WorldState;
use cinder_core::engine::turn_policies::{ActionStatus, action_status};

/// Builds the action bar actions along with options for the dynamic
/// `take` and `give` panels.
///
/// - `take`: Surfaces when loose room items or companion items exist.
/// - `give`: Surfaces when companions are present and the player has inventory items.
pub(crate) fn build_action_bar_items(
    content: &ContentPack,
    state: &WorldState,
    party: &[PartyMember],
) -> (
    Vec<ActionBarAction>,
    Vec<PanelOptionData>,
    Vec<PanelOptionData>,
) {
    let mut action_bar_actions: Vec<ActionBarAction> = if !content.actions.is_empty() {
        content
            .actions
            .iter()
            .filter_map(|a| {
                // 'take' and 'give' are dynamically placed when applicable
                if a.id == "take" || a.id == "give" || !a.ui.bar {
                    return None;
                }
                let cooldown_remaining =
                    match action_status(content, state, a, &state.current_room_id) {
                        ActionStatus::Available => None,
                        ActionStatus::Cooldown { remaining_turns } => Some(remaining_turns),
                        ActionStatus::Unavailable => return None,
                    };
                Some(ActionBarAction {
                    id: a.id.clone(),
                    label: a.label.clone(),
                    panel: a.ui.panel.clone(),
                    panel_config: a.ui.panel_config.as_ref().map(panel_config_data),
                    shortcut: a.ui.shortcut,
                    cooldown_remaining,
                })
            })
            .collect()
    } else {
        vec![]
    };
    action_bar_actions.sort_by_key(|a| a.shortcut.unwrap_or(u8::MAX));

    let present_party: Vec<&PartyMember> = party.iter().filter(|m| m.in_room).collect();

    // 1. Take items: from ground and/or companion packs/equipment
    let take_panel_options = if !content.player_can_take_items() {
        vec![]
    } else {
        let loose = takeable_loose_items(content, state);
        let has_companion_items = present_party
            .iter()
            .any(|m| !m.inventory.is_empty() || !m.equipped_items.is_empty());

        let mut options = Vec::new();

        let total_loose_count: u32 = loose.iter().map(|(_, c)| *c).sum();
        let total_husk_count: u32 = loose
            .iter()
            .filter(|(id, _)| {
                id.contains("husk")
                    || content.item(id).is_some_and(|item| {
                        item.tags
                            .iter()
                            .any(|t| t.contains("husk") || t == "burnable")
                            || item.label.to_ascii_lowercase().contains("husk")
                    })
            })
            .map(|(_, c)| *c)
            .sum();

        if total_loose_count > 1 {
            let label = if total_husk_count == total_loose_count {
                format!("Take All Husks ({total_loose_count} husks)")
            } else {
                format!("Take All ({total_loose_count} items)")
            };
            options.push(PanelOptionData {
                id: "take_all".to_string(),
                title: label,
                subtitle: if has_companion_items {
                    Some(msg(content, "ui.on_the_ground", "On the ground"))
                } else {
                    None
                },
                command: Some("take all".to_string()),
                disabled: false,
                selected: false,
                group: None,
                panel: None,
                count: None,
            });

            if total_husk_count > 0 && total_husk_count < total_loose_count {
                options.push(PanelOptionData {
                    id: "take_all_husks".to_string(),
                    title: format!("Take All Husks ({total_husk_count} husks)"),
                    subtitle: if has_companion_items {
                        Some(msg(content, "ui.on_the_ground", "On the ground"))
                    } else {
                        None
                    },
                    command: Some("take all husks".to_string()),
                    disabled: false,
                    selected: false,
                    group: None,
                    panel: None,
                    count: None,
                });
            }
        }

        // Ground items
        for (item_id, count) in &loose {
            let title = title_case(content.item_label(item_id));
            let subtitle = if has_companion_items {
                Some(msg(content, "ui.on_the_ground", "On the ground"))
            } else {
                None
            };
            options.push(PanelOptionData {
                id: format!("ground:{item_id}"),
                title,
                subtitle,
                command: Some(format!("take {item_id}")),
                disabled: false,
                selected: false,
                group: None,
                panel: None,
                count: (*count > 1).then_some(*count),
            });
        }
        // Items held by features of the room, such as books on a shelf
        for (feature_id, item_id, count) in
            state.takeable_feature_items(content, &state.current_room_id)
        {
            let feature_label = content
                .feature(&state.current_room_id, &feature_id)
                .map(|feature| title_case(&feature.label));
            options.push(PanelOptionData {
                id: format!("feature:{feature_id}:{item_id}"),
                title: title_case(content.item_label(&item_id)),
                subtitle: feature_label,
                command: Some(format!("take {item_id}")),
                disabled: false,
                selected: false,
                group: None,
                panel: None,
                count: (count > 1).then_some(count),
            });
        }
        // Companion items
        for member in &present_party {
            for item in &member.inventory {
                let item_ref = item.id.as_deref().unwrap_or(&item.label);
                let count = item.count;
                options.push(PanelOptionData {
                    id: format!("member_inv:{}:{item_ref}", member.id),
                    title: title_case(&item.label),
                    subtitle: Some(msg_fmt(
                        content,
                        "ui.from_actor",
                        &format!("From {}", member.label),
                        &[("actor", &member.label)],
                    )),
                    command: Some(format!("take {item_ref} from {}", member.id)),
                    disabled: false,
                    selected: false,
                    group: None,
                    panel: None,
                    count: (count > 1).then_some(count),
                });
            }
            for item in &member.equipped_items {
                let item_ref = item.id.as_deref().unwrap_or(&item.label);
                options.push(PanelOptionData {
                    id: format!("member_equip:{}:{item_ref}", member.id),
                    title: title_case(&item.label),
                    subtitle: Some(msg_fmt(
                        content,
                        "ui.from_actor_equipped",
                        &format!("From {} ({})", member.label, item.slot),
                        &[("actor", &member.label), ("slot", &item.slot)],
                    )),
                    command: Some(format!("take {item_ref} from {}", member.id)),
                    disabled: false,
                    selected: false,
                    group: None,
                    panel: None,
                    count: None,
                });
            }
        }

        options
    };

    // 2. Give items: to party members
    // Step 1: list droppable items. If 1 companion exists, auto-gives to them.
    // If multiple companions exist, UI prompts for recipient in step 2.
    let give_panel_options = if present_party.is_empty() {
        vec![]
    } else {
        let droppable = droppable_inventory_items(state);
        if droppable.is_empty() {
            vec![]
        } else {
            let mut options = Vec::new();
            for item_id in &droppable {
                let command = if present_party.len() == 1 {
                    Some(format!("give {item_id} to {}", present_party[0].id))
                } else {
                    None
                };
                let count = state.item_count(item_id);
                options.push(PanelOptionData {
                    id: item_id.clone(),
                    title: title_case(content.item_label(item_id)),
                    subtitle: None,
                    command,
                    disabled: false,
                    selected: false,
                    group: None,
                    panel: None,
                    count: (count > 1).then_some(count),
                });
            }

            options
        }
    };

    (action_bar_actions, take_panel_options, give_panel_options)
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
            PanelOptionData {
                id: item_id.clone(),
                title: title_case(content.item_label(&item_id)),
                subtitle: None,
                command: Some(format!("drop {item_id}")),
                disabled: false,
                selected: false,
                group: None,
                panel: None,
                count: (count > 1).then_some(count),
            }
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
            } else if item_id.ends_with("-scroll") || label.ends_with("scroll") {
                (
                    msg_fmt(
                        content,
                        "ui.read_item",
                        &format!("Read {}", title_case(label)),
                        &[("item", &title_case(label))],
                    ),
                    None,
                )
            } else if item_id == "solar_spark_mine"
                || item.is_some_and(|i| i.tags.iter().any(|t| t == "mine" || t == "trap"))
            {
                command = format!("arm {item_id}");
                (
                    msg_fmt(
                        content,
                        "ui.arm_item",
                        &format!("Arm {}", title_case(label)),
                        &[("item", &title_case(label))],
                    ),
                    Some(msg(content, "ui.deploy_trap", "Deploy perimeter trap")),
                )
            } else if item_id == "barbed_wire_spool"
                || item.is_some_and(|i| i.tags.iter().any(|t| t == "wire"))
            {
                command = format!("deploy {item_id}");
                (
                    format!("Deploy {}", title_case(label)),
                    Some("String perimeter wire snare".to_string()),
                )
            } else if item_id == "sun_jar_incendiary"
                || item.is_some_and(|i| i.tags.iter().any(|t| t == "incendiary"))
            {
                command = format!("throw {item_id}");
                (
                    format!("Throw {}", title_case(label)),
                    Some("Ignite persistent fire patch".to_string()),
                )
            } else if item_id == "rifle_bolt_tuning_kit" {
                command = format!("use {item_id}");
                (
                    "Tune Sniper Rifle".to_string(),
                    Some("Reduce snipe cooldown to 1 turn (+3 ATK)".to_string()),
                )
            } else if item_id == "pip_spotter_relay" {
                command = format!("use {item_id}");
                (
                    "Install Pip Spotter Relay".to_string(),
                    Some("Spotter optical uplink (+3 ATK)".to_string()),
                )
            } else if item_id == "heavy_chamber_upgrade" {
                command = format!("use {item_id}");
                (
                    "Install Heavy Chamber".to_string(),
                    Some("Devastating breach overcharge (+5 ATK)".to_string()),
                )
            } else if item_id == "bot_repair_kit" {
                (
                    title_case(label),
                    Some(msg(content, "ui.repair_kit_sub", "Restore 25 HP")),
                )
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

            PanelOptionData {
                id: item_id.clone(),
                title,
                subtitle,
                command: Some(command),
                disabled: false,
                selected: false,
                group: None,
                panel: None,
                count: (count > 1).then_some(count),
            }
        })
        .collect()
}
