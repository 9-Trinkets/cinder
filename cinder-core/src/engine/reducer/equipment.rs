use crate::content::types::{ActionDefinition, ContentPack, ItemDefinition};
use crate::engine::hooks::apply_narrating_world_hook_effects;
use crate::engine::narrative::NarrativeLines;
use crate::engine::state::WorldState;
use serde_json::json;
use std::collections::BTreeSet;

use super::combat::actor_display_name;
use super::handlers::push_rendered_key_text;

/// Equips one unit of the action's item. Multi-slot items (e.g. two-hand
/// weapons) occupy every declared slot; the previous occupants of all those
/// slots return to inventory, so a two-hander swapped for a pair frees both
/// hands and vice-versa. Bonuses remain derived from equipment.
pub(super) fn apply_equip(
    state: &mut WorldState,
    content: &ContentPack,
    item_id: &str,
    lines: &mut NarrativeLines,
) {
    let Some(item) = content.item(item_id) else {
        return;
    };
    if !item.is_equippable()
        || !state.has_item(item_id)
        || !item
            .occupied_slots()
            .iter()
            .all(|slot| content.settings.equipment_slots.contains(slot))
    {
        return;
    }
    render_item_equipment_text(state, content, item, "equipped", lines);
    if !state.remove_item(item_id) {
        return;
    }
    // Free every previously-equipped item that shares one of the new item's
    // slots, across all of that old item's slots. Swapping a two-hand weapon
    // for a one-hander returns the bow entirely instead of orphaning an
    // off-hand, and the reverse clears both hands.
    let item = content.item(item_id).expect("guard checked the item");
    let replaced: BTreeSet<String> = item
        .occupied_slots()
        .iter()
        .filter_map(|slot| state.inventory.equipment.get(slot).cloned())
        .filter(|old_item_id| old_item_id != item_id)
        .collect();
    let dangling_slots: Vec<String> = state
        .inventory
        .equipment
        .iter()
        .filter(|(_, occupant)| replaced.contains(*occupant))
        .map(|(slot, _)| slot.clone())
        .collect();
    for slot in dangling_slots {
        state.inventory.equipment.remove(&slot);
    }
    for slot in item.occupied_slots() {
        state
            .inventory
            .equipment
            .insert(slot.clone(), item_id.to_string());
    }
    for old_item_id in replaced {
        state.add_item(&old_item_id);
    }
    let player_id = content.settings.combat.player_actor_id.clone();
    state.clamp_resource_pools_to_effective_max(content, &player_id);
    if !item.equip_hook.is_empty() {
        if let Err(error) = apply_narrating_world_hook_effects(
            state,
            content,
            &item.equip_hook,
            json!({
                "actor_id": player_id,
                "actor_name": actor_display_name(state, content, &player_id),
                "item_id": item.id,
                "item_label": item.label,
            }),
            lines,
        ) {
            eprintln!("[cinder] hook warning ({}): {error}", item.equip_hook);
        }
    }
    if let Some(line) = render_equipment_message(content, state, "equipment.equipped", item) {
        push_rendered_key_text(lines, content, Some(state), "equipment.equipped", line);
    }
}

pub(super) fn apply_unequip(
    state: &mut WorldState,
    content: &ContentPack,
    item_id: &str,
    lines: &mut NarrativeLines,
) {
    let Some(item) = content.item(item_id) else {
        return;
    };
    if !state.item_is_equipped(item) {
        return;
    }
    render_item_equipment_text(state, content, item, "unequipped", lines);
    for slot in item.occupied_slots() {
        state.inventory.equipment.remove(slot);
    }
    state.add_item(item_id);
    let player_id = content.settings.combat.player_actor_id.clone();
    state.clamp_resource_pools_to_effective_max(content, &player_id);
    if let Some(line) = render_equipment_message(content, state, "equipment.unequipped", item) {
        push_rendered_key_text(lines, content, Some(state), "equipment.unequipped", line);
    }
}

fn render_item_equipment_text(
    game_state: &WorldState,
    content: &ContentPack,
    item: &ItemDefinition,
    phase: &str,
    lines: &mut NarrativeLines,
) {
    let key = format!("equipment.{}.{}", item.id, phase);
    let Some(template) = content.message(&key) else {
        return;
    };
    let actor_id = &content.settings.combat.player_actor_id;
    let actor_name = actor_display_name(game_state, content, actor_id);
    lines.narration(content.render_template(
        template,
        &[
            ("actor_name", actor_name.as_str()),
            ("item", item.label.as_str()),
        ],
    ));
}

/// Consumes one unit and lets the item's content-authored hook define its
/// effect.
pub(super) fn apply_use_item(
    state: &mut WorldState,
    content: &ContentPack,
    command: &ActionDefinition,
    lines: &mut NarrativeLines,
) {
    super::handlers::handle_player_used_item(state, content, &command.item_id, lines);
}

fn render_equipment_message(
    content: &ContentPack,
    state: &WorldState,
    key: &str,
    item: &ItemDefinition,
) -> Option<String> {
    let combat = &content.settings.combat;
    let mut bonuses = item
        .stat_bonuses
        .iter()
        .map(|(stat_id, delta)| {
            let total = if stat_id == "attack" {
                state.actor_combat_attack(content, &combat.player_actor_id)
            } else if stat_id == "defense" {
                state.actor_combat_defense(content, &combat.player_actor_id)
            } else if stat_id == &combat.health_stat_id || stat_id == "mp" {
                state.effective_actor_stat_maximum(content, &combat.player_actor_id, stat_id)
            } else {
                state.effective_actor_stat(content, &combat.player_actor_id, stat_id)
            };
            (stat_id.clone(), format!("{delta:+} ({total})"))
        })
        .collect::<Vec<_>>();
    bonuses.sort();
    let bonus_text = bonuses
        .iter()
        .map(|(stat_id, text)| format!("{} {text}", content.stat_label(stat_id)))
        .collect::<Vec<_>>()
        .join(", ");
    content.render_message(
        key,
        &[
            ("item", item.label.as_str()),
            ("bonuses", bonus_text.as_str()),
        ],
    )
}
