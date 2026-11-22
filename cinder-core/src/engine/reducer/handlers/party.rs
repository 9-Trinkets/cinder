use crate::content::types::{ContentPack, ItemDefinition, PartyOrderKind};
use crate::engine::narrative::NarrativeLines;
use crate::engine::reducer::beat_advance::advance_objective_for_signal;
use crate::engine::state::WorldState;

use super::super::command_effects::actor_display_name;
use super::super::context::ReduceCtx;
use super::feedback::push_message;

pub(crate) fn handle_party_order_assigned(
    ctx: &mut ReduceCtx<'_>,
    actor_id: &str,
    order: PartyOrderKind,
) {
    let state = &mut *ctx.state;
    let content = ctx.content;
    let lines = &mut *ctx.lines;

    if matches!(
        crate::engine::orders::parse_order(&order),
        Some(crate::engine::orders::OrderKind::Dismiss)
    ) {
        let actor = actor_display_name(state, content, actor_id);
        let key = if state.dismiss_spawned_actor(actor_id) {
            "party.order_dismiss_assigned"
        } else {
            "party.order_dismiss_refused"
        };
        push_message(lines, content, key, &[("actor", actor.as_str())]);
        return;
    }

    let was_in_room = state.actor_is_in_room(content, actor_id, &state.current_room_id);
    if let Err(error) = state.assign_party_order(content, actor_id, order.clone()) {
        eprintln!("[cinder] party order error: {error}");
        return;
    }
    let actor = actor_display_name(state, content, actor_id);
    let player_room = state.current_room_id.clone();
    let parsed = crate::engine::orders::parse_order(&order);
    let (base_order, raw_target) = match &parsed {
        Some(crate::engine::orders::OrderKind::Deploy(target_room)) => {
            ("deploy", target_room.as_str())
        }
        Some(crate::engine::orders::OrderKind::Hold) => ("guard", ""),
        Some(crate::engine::orders::OrderKind::Follow) => ("follow", ""),
        Some(crate::engine::orders::OrderKind::Patrol) => ("patrol", ""),
        _ => (order.as_str(), ""),
    };
    let is_recall_order = matches!(
        parsed,
        Some(crate::engine::orders::OrderKind::Hold | crate::engine::orders::OrderKind::Follow)
    );
    let key = if !was_in_room && is_recall_order {
        state.mark_actor_room_visited(actor_id, &player_room);
        state
            .actors
            .actor_room_overrides
            .insert(actor_id.to_string(), player_room);
        let recall_key = format!("party.order_{base_order}_recalled");
        if content.message(&recall_key).is_some() {
            recall_key
        } else {
            format!("party.order_{base_order}_assigned")
        }
    } else {
        format!("party.order_{base_order}_assigned")
    };
    let target = content
        .room(raw_target)
        .map(|r| r.title.as_str())
        .unwrap_or(raw_target);
    push_message(
        lines,
        content,
        &key,
        &[("actor", actor.as_str()), ("target", target)],
    );
}

pub(crate) fn handle_player_followed_actor(ctx: &mut ReduceCtx<'_>, actor_id: Option<&str>) {
    let state = &mut *ctx.state;
    let content = ctx.content;
    let lines = &mut *ctx.lines;
    state.relations.followed_actor_id = actor_id.map(ToString::to_string);
    let feedback_text = match actor_id {
        Some(id) => {
            let actor_name = content
                .actor(id)
                .map(|a| crate::engine::state::display_actor_name(state, a))
                .unwrap_or_else(|| id.to_string());
            content
                .ui_text
                .follow_actor_transcript
                .replace("{title}", &actor_name)
        }
        None => content.ui_text.follow_actor_stop_transcript.clone(),
    };
    if !feedback_text.trim().is_empty() {
        lines.narration(feedback_text);
    }
}

fn remove_item_from_giver(
    state: &mut WorldState,
    content: &ContentPack,
    from_actor_id: &str,
    item_id: &str,
) -> bool {
    if content.is_player_actor(from_actor_id) {
        return state.remove_item(item_id);
    }

    let is_equipped = state
        .inventory
        .actor_equipment
        .get(from_actor_id)
        .map(|eq| eq.values().any(|v| v == item_id))
        .unwrap_or(false);

    if is_equipped {
        if let Some(equip) = state.inventory.actor_equipment.get_mut(from_actor_id) {
            let slots_to_remove: Vec<String> = equip
                .iter()
                .filter(|(_, id)| *id == item_id)
                .map(|(slot, _)| slot.clone())
                .collect();
            for slot in slots_to_remove {
                equip.remove(&slot);
            }
        }
        true
    } else if state.actor_has_item(from_actor_id, item_id) {
        state.actor_remove_item(from_actor_id, item_id)
    } else {
        false
    }
}

