//! Deterministic materialization of quest objectives (flora nodes, monster drops,
//! searchable memento caches, and non-respawning vendetta quarries) onto generated
//! dungeon floors.

use super::materialize::normalize_element;
use super::quests::{
    GatherSource, GeneratedQuarryFlavor, GeneratedQuest, QuestObjective, QuestStatus,
    quest_item_definition,
};
use super::tactics::ensure_solvable_resistance;
use super::types::GeneratedFloor;
use crate::content::types::{
    ActorDefinition, Condition, ContentPack, DropSpec, FeatureDescription, Interaction,
    PackMessage, RoomFeatureDefinition, WorldEffect,
};
use crate::engine::narrative::NarrativeLineKind;
use std::collections::BTreeMap;

/// Injects flora nodes, monster drops, memento caches, or non-respawning elite
/// vendetta quarries into `floor` for every `Posted` or `Active` commission
/// targeting `floor.floor_number`.
pub fn materialize_floor_quests(
    floor: &mut GeneratedFloor,
    quests: &[GeneratedQuest],
    content: &ContentPack,
    quarry_flavors: &[GeneratedQuarryFlavor],
    unlocked_damage_kinds: &[String],
) {
    for quest in quests {
        if quest.target_floor != floor.floor_number
            || !matches!(quest.status, QuestStatus::Posted | QuestStatus::Active)
        {
            continue;
        }
        let item_def = quest_item_definition(quest);
        if !floor
            .items
            .iter()
            .any(|existing| existing.id == item_def.id)
        {
            floor.items.push(item_def);
        }
        materialize_single_quest(floor, quest, content, quarry_flavors, unlocked_damage_kinds);
    }
}

fn materialize_single_quest(
    floor: &mut GeneratedFloor,
    quest: &GeneratedQuest,
    content: &ContentPack,
    quarry_flavors: &[GeneratedQuarryFlavor],
    unlocked_damage_kinds: &[String],
) {
    match &quest.objective {
        QuestObjective::GatherItems {
            item_id,
            item_label,
            required_count,
            source:
                GatherSource::Flora {
                    feature_label,
                    feature_inspect,
                },
            ..
        } => place_flora_nodes(
            floor,
            &quest.id,
            item_id,
            item_label,
            *required_count,
            feature_label,
            feature_inspect,
        ),
        QuestObjective::GatherItems {
            item_id,
            required_count,
            source: GatherSource::MonsterDrop,
            ..
        } => attach_monster_quest_drops(floor, item_id, *required_count),
        QuestObjective::RetrieveMemento {
            item_id,
            cache_label,
            cache_inspect,
            discovery_note,
            ..
        } => place_memento_cache(
            floor,
            &quest.id,
            item_id,
            cache_label,
            cache_inspect,
            discovery_note,
        ),
        QuestObjective::AvengeFoe {
            quarry_actor_id,
            quarry_name,
            quarry_inspect,
            trophy_item_id,
            ..
        } => {
            let flavor = quarry_flavors.iter().find(|f| f.quest_id == quest.id);
            spawn_vendetta_quarry(
                floor,
                quarry_actor_id,
                quarry_name,
                quarry_inspect,
                trophy_item_id,
                flavor,
                unlocked_damage_kinds,
                content,
            );
        }
    }
}

fn candidate_room_indices(floor: &GeneratedFloor) -> Vec<usize> {
    let mut indices: Vec<usize> = floor
        .rooms
        .iter()
        .enumerate()
        .filter(|(_, room)| room.id != floor.entrance_room_id && room.id != floor.guardian_room_id)
        .map(|(idx, _)| idx)
        .collect();
    if indices.is_empty() {
        indices = floor
            .rooms
            .iter()
            .enumerate()
            .filter(|(_, room)| room.id != floor.entrance_room_id)
            .map(|(idx, _)| idx)
            .collect();
    }
    indices
}

fn place_flora_nodes(
    floor: &mut GeneratedFloor,
    quest_id: &str,
    item_id: &str,
    item_label: &str,
    required_count: u32,
    feature_label: &str,
    feature_inspect: &str,
) {
    let candidates = candidate_room_indices(floor);
    if candidates.is_empty() {
        return;
    }
    for n in 0..required_count {
        let room_idx = candidates[(n as usize) % candidates.len()];
        let feature_id = format!("quest_flora_{quest_id}_{}", n + 1);
        if floor.rooms[room_idx]
            .features
            .iter()
            .any(|f| f.id == feature_id)
        {
            continue;
        }
        floor.rooms[room_idx].features.push(build_flora_feature(
            &feature_id,
            item_id,
            item_label,
            feature_label,
            feature_inspect,
        ));
    }
}

