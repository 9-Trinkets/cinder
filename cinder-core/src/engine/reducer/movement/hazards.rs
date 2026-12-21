use crate::content::types::{ContentPack, ItemHazardDefinition, ItemStorageTarget};
use crate::engine::narrative::NarrativeLines;
use crate::engine::state::{ActorStance, WorldState};

pub(crate) fn trigger_room_defenses(
    state: &mut WorldState,
    content: &ContentPack,
    triggering_actor_id: Option<&str>,
    room_id: &str,
    lines: &mut NarrativeLines,
) {
    if let Some(actor_id) = triggering_actor_id {
        if !is_hostile_actor(state, content, actor_id) {
            return;
        }
    }
    trigger_loose_hazards(state, content, triggering_actor_id, room_id, lines);
    trigger_lingering_hazards(state, content, triggering_actor_id, room_id, lines);
}

fn is_hostile_actor(state: &WorldState, content: &ContentPack, actor_id: &str) -> bool {
    state
        .actor(content, actor_id)
        .map(|a| a.tags.iter().any(|t| t == "enemy" || t == "alien"))
        .unwrap_or(false)
        || state.stance(actor_id) == ActorStance::Hostile
}

fn hostiles_in_room(state: &WorldState, content: &ContentPack, room_id: &str) -> Vec<String> {
    let health_stat = &content.settings.combat.health_stat_id;
    state
        .actors(content)
        .filter(|actor| {
            !state.actor_is_defeated(&actor.id, health_stat)
                && !state.actor_is_offstage(content, &actor.id)
                && state.actor_room_id(&actor.id, &actor.room_id) == room_id
                && (actor.tags.iter().any(|t| t == "enemy" || t == "alien")
                    || state.stance(&actor.id) == ActorStance::Hostile)
        })
        .map(|actor| actor.id.clone())
        .collect()
}

fn render_hazard_msg(content: &ContentPack, msg_or_key: &str, params: &[(&str, &str)]) -> String {
    if let Some(rendered) = content.render_message(msg_or_key, params) {
        rendered
    } else {
        let mut text = msg_or_key.to_string();
        for (k, v) in params {
            text = text.replace(&format!("{{{k}}}"), v);
        }
        text
    }
}