fn auto_equip_item_to_actor(
    state: &mut WorldState,
    content: &ContentPack,
    to_actor_id: &str,
    item: &ItemDefinition,
    lines: &mut NarrativeLines,
) {
    let actor_equipment = state
        .inventory
        .actor_equipment
        .entry(to_actor_id.to_string())
        .or_default();
    let replaced: std::collections::BTreeSet<String> = item
        .occupied_slots()
        .iter()
        .filter_map(|slot| actor_equipment.get(slot).cloned())
        .filter(|old_id| old_id != &item.id)
        .collect();
    let dangling_slots: Vec<String> = actor_equipment
        .iter()
        .filter(|(_, occupant)| replaced.contains(*occupant))
        .map(|(slot, _)| slot.clone())
        .collect();
    for slot in dangling_slots {
        actor_equipment.remove(&slot);
    }
    for slot in item.occupied_slots() {
        actor_equipment.insert(slot.clone(), item.id.clone());
    }
    for old_item_id in replaced {
        state.actor_add_item(to_actor_id, &old_item_id);
    }

    let to_name = actor_display_name(state, content, to_actor_id);
    if !item.equip_hook.is_empty()
        && let Err(error) = crate::engine::hooks::apply_narrating_world_hook_effects(
            state,
            content,
            &item.equip_hook,
            serde_json::json!({
                "actor_id": to_actor_id,
                "actor_name": to_name,
                "item_id": item.id,
                "item_label": item.label,
            }),
            lines,
        )
    {
        eprintln!("[cinder] hook warning ({}): {error}", item.equip_hook);
    }
}

fn try_apply_consumable_to_npc(
    state: &mut WorldState,
    content: &ContentPack,
    to_actor_id: &str,
    item: &ItemDefinition,
    lines: &mut NarrativeLines,
) -> bool {
    let is_consumable = !item.use_hook.is_empty()
        && (item.kind == crate::content::types::ItemKind::Potion
            || item.consumable.is_some()
            || item
                .tags
                .iter()
                .any(|t| t == "consumable" || t == "repair" || t == "heal"));

    if !is_consumable {
        return false;
    }

    let to_name = actor_display_name(state, content, to_actor_id);
    if let Err(error) = crate::engine::hooks::apply_narrating_world_hook_effects(
        state,
        content,
        &item.use_hook,
        serde_json::json!({
            "actor_id": to_actor_id,
            "actor_name": to_name,
            "item_id": item.id,
            "item_label": item.label,
        }),
        lines,
    ) {
        eprintln!("[cinder] hook warning ({}): {error}", item.use_hook);
    }
    let given_key = format!("item.{}.given", item.id);
    let given_msg = content
        .render_message(
            &given_key,
            &[("actor_name", &to_name), ("item", &item.label)],
        )
        .unwrap_or_else(|| format!("You apply the {} to {to_name}.", item.label));
    lines.narration(given_msg);
    true
}

enum TransferDisposition {
    AppliedConsumable,
    AutoEquipped,
    AddedToInventory,
}

fn add_item_to_recipient(
    state: &mut WorldState,
    content: &ContentPack,
    to_actor_id: &str,
    item: &ItemDefinition,
    lines: &mut NarrativeLines,
) -> TransferDisposition {
    if content.is_player_actor(to_actor_id) {
        state.add_item(&item.id);
        return TransferDisposition::AddedToInventory;
    }

    let is_equippable = item.is_equippable()
        && item
            .occupied_slots()
            .iter()
            .all(|slot| content.settings.equipment_slots.contains(slot));

    if is_equippable {
        auto_equip_item_to_actor(state, content, to_actor_id, item, lines);
        TransferDisposition::AutoEquipped
    } else if try_apply_consumable_to_npc(state, content, to_actor_id, item, lines) {
        TransferDisposition::AppliedConsumable
    } else {
        state.actor_add_item(to_actor_id, &item.id);
        TransferDisposition::AddedToInventory
    }
}