fn build_flora_feature(
    feature_id: &str,
    item_id: &str,
    item_label: &str,
    feature_label: &str,
    feature_inspect: &str,
) -> RoomFeatureDefinition {
    let lower_feature = feature_label.to_ascii_lowercase();
    let lower_item = item_label.to_ascii_lowercase();
    let mut aliases = vec![
        lower_feature.clone(),
        lower_item.clone(),
        "harvest".to_string(),
    ];
    if let Some(first_word) = lower_feature.split_whitespace().next()
        && first_word != lower_feature
    {
        aliases.push(first_word.to_string());
    }
    RoomFeatureDefinition {
        id: feature_id.to_string(),
        label: feature_label.to_string(),
        aliases,
        inspect_text: feature_inspect.to_string(),
        states: vec!["growing".to_string(), "harvested".to_string()],
        state: "growing".to_string(),
        descriptions: vec![FeatureDescription {
            when: vec![Condition::FeatureIs {
                feature: feature_id.to_string(),
                state: "harvested".to_string(),
            }],
            label: Some(format!("Harvested {feature_label}")),
            inspect_text: "Only pale roots remain where the specimen was carefully harvested."
                .to_string(),
        }],
        interactions: vec![Interaction {
            id: format!("harvest_{feature_id}"),
            label: format!("Harvest {item_label}"),
            aliases: vec![
                "harvest".to_string(),
                "gather".to_string(),
                format!("harvest {lower_item}"),
            ],
            when: vec![Condition::FeatureIs {
                feature: feature_id.to_string(),
                state: "growing".to_string(),
            }],
            lines: Vec::new(),
            effects: vec![
                WorldEffect::SetFeatureState {
                    feature: String::new(),
                    state: "harvested".to_string(),
                },
                WorldEffect::AcquireItem {
                    item_id: item_id.to_string(),
                    from_actor_id: None,
                },
            ],
            repeatable: false,
        }],
        ..Default::default()
    }
}

fn place_memento_cache(
    floor: &mut GeneratedFloor,
    quest_id: &str,
    item_id: &str,
    cache_label: &str,
    cache_inspect: &str,
    discovery_note: &str,
) {
    let candidates = candidate_room_indices(floor);
    let Some(&room_idx) = candidates.last() else {
        return;
    };
    let feature_id = format!("quest_memento_{quest_id}");
    if floor.rooms[room_idx]
        .features
        .iter()
        .any(|f| f.id == feature_id)
    {
        return;
    }
    let lower_label = cache_label.to_ascii_lowercase();
    let mut aliases = vec![
        lower_label.clone(),
        "cache".to_string(),
        "memento".to_string(),
        "search".to_string(),
    ];
    if let Some(first_word) = lower_label.split_whitespace().next()
        && first_word != lower_label
    {
        aliases.push(first_word.to_string());
    }
    let lines = if discovery_note.trim().is_empty() {
        Vec::new()
    } else {
        vec![PackMessage::styled(
            NarrativeLineKind::Narration,
            discovery_note.trim(),
        )]
    };
    floor.rooms[room_idx].features.push(RoomFeatureDefinition {
        id: feature_id.clone(),
        label: cache_label.to_string(),
        aliases,
        inspect_text: cache_inspect.to_string(),
        states: vec!["intact".to_string(), "searched".to_string()],
        state: "intact".to_string(),
        descriptions: vec![FeatureDescription {
            when: vec![Condition::FeatureIs {
                feature: feature_id.clone(),
                state: "searched".to_string(),
            }],
            label: Some(format!("Searched {cache_label}")),
            inspect_text: "You have already recovered the keepsake left here.".to_string(),
        }],
        interactions: vec![Interaction {
            id: format!("search_{feature_id}"),
            label: format!("Search {cache_label}"),
            aliases: vec![
                "search".to_string(),
                format!("search {lower_label}"),
                "recover memento".to_string(),
            ],
            when: vec![Condition::FeatureIs {
                feature: feature_id,
                state: "intact".to_string(),
            }],
            lines,
            effects: vec![
                WorldEffect::SetFeatureState {
                    feature: String::new(),
                    state: "searched".to_string(),
                },
                WorldEffect::AcquireItem {
                    item_id: item_id.to_string(),
                    from_actor_id: None,
                },
            ],
            repeatable: false,
        }],
        ..Default::default()
    });
}

#[allow(clippy::too_many_arguments)]
fn spawn_vendetta_quarry(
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

fn attach_monster_quest_drops(floor: &mut GeneratedFloor, item_id: &str, required_count: u32) {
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
