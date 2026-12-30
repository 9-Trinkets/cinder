//! Actor-oriented quest materialization: non-respawning vendetta quarries,
//! delivery recipients, and monster-drop attachments.

use super::materialize::normalize_element;
use super::materialize_npcs::{merge_npc_aliases, split_name_and_title};
use super::quests::GeneratedQuarryFlavor;
use super::quests_materialize::candidate_room_indices;
use super::tactics::ensure_solvable_resistance;
use super::types::GeneratedFloor;
use crate::content::types::{ActorDefinition, ContentPack, DropSpec};
use std::collections::BTreeMap;

pub(super) fn bind_or_spawn_delivery_recipient(
    floor: &mut GeneratedFloor,
    quest_id: &str,
    recipient_name: &str,
    recipient_role_hint: &str,
    content: &ContentPack,
) -> String {
    let (parsed_name, parsed_title) = split_name_and_title(recipient_name, None);
    let raw_target = recipient_name.trim();
    if let Some(existing) = floor.actors.iter().find(|actor| {
        !actor.attackable
            && !content.is_player_actor(&actor.id)
            && (actor.name.eq_ignore_ascii_case(raw_target)
                || actor.name.eq_ignore_ascii_case(&parsed_name)
                || actor
                    .aliases
                    .iter()
                    .any(|alias| alias.eq_ignore_ascii_case(raw_target)))
    }) {
        return existing.id.clone();
    }
    if let Some(existing) = floor
        .actors
        .iter()
        .find(|actor| !actor.attackable && !content.is_player_actor(&actor.id))
    {
        return existing.id.clone();
    }
    let room_id = floor
        .rooms
        .iter()
        .find(|r| r.safe && r.id != floor.entrance_room_id)
        .or_else(|| {
            floor
                .rooms
                .iter()
                .find(|r| r.id != floor.entrance_room_id && r.id != floor.guardian_room_id)
        })
        .map(|r| r.id.clone())
        .unwrap_or_else(|| floor.entrance_room_id.clone());
    let actor_id = format!("npc_delivery_{quest_id}");
    let aliases = merge_npc_aliases(None, &parsed_name, parsed_title.as_deref());
    let mut actor = ActorDefinition {
        id: actor_id.clone(),
        name: parsed_name,
        title: parsed_title,
        room_id,
        level: floor.floor_number.max(1),
        aliases,
        tags: vec!["npc".to_string(), format!("floor_{}", floor.floor_number)],
        inspect_text: format!(
            "{recipient_name}, {recipient_role_hint}, resting briefly beside a shaded lantern."
        ),
        attackable: false,
        initial_hostile: false,
        ..Default::default()
    };
    content.apply_actor_profiles(&mut actor);
    floor.actors.push(actor);
    actor_id
}

#[allow(clippy::too_many_arguments)]
pub(super) fn spawn_vendetta_quarry(
    floor: &mut GeneratedFloor,
    quarry_actor_id: &str,
    quarry_name: &str,
    quarry_inspect: &str,
    trophy_item_id: &str,
    flavor: Option<&GeneratedQuarryFlavor>,
    unlocked_damage_kinds: &[String],
    content: &ContentPack,
) {
    if floor.actors.iter().any(|a| a.id == quarry_actor_id) {
        return;
    }
    let candidates = candidate_room_indices(floor);
    let Some(&room_idx) = candidates
        .iter()
        .find(|&&idx| !floor.rooms[idx].safe)
        .or_else(|| candidates.first())
    else {
        return;
    };
    let room_id = floor.rooms[room_idx].id.clone();
    let f = floor.floor_number as i32;
    let profile = flavor
        .map(|fl| fl.profile_id.trim())
        .and_then(|id| content.actor_profile(id))
        .filter(|p| p.combat.is_some())
        .or_else(|| content.default_combat_actor_profile());

    let inspect_text = flavor
        .map(|fl| fl.inspect_text.trim())
        .filter(|s| !s.is_empty())
        .unwrap_or(quarry_inspect)
        .to_string();

    let mut resistances = BTreeMap::new();
    let weak = flavor
        .map(|fl| normalize_element(&fl.weakness))
        .unwrap_or("fire");
    resistances.insert(weak.to_string(), -(4 + f));
    if let Some(res) = ensure_solvable_resistance(
        weak,
        flavor.and_then(|fl| fl.resistance.as_deref().map(normalize_element)),
        unlocked_damage_kinds,
    ) {
        resistances.insert(res, 3 + f);
    }

    let mut drops = BTreeMap::new();
    drops.insert(trophy_item_id.to_string(), DropSpec::Always(1));

    let mut actor = ActorDefinition {
        id: quarry_actor_id.to_string(),
        name: quarry_name.to_string(),
        room_id,
        level: floor.floor_number.max(1),
        profiles: profile.map(|p| vec![p.id.clone()]).unwrap_or_default(),
        tags: vec![
            format!("floor_{}", floor.floor_number),
            "quest_quarry".to_string(),
        ],
        inspect_text,
        attackable: true,
        initial_hostile: true,
        drops,
        resistances,
        attack_interval_minutes: None,
        ..Default::default()
    };
    content.apply_actor_profiles(&mut actor);
    let hp_stat = content.settings.combat.health_stat_id.as_str();
    if let Some(hp) = actor.initial_stats.get_mut(hp_stat) {
        *hp = hp.saturating_add((*hp / 4).max(4));
    }
    let atk_stat = content.settings.combat.attack_stat_id.as_str();
    if let Some(atk) = actor.initial_stats.get_mut(atk_stat) {
        *atk = atk.saturating_add(1);
    }
    actor.xp_drop = actor.xp_drop.saturating_add(15);
    floor.actors.push(actor);
}

pub(super) fn attach_monster_quest_drops(
    floor: &mut GeneratedFloor,
    item_id: &str,
    required_count: u32,
) {
    let monster_indices: Vec<usize> = floor
        .actors
        .iter()
        .enumerate()
        .filter(|(_, actor)| {
            actor.attackable
                && floor.guardian_actor_id.as_deref() != Some(actor.id.as_str())
                && !actor.tags.iter().any(|t| t == "quest_quarry")
        })
        .map(|(idx, _)| idx)
        .collect();
    if monster_indices.is_empty() {
        return;
    }
    for n in 0..required_count {
        let actor_idx = monster_indices[(n as usize) % monster_indices.len()];
        let entry = floor.actors[actor_idx]
            .drops
            .entry(item_id.to_string())
            .or_insert(DropSpec::Always(0));
        if let DropSpec::Always(count) = entry {
            *count = count.saturating_add(1);
        }
    }
}
