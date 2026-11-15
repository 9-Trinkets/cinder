use cinder_core::content::types::ContentPack;
use cinder_core::engine::state::WorldState;
use std::collections::BTreeSet;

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
        options.push(PanelOptionData {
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
            count: None,
        });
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
        options.push(PanelOptionData {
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
            count: (*count > 1).then_some(*count),
        });
    }

    options
}
