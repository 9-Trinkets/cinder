use crate::content::types::{ContentPack, ItemDefinition, ItemHazardDefinition, ItemStorageTarget};
use crate::engine::narrative::NarrativeLines;
use crate::engine::reducer::beat_advance::advance_objective_for_signal;
use crate::engine::reducer::perception::perceive_room;
use crate::engine::state::{WorldState, room_item_key};

/// Deploys a hazard item from player use: either activates a timed lingering
/// hazard in the room or places a triggered loose hazard item on the floor.
pub(crate) fn deploy_hazard_item(
    state: &mut WorldState,
    content: &ContentPack,
    item: &ItemDefinition,
    hazard: &ItemHazardDefinition,
    lines: &mut NarrativeLines,
) {
    let current_room_id = state.current_room_id.clone();
    let room_title = content
        .room(&current_room_id)
        .map(|r| r.title.as_str())
        .unwrap_or(&current_room_id);

    if let Some(arm_msg) = &hazard.arm_message {
        lines.narration(content.render_message_or_template(
            arm_msg,
            &[("item", &item.label), ("room_title", room_title)],
        ));
    }

    let hostiles_in_room = state.living_hostiles_in_room(content, &current_room_id);
    if let Some(linger) = hazard.linger_turns {
        let key = room_item_key(&current_room_id, &item.id);
        state.inventory.lingering_room_hazards.insert(key, linger);
        apply_hazard_damage(
            state,
            content,
            &hostiles_in_room,
            hazard.damage,
            &current_room_id,
            lines,
        );
    } else {
        state.add_item_to_storage(&item.id, ItemStorageTarget::CurrentRoom, &current_room_id);
        if !hostiles_in_room.is_empty() {
            trigger_room_defenses(state, content, None, &current_room_id, lines);
        }
    }

    lines.extend_lines(advance_objective_for_signal(
        state,
        content,
        &format!("item_used:{}", item.id),
    ));
    lines.extend_lines(advance_objective_for_signal(
        state,
        content,
        &format!("item_used_kind:{}", item.kind.as_str()),
    ));
}

pub(crate) fn trigger_room_defenses(
    state: &mut WorldState,
    content: &ContentPack,
    triggering_actor_id: Option<&str>,
    room_id: &str,
    lines: &mut NarrativeLines,
) {
    if let Some(actor_id) = triggering_actor_id
        && !state.is_hostile_actor(content, actor_id)
    {
        return;
    }
    trigger_loose_hazards(state, content, triggering_actor_id, room_id, lines);
    trigger_lingering_hazards(state, content, triggering_actor_id, room_id, lines);
}

/// Advances all active timed lingering room hazards by one turn, damaging
/// hostiles present in each room and expiring completed hazards.
pub(crate) fn tick_lingering_room_hazards(
    state: &mut WorldState,
    content: &ContentPack,
    lines: &mut NarrativeLines,
) {
    let entries: Vec<(String, u32)> = state
        .inventory
        .lingering_room_hazards
        .iter()
        .map(|(k, v)| (k.clone(), *v))
        .collect();
    if entries.is_empty() {
        return;
    }

    for (key, duration) in entries {
        let Some((room_id, item_id)) = key.split_once("::") else {
            state.inventory.lingering_room_hazards.remove(&key);
            continue;
        };
        let hazard = content.item(item_id).and_then(|item| item.hazard.as_ref());
        let perception = perceive_room(state, content, room_id);
        let hostiles = state.living_hostiles_in_room(content, room_id);

        if !hostiles.is_empty() {
            let count_str = hostiles.len().to_string();
            narrate_sightline_event(
                content,
                perception.is_current_room,
                perception.is_overlook,
                hazard.and_then(|h| h.linger_tick_message.as_deref()),
                hazard.and_then(|h| h.linger_tick_overlook_message.as_deref()),
                &[("room_title", perception.room_title), ("count", &count_str)],
                lines,
            );
            let damage = hazard
                .and_then(|h| h.linger_damage.or(Some(h.damage)))
                .unwrap_or(8);
            apply_hazard_damage(state, content, &hostiles, damage, room_id, lines);
        }

        if duration <= 1 {
            state.inventory.lingering_room_hazards.remove(&key);
            narrate_sightline_event(
                content,
                perception.is_current_room,
                perception.is_overlook,
                hazard.and_then(|h| h.linger_expire_message.as_deref()),
                hazard.and_then(|h| h.linger_expire_overlook_message.as_deref()),
                &[("room_title", perception.room_title)],
                lines,
            );
        } else {
            state
                .inventory
                .lingering_room_hazards
                .insert(key, duration - 1);
        }
    }
}

fn trigger_loose_hazards(
    state: &mut WorldState,
    content: &ContentPack,
    triggering_actor_id: Option<&str>,
    room_id: &str,
    lines: &mut NarrativeLines,
) {
    let loose_items: Vec<(String, u32)> = state.loose_room_items(room_id);
    for (item_id, count) in loose_items {
        if count == 0 {
            continue;
        }
        let Some(hazard) = content.item(&item_id).and_then(|i| i.hazard.as_ref()) else {
            continue;
        };
        trigger_loose_hazard(
            state,
            content,
            &item_id,
            hazard,
            triggering_actor_id,
            room_id,
            lines,
        );
    }
}