fn narrate_transfer(
    state: &WorldState,
    content: &ContentPack,
    from_actor_id: &str,
    to_actor_id: &str,
    initiator_actor_id: Option<&str>,
    item_label: &str,
    auto_equipped: bool,
    lines: &mut NarrativeLines,
) {
    if content.is_player_actor(from_actor_id) {
        let to_name = actor_display_name(state, content, to_actor_id);
        let give_msg = content
            .render_message(
                "party.give_success",
                &[("actor", &to_name), ("item", item_label)],
            )
            .unwrap_or_else(|| format!("You give the {item_label} to {to_name}."));
        lines.narration(give_msg);

        if auto_equipped {
            let equip_msg = content
                .render_message(
                    "party.give_auto_equipped",
                    &[("actor", &to_name), ("item", item_label)],
                )
                .unwrap_or_else(|| format!("{to_name} equips the {item_label}."));
            lines.narration(equip_msg);
        }
    } else if content.is_player_actor(to_actor_id) {
        let is_player_take = initiator_actor_id
            .map(|id| content.is_player_actor(id))
            .unwrap_or(false);
        let from_name = actor_display_name(state, content, from_actor_id);

        if is_player_take {
            let take_msg = content
                .render_message(
                    "party.take_success",
                    &[("actor", &from_name), ("item", item_label)],
                )
                .unwrap_or_else(|| format!("You take the {item_label} from {from_name}."));
            lines.narration(take_msg);
        } else {
            let gift_msg = content
                .render_message(
                    "party.npc_give_player",
                    &[("actor", &from_name), ("item", item_label)],
                )
                .unwrap_or_else(|| format!("{from_name} gives you the {item_label}."));
            lines.narration(gift_msg);
        }
    } else {
        let from_name = actor_display_name(state, content, from_actor_id);
        let to_name = actor_display_name(state, content, to_actor_id);
        let give_msg = content
            .render_message(
                "party.npc_give_npc",
                &[("from", &from_name), ("item", item_label), ("to", &to_name)],
            )
            .unwrap_or_else(|| format!("{from_name} gives the {item_label} to {to_name}."));
        lines.narration(give_msg);
        if auto_equipped {
            let equip_msg = content
                .render_message(
                    "party.give_auto_equipped",
                    &[("actor", &to_name), ("item", item_label)],
                )
                .unwrap_or_else(|| format!("{to_name} equips the {item_label}."));
            lines.narration(equip_msg);
        }
    }
}

fn record_item_transfer_signals(
    state: &mut WorldState,
    content: &ContentPack,
    item_id: &str,
    to_actor_id: &str,
    lines: &mut NarrativeLines,
) {
    lines.extend_lines(advance_objective_for_signal(
        state,
        content,
        &format!("item_transferred:{item_id}"),
    ));
    if content.is_player_actor(to_actor_id) {
        lines.extend_lines(advance_objective_for_signal(
            state,
            content,
            &format!("item_acquired:{item_id}"),
        ));
        lines.extend_lines(advance_objective_for_signal(
            state,
            content,
            "item_acquired",
        ));
    }
}

pub(crate) fn handle_item_transferred(
    state: &mut WorldState,
    content: &ContentPack,
    item_id: &str,
    from_actor_id: &str,
    to_actor_id: &str,
    initiator_actor_id: Option<&str>,
    lines: &mut NarrativeLines,
) {
    let Some(item) = content.item(item_id) else {
        return;
    };

    // 1. Remove from giver
    if !remove_item_from_giver(state, content, from_actor_id, item_id) {
        return;
    }

    // 2. Add to recipient
    let disposition = add_item_to_recipient(state, content, to_actor_id, item, lines);
    if matches!(disposition, TransferDisposition::AppliedConsumable) {
        return;
    }

    let auto_equipped = matches!(disposition, TransferDisposition::AutoEquipped);

    // 3. Narration
    narrate_transfer(
        state,
        content,
        from_actor_id,
        to_actor_id,
        initiator_actor_id,
        &item.label,
        auto_equipped,
        lines,
    );

    if auto_equipped {
        super::super::transformations::maybe_apply_transformations(
            state,
            content,
            to_actor_id,
            lines,
        );
    }

    // 4. Signals
    record_item_transfer_signals(state, content, item_id, to_actor_id, lines);
}
