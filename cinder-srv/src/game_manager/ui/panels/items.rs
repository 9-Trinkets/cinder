use super::super::PanelOptionData;
use super::{
    build_drop_panel_options, build_equipment_panel_options, build_use_panel_options, item_group,
    title_case,
};
use cinder_core::content::types::ContentPack;
use cinder_core::engine::state::{WorldState, display_actor_name};
use std::{cmp::Reverse, collections::BTreeMap};

/// Splits player inventory/gear actions into two separate panels:
/// - `items`: non-equipment items (`Consumables`, `Other`) with Use / Give / Drop subpanels
/// - `equipment`: equipment items (`Equipped`, `In Pack`) with Equip / Stow / Give / Drop subpanels
pub(crate) fn build_items_and_equipment_panels(
    content: &ContentPack,
    state: &WorldState,
    panels: &mut BTreeMap<String, Vec<PanelOptionData>>,
) -> (Vec<PanelOptionData>, Vec<PanelOptionData>) {
    let mut actions_by_item: BTreeMap<String, Vec<PanelOptionData>> = BTreeMap::new();

    if content
        .action("use")
        .is_some_and(|action| action.player_enabled)
    {
        for option in build_use_panel_options(content, state) {
            let item_id = option.id.clone();
            let item_title = title_case(content.item_label(&item_id));
            let title = if option.title.eq_ignore_ascii_case(&item_title)
                || option
                    .title
                    .strip_prefix(&item_title)
                    .is_some_and(|suffix| suffix.trim_start().starts_with('×'))
            {
                "Use".to_string()
            } else {
                option.title
            };
            append_unique_action(
                &mut actions_by_item,
                item_id,
                PanelOptionData {
                    title,
                    count: None,
                    ..option
                },
            );
        }
    }

    if content
        .action("equipment")
        .is_some_and(|action| action.player_enabled)
    {
        for option in build_equipment_panel_options(content, state) {
            let (verb, item_id) = option.id.split_once(':').unwrap_or(("", &option.id));
            let title = match verb {
                "equip" => "Equip",
                "unequip" => "Stow",
                _ => "Equipment",
            }
            .to_string();
            append_unique_action(
                &mut actions_by_item,
                item_id.to_string(),
                PanelOptionData { title, ..option },
            );
        }
    }

    append_give_actions(content, state, panels, &mut actions_by_item);

    if content
        .action("drop")
        .is_some_and(|action| action.player_enabled)
    {
        for option in build_drop_panel_options(content, state) {
            let item_id = option.id.clone();
            append_unique_action(
                &mut actions_by_item,
                item_id,
                PanelOptionData {
                    title: "Drop".to_string(),
                    count: None,
                    ..option
                },
            );
        }
    }

    let mut items = Vec::new();
    let mut equipment = Vec::new();
    for (item_id, options) in actions_by_item {
        let item = content.item(&item_id);
        let group_name = item_group(item);
        let equipped = state.has_item_equipped(&item_id);
        let count = state.item_count(&item_id);
        if group_name == "equipment" {
            let panel = format!("equipment-item:{item_id}");
            panels.insert(panel.clone(), options);
            let slot_subtitle = item
                .map(|def| def.occupied_slots().join(" + "))
                .filter(|slots| !slots.is_empty())
                .map(|slots| title_case(&slots));
            equipment.push(PanelOptionData {
                id: item_id.clone(),
                title: title_case(content.item_label(&item_id)),
                subtitle: slot_subtitle,
                command: None,
                disabled: false,
                selected: equipped,
                group: Some(if equipped { "equipped" } else { "carried" }.to_string()),
                panel: Some(panel),
                prefill: None,
                count: (count > 1).then_some(count),
            });
        } else {
            let panel = format!("items-item:{item_id}");
            panels.insert(panel.clone(), options);
            items.push(PanelOptionData {
                id: item_id.clone(),
                title: title_case(content.item_label(&item_id)),
                subtitle: None,
                command: None,
                disabled: false,
                selected: false,
                group: Some(group_name.to_string()),
                panel: Some(panel),
                prefill: None,
                count: (count > 1).then_some(count),
            });
        }
    }

    let by_value_descending = |option: &PanelOptionData| {
        (
            Reverse(
                content
                    .item(&option.id)
                    .and_then(|item| item.value)
                    .unwrap_or_default(),
            ),
            option.title.to_ascii_lowercase(),
        )
    };
    items.sort_by_key(by_value_descending);
    equipment.sort_by_key(by_value_descending);
    (items, equipment)
}

fn append_give_actions(
    content: &ContentPack,
    state: &WorldState,
    panels: &mut BTreeMap<String, Vec<PanelOptionData>>,
    actions_by_item: &mut BTreeMap<String, Vec<PanelOptionData>>,
) {
    if !content
        .action("give")
        .is_some_and(|action| action.player_enabled)
    {
        return;
    }
    let recipients: Vec<_> = state
        .actors(content)
        .filter(|actor| {
            !content.is_player_actor(&actor.id)
                && state.follows_player(&actor.id)
                && state.actor_is_in_room(content, &actor.id, &state.current_room_id)
        })
        .map(|actor| (actor.id.clone(), display_actor_name(state, actor)))
        .collect();
    if recipients.is_empty() {
        return;
    }
    for item_id in super::super::droppable_inventory_items(state) {
        let give_panel = format!("items-give:{item_id}");
        panels.insert(
            give_panel.clone(),
            recipients
                .iter()
                .map(|(actor_id, actor_name)| PanelOptionData {
                    id: actor_id.clone(),
                    title: actor_name.clone(),
                    subtitle: None,
                    command: Some(format!("give {item_id} to {actor_id}")),
                    disabled: false,
                    selected: false,
                    group: None,
                    panel: None,
                    prefill: None,
                    count: None,
                })
                .collect(),
        );
        append_unique_action(
            actions_by_item,
            item_id.clone(),
            PanelOptionData {
                id: format!("give:{item_id}"),
                title: "Give".to_string(),
                subtitle: None,
                command: None,
                disabled: false,
                selected: false,
                group: None,
                panel: Some(give_panel),
                prefill: None,
                count: None,
            },
        );
    }
}

fn append_unique_action(
    actions_by_item: &mut BTreeMap<String, Vec<PanelOptionData>>,
    item_id: String,
    action: PanelOptionData,
) {
    let actions = actions_by_item.entry(item_id).or_default();
    if !actions.iter().any(|existing| {
        existing.title == action.title
            && existing.command == action.command
            && existing.panel == action.panel
    }) {
        actions.push(action);
    }
}