fn trigger_loose_hazard(
    state: &mut WorldState,
    content: &ContentPack,
    item_id: &str,
    hazard: &ItemHazardDefinition,
    triggering_actor_id: Option<&str>,
    room_id: &str,
    lines: &mut NarrativeLines,
) {
    let targets = resolve_hazard_targets(state, content, hazard.aoe, triggering_actor_id, room_id);
    if targets.is_empty() {
        return;
    }

    let perception = perceive_room(state, content, room_id);
    narrate_hazard_activation(state, content, hazard, triggering_actor_id, room_id, lines);

    if hazard.aoe
        && targets.len() > 1
        && perception.has_sightline()
        && let Some(aoe_key) = &hazard.aoe_blast_message
    {
        lines.narration(content.render_message_or_template(
            aoe_key,
            &[
                ("count", &targets.len().to_string()),
                ("room_title", perception.room_title),
            ],
        ));
    }

    apply_hazard_damage(state, content, &targets, hazard.damage, room_id, lines);
    update_hazard_durability(state, content, item_id, hazard, room_id, lines);
}

fn resolve_hazard_targets(
    state: &WorldState,
    content: &ContentPack,
    is_aoe: bool,
    triggering_actor_id: Option<&str>,
    room_id: &str,
) -> Vec<String> {
    if is_aoe {
        state.living_hostiles_in_room(content, room_id)
    } else if let Some(actor_id) = triggering_actor_id {
        vec![actor_id.to_string()]
    } else {
        state.living_hostiles_in_room(content, room_id)
    }
}

fn narrate_hazard_activation(
    state: &WorldState,
    content: &ContentPack,
    hazard: &ItemHazardDefinition,
    triggering_actor_id: Option<&str>,
    room_id: &str,
    lines: &mut NarrativeLines,
) {
    let perception = perceive_room(state, content, room_id);
    let actor_name = triggering_actor_id
        .map(|id| super::super::combat::actor_display_name(state, content, id))
        .unwrap_or_default();
    let params = [
        ("actor_name", actor_name.as_str()),
        ("room_title", perception.room_title),
    ];

    let msg_key = if perception.is_current_room {
        if triggering_actor_id.is_some() {
            hazard.trigger_message.as_deref()
        } else {
            hazard
                .ambient_trigger_message
                .as_deref()
                .or(hazard.trigger_message.as_deref())
        }
    } else if perception.is_overlook && hazard.remote_watchtower_message.is_some() {
        hazard.remote_watchtower_message.as_deref()
    } else {
        hazard.remote_echo_message.as_deref()
    };

    if let Some(key) = msg_key {
        lines.narration(content.render_message_or_template(key, &params));
    }
}

fn narrate_sightline_event(
    content: &ContentPack,
    in_room: bool,
    in_overlook: bool,
    local_key: Option<&str>,
    overlook_key: Option<&str>,
    replacements: &[(&str, &str)],
    lines: &mut NarrativeLines,
) {
    let key = if in_room {
        local_key
    } else if in_overlook {
        overlook_key
    } else {
        None
    };
    if let Some(key) = key {
        lines.narration(content.render_message_or_template(key, replacements));
    }
}

fn apply_hazard_damage(
    state: &mut WorldState,
    content: &ContentPack,
    targets: &[String],
    damage: i32,
    room_id: &str,
    lines: &mut NarrativeLines,
) {
    let health_stat = &content.settings.combat.health_stat_id;
    for target_id in targets {
        let _ = state.adjust_actor_stat(content, target_id, health_stat, -damage);
        if state.actor_stat(target_id, health_stat) <= 0 {
            super::super::combat::defeat_actor(state, content, target_id, room_id, lines);
        }
    }
}

fn update_hazard_durability(
    state: &mut WorldState,
    content: &ContentPack,
    item_id: &str,
    hazard: &ItemHazardDefinition,
    room_id: &str,
    lines: &mut NarrativeLines,
) {
    if hazard.durability <= 1 {
        state.remove_item_from_storage(item_id, ItemStorageTarget::CurrentRoom, room_id);
        return;
    }

    let key = room_item_key(room_id, item_id);
    let remaining = state
        .inventory
        .room_item_charges
        .get(&key)
        .copied()
        .unwrap_or(hazard.durability);

    if remaining <= 1 {
        state.inventory.room_item_charges.remove(&key);
        state.remove_item_from_storage(item_id, ItemStorageTarget::CurrentRoom, room_id);
        let perception = perceive_room(state, content, room_id);
        if perception.has_sightline()
            && let Some(depleted_key) = &hazard.depleted_message
        {
            lines.narration(content.render_message_or_template(
                depleted_key,
                &[("room_title", perception.room_title)],
            ));
        }
    } else {
        state.inventory.room_item_charges.insert(key, remaining - 1);
    }
}

fn trigger_lingering_hazards(
    state: &mut WorldState,
    content: &ContentPack,
    triggering_actor_id: Option<&str>,
    room_id: &str,
    lines: &mut NarrativeLines,
) {
    let prefix = format!("{room_id}::");
    let active_item_ids: Vec<String> = state
        .inventory
        .lingering_room_hazards
        .iter()
        .filter(|(k, duration)| **duration > 0 && k.starts_with(&prefix))
        .map(|(k, _)| k[prefix.len()..].to_string())
        .collect();

    for item_id in active_item_ids {
        let Some(hazard) = content.item(&item_id).and_then(|i| i.hazard.as_ref()) else {
            continue;
        };
        let targets = resolve_hazard_targets(state, content, false, triggering_actor_id, room_id);
        if targets.is_empty() {
            continue;
        }
        for target_id in &targets {
            narrate_hazard_activation(state, content, hazard, Some(target_id), room_id, lines);
        }
        let damage = hazard.linger_damage.unwrap_or(hazard.damage);
        apply_hazard_damage(state, content, &targets, damage, room_id, lines);
    }
}