fn trigger_loose_hazards(
    state: &mut WorldState,
    content: &ContentPack,
    triggering_actor_id: Option<&str>,
    room_id: &str,
    lines: &mut NarrativeLines,
) {
    let loose_items: Vec<(String, u32)> = state
        .loose_room_items(room_id)
        .iter()
        .map(|(id, count)| (id.clone(), *count))
        .collect();

    for (item_id, count) in loose_items {
        if count == 0 {
            continue;
        }
        let Some(item_def) = content.item(&item_id) else {
            continue;
        };
        let Some(hazard) = &item_def.hazard else {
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

    narrate_hazard_activation(state, content, hazard, triggering_actor_id, room_id, lines);

    let room_title = content
        .room(room_id)
        .map(|r| r.title.as_str())
        .unwrap_or(room_id);

    if hazard.aoe
        && targets.len() > 1
        && (room_id == state.current_room_id || player_in_overlook_room(state, content))
    {
        if let Some(aoe_key) = &hazard.aoe_blast_message {
            let msg = render_hazard_msg(
                content,
                aoe_key,
                &[
                    ("count", &targets.len().to_string()),
                    ("room_title", room_title),
                ],
            );
            lines.narration(msg);
        }
    }

    apply_hazard_damage(state, content, &targets, hazard.damage, room_id, lines);
    update_hazard_durability(state, content, item_id, hazard, room_id, lines);
}

fn player_in_overlook_room(state: &WorldState, content: &ContentPack) -> bool {
    content
        .room(&state.current_room_id)
        .is_some_and(|room| room.overlook)
}

fn resolve_hazard_targets(
    state: &WorldState,
    content: &ContentPack,
    is_aoe: bool,
    triggering_actor_id: Option<&str>,
    room_id: &str,
) -> Vec<String> {
    if is_aoe {
        hostiles_in_room(state, content, room_id)
    } else if let Some(actor_id) = triggering_actor_id {
        vec![actor_id.to_string()]
    } else {
        hostiles_in_room(state, content, room_id)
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
    let room_title = content
        .room(room_id)
        .map(|r| r.title.as_str())
        .unwrap_or(room_id);
    let actor_name = triggering_actor_id
        .map(|id| super::super::combat::actor_display_name(state, content, id))
        .unwrap_or_default();

    if room_id == state.current_room_id {
        if triggering_actor_id.is_some() {
            if let Some(trigger_key) = &hazard.trigger_message {
                lines.narration(render_hazard_msg(
                    content,
                    trigger_key,
                    &[("actor_name", &actor_name), ("room_title", room_title)],
                ));
            }
        } else if let Some(ambient_key) = hazard
            .ambient_trigger_message
            .as_ref()
            .or(hazard.trigger_message.as_ref())
        {
            lines.narration(render_hazard_msg(
                content,
                ambient_key,
                &[("actor_name", &actor_name), ("room_title", room_title)],
            ));
        }
    } else if player_in_overlook_room(state, content) && hazard.remote_watchtower_message.is_some()
    {
        lines.narration(render_hazard_msg(
            content,
            hazard.remote_watchtower_message.as_deref().unwrap(),
            &[("actor_name", &actor_name), ("room_title", room_title)],
        ));
    } else if let Some(echo_key) = &hazard.remote_echo_message {
        lines.narration(render_hazard_msg(
            content,
            echo_key,
            &[("actor_name", &actor_name), ("room_title", room_title)],
        ));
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
        let remaining_hp = state.actor_stat(target_id, health_stat);
        if remaining_hp <= 0 {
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

    let hits_key = format!("hazard_hits_{room_id}_{item_id}");
    let legacy_hits_key = format!("wire_hits_{room_id}");
    let current_hits = state
        .story_vars
        .get(&hits_key)
        .or_else(|| state.story_vars.get(&legacy_hits_key))
        .and_then(|s| s.parse::<u32>().ok())
        .unwrap_or(0)
        + 1;

    if current_hits >= hazard.durability {
        state.story_vars.remove(&hits_key);
        state.story_vars.remove(&legacy_hits_key);
        state.remove_item_from_storage(item_id, ItemStorageTarget::CurrentRoom, room_id);
        if let Some(depleted_key) = &hazard.depleted_message {
            if room_id == state.current_room_id || player_in_overlook_room(state, content) {
                let room_title = content
                    .room(room_id)
                    .map(|r| r.title.as_str())
                    .unwrap_or(room_id);
                lines.narration(render_hazard_msg(
                    content,
                    depleted_key,
                    &[("room_title", room_title)],
                ));
            }
        }
    } else {
        state
            .story_vars
            .set_unchecked(&hits_key, &current_hits.to_string());
        if item_id == "barbed_wire_spool" {
            state
                .story_vars
                .set_unchecked(&legacy_hits_key, &current_hits.to_string());
        }
    }
}

fn trigger_lingering_hazards(
    state: &mut WorldState,
    content: &ContentPack,
    triggering_actor_id: Option<&str>,
    room_id: &str,
    lines: &mut NarrativeLines,
) {
    let fire_key = format!("fire_patch_{room_id}");
    let _duration: u32 = match state.story_vars.get(&fire_key).and_then(|s| s.parse().ok()) {
        Some(d) if d > 0 => d,
        _ => return,
    };

    let Some(hazard_item) = content
        .items
        .iter()
        .find(|i| i.hazard.as_ref().and_then(|h| h.linger_turns).is_some())
    else {
        return;
    };
    let Some(hazard) = &hazard_item.hazard else {
        return;
    };

    let targets = resolve_hazard_targets(state, content, false, triggering_actor_id, room_id);
    if targets.is_empty() {
        return;
    }

    for target_id in &targets {
        narrate_hazard_activation(state, content, hazard, Some(target_id), room_id, lines);
    }

    let damage = hazard.linger_damage.unwrap_or(hazard.damage);
    apply_hazard_damage(state, content, &targets, damage, room_id, lines);
}
