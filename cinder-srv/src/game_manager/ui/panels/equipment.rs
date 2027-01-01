use cinder_core::content::types::ContentPack;
use cinder_core::engine::state::WorldState;
use std::{cmp::Reverse, collections::BTreeSet};

use super::{PanelOptionData, msg_fmt, title_case};

/// Builds one bounded equipment picker from held and equipped items.
pub(crate) fn build_equipment_panel_options(
    content: &ContentPack,
    state: &WorldState,
) -> Vec<PanelOptionData> {
    let mut options = Vec::new();
    let equipped_ids: BTreeSet<&str> = state
        .inventory
        .equipment
        .values()
        .map(String::as_str)
        .collect();

    for item_id in &equipped_ids {
        let Some(item) = content.item(item_id) else {
            continue;
        };
        let option = PanelOptionData {
            id: format!("unequip:{item_id}"),
            title: title_case(&item.label),
            subtitle: Some(msg_fmt(
                content,
                "ui.unequip_slots",
                &format!("Unequip: {}", item.occupied_slots().join(" + ")),
                &[("slots", &item.occupied_slots().join(" + "))],
            )),
            command: Some(format!("unequip {item_id}")),
            disabled: false,
            selected: false,
            group: None,
            panel: None,
            prefill: None,
            count: None,
        };
        options.push((item.value.unwrap_or_default(), option));
    }

    for (item_id, count) in &state.inventory.player_inventory {
        let Some(item) = content.item(item_id) else {
            continue;
        };
        if *count == 0 || !item.is_equippable() || equipped_ids.contains(item_id.as_str()) {
            continue;
        }
        let replaced: BTreeSet<&str> = item
            .occupied_slots()
            .iter()
            .filter_map(|slot| state.inventory.equipment.get(slot).map(String::as_str))
            .collect();
        let replacement = if replaced.is_empty() {
            String::new()
        } else {
            let labels = replaced
                .iter()
                .map(|id| content.item_label(id).to_string())
                .collect::<Vec<_>>()
                .join(", ");
            msg_fmt(
                content,
                "ui.equip_replaces",
                &format!(" | replaces {labels}"),
                &[("labels", &labels)],
            )
        };
        let option = PanelOptionData {
            id: format!("equip:{item_id}"),
            title: title_case(&item.label),
            subtitle: Some(msg_fmt(
                content,
                "ui.equip_slots",
                &format!("Equip: {}{replacement}", item.occupied_slots().join(" + ")),
                &[
                    ("slots", &item.occupied_slots().join(" + ")),
                    ("replacement", &replacement),
                ],
            )),
            command: Some(format!("equip {item_id}")),
            disabled: false,
            selected: false,
            group: None,
            panel: None,
            prefill: None,
            count: (*count > 1).then_some(*count),
        };
        options.push((item.value.unwrap_or_default(), option));
    }

    options.sort_by_key(|(value, _)| Reverse(*value));
    options.into_iter().map(|(_, option)| option).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use cinder_core::content::types::ItemDefinition;
    use cinder_core::engine::test_fixtures::minimal_test_pack;

    #[test]
    fn equipment_panel_orders_held_and_equipped_gear_by_descending_value() {
        let mut content = minimal_test_pack();
        content
            .settings
            .equipment_slots
            .insert("weapon".to_string());
        for (id, value) in [("axe", Some(10)), ("dagger", None), ("sword", Some(90))] {
            content.items.push(ItemDefinition {
                id: id.to_string(),
                value,
                equip_slots: vec!["weapon".to_string()],
                ..ItemDefinition::default()
            });
        }
        let mut state = WorldState::new(&content);
        state
            .inventory
            .equipment
            .insert("weapon".to_string(), "axe".to_string());
        state.add_item("dagger");
        state.add_item("sword");

        let ids: Vec<_> = build_equipment_panel_options(&content, &state)
            .into_iter()
            .map(|option| option.id)
            .collect();
        assert_eq!(ids, ["equip:sword", "unequip:axe", "equip:dagger"]);
    }

    #[test]
    fn equipment_panel_lists_each_equipped_item_once_and_held_gear_separately() {
        let mut content = minimal_test_pack();
        content.settings.equipment_slots = ["weapon".to_string(), "off-hand".to_string()]
            .into_iter()
            .collect();
        content.items.extend([
            ItemDefinition {
                id: "greatsword".to_string(),
                label: "greatsword".to_string(),
                equip_slots: vec!["weapon".to_string(), "off-hand".to_string()],
                ..ItemDefinition::default()
            },
            ItemDefinition {
                id: "dagger".to_string(),
                label: "dagger".to_string(),
                equip_slots: vec!["weapon".to_string()],
                ..ItemDefinition::default()
            },
        ]);
        let mut state = WorldState::new(&content);
        state
            .inventory
            .equipment
            .insert("weapon".to_string(), "greatsword".to_string());
        state
            .inventory
            .equipment
            .insert("off-hand".to_string(), "greatsword".to_string());
        state.add_item("greatsword");
        state.add_item("dagger");

        let options = build_equipment_panel_options(&content, &state);
        assert_eq!(options.len(), 2);
        assert_eq!(options[0].id, "unequip:greatsword");
        assert_eq!(options[0].command.as_deref(), Some("unequip greatsword"));
        assert_eq!(options[1].id, "equip:dagger");
        assert_eq!(options[1].command.as_deref(), Some("equip dagger"));
        assert!(
            options[1]
                .subtitle
                .as_deref()
                .is_some_and(|subtitle| subtitle.contains("replaces greatsword"))
        );
    }
}
