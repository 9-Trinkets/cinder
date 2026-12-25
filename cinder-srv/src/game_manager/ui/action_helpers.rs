use super::types::{MenuOptionData, OverflowAction};
use cinder_core::content::types::{ContentPack, ItemKind};
use cinder_core::engine::interactions::item_interactions;
use cinder_core::engine::menus::menu_is_available;
use cinder_core::engine::runtime::PanelOption;
use cinder_core::engine::state::WorldState;

pub(crate) fn menu_option_data(options: Vec<PanelOption>) -> Vec<MenuOptionData> {
    options
        .into_iter()
        .map(|option| MenuOptionData {
            id: option.id,
            title: option.title,
            menu_text: option.menu_text,
        })
        .collect()
}

/// Ids of inventory items the player can currently drop (present in inventory).
/// Equipped items are stored in `state.inventory.equipment` and removed from `player_inventory`.
/// Items remaining in `player_inventory` with count > 0 are held and can be dropped or given.
pub(crate) fn droppable_inventory_items(state: &WorldState) -> Vec<String> {
    let mut ids: Vec<String> = state
        .inventory
        .player_inventory
        .iter()
        .filter(|(_, count)| **count > 0)
        .map(|(item_id, _)| item_id.clone())
        .collect();
    ids.sort();
    ids
}

/// Ids of inventory items the player can currently use:
/// - Held items with a `use_hook` (consumables, potions, scrolls)
/// - Held keys that an interaction on offer in the current room needs
pub(crate) fn usable_inventory_items(content: &ContentPack, state: &WorldState) -> Vec<String> {
    let mut ids: Vec<String> = state
        .inventory
        .player_inventory
        .iter()
        .filter(|(item_id, count)| {
            if **count == 0 {
                return false;
            }
            let Some(item) = content.item(item_id) else {
                return false;
            };
            if !item.use_hook.is_empty() {
                return true;
            }
            if item.kind == ItemKind::Key {
                return !item_interactions(content, state, item_id).is_empty();
            }
            false
        })
        .map(|(item_id, _)| item_id.clone())
        .collect();
    ids.sort();
    ids
}

pub(crate) fn append_stage_menu_overflow_actions(
    overflow_actions: &mut Vec<OverflowAction>,
    content: &ContentPack,
    active_stages: &[String],
    active_menu_id: Option<&str>,
    state: &WorldState,
) {
    for stage_id in active_stages {
        let Some(stage) = content
            .beats
            .stages
            .iter()
            .find(|stage| &stage.id == stage_id)
        else {
            continue;
        };
        let Some(menu) = content
            .menus
            .iter()
            .find(|menu| &menu.stage_id == stage_id && !menu.options.is_empty())
        else {
            continue;
        };
        // A menu whose actor is somewhere else waits until the player is back.
        if !menu_is_available(content, menu, state) {
            continue;
        }
        // An open menu is already shown as the docked choices; listing its
        // options here as well would show every choice twice.
        if active_menu_id == Some(menu.id.as_str()) {
            continue;
        }
        let waits_for_menu_selection = stage
            .advance_signals
            .iter()
            .any(|signal| signal.signal() == format!("menu_selected:{}", menu.id));
        if !waits_for_menu_selection {
            continue;
        }
        for option in &menu.options {
            if overflow_actions.iter().any(|action| action.id == option.id) {
                continue;
            }
            overflow_actions.push(OverflowAction {
                id: option.id.clone(),
                label: option.title.clone(),
                group: "support".to_string(),
                group_label: Some(content.ui_text.commands_group_support.clone()),
                usage: String::new(),
                panel: String::new(),
                panel_config: None,
            });
        }
    }
}
