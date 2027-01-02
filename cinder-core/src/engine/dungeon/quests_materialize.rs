//! Deterministic materialization of quest objectives (flora nodes, monster drops,
//! searchable memento caches, investigation sites, delivery recipients, and
//! non-respawning vendetta quarries) onto generated dungeon floors.

use super::quests::{
    GatherSource, GeneratedQuarryFlavor, GeneratedQuest, QuestObjective, QuestSiteSpec,
    QuestStatus, quest_item_definition,
};
use super::quests_materialize_actors::{
    attach_monster_quest_drops, bind_or_spawn_delivery_recipient, spawn_vendetta_quarry,
};
use super::types::GeneratedFloor;
use crate::content::types::{
    Condition, ContentPack, FeatureDescription, Interaction, PackMessage, RoomFeatureDefinition,
    WorldEffect,
};
use crate::engine::narrative::NarrativeLineKind;

/// Injects flora nodes, monster drops, memento caches, investigation sites,
/// delivery recipients, or non-respawning elite vendetta quarries into `floor`
/// for every `Posted` or `Active` commission targeting `floor.floor_number`.
pub fn materialize_floor_quests(
    floor: &mut GeneratedFloor,
    quests: &mut [GeneratedQuest],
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
        materialize_single_quest(floor, quest, content, quarry_flavors, unlocked_damage_kinds);
        super::quests_finale::attach_finale_to_floor(floor, quest, content);
        if let Some(item_def) = quest_item_definition(quest, content)
            && !floor
                .items
                .iter()
                .any(|existing| existing.id == item_def.id)
        {
            floor.items.push(item_def);
        }
    }
}

fn materialize_single_quest(
    floor: &mut GeneratedFloor,
    quest: &mut GeneratedQuest,
    content: &ContentPack,
    quarry_flavors: &[GeneratedQuarryFlavor],
    unlocked_damage_kinds: &[String],
) {
    let quest_id = quest.id.clone();
    match &mut quest.objective {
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
            &quest_id,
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
            &quest_id,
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
            let flavor = quarry_flavors.iter().find(|f| f.quest_id == quest_id);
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
        QuestObjective::InvestigateSite { sites, .. } => {
            place_investigation_sites(floor, &quest_id, sites);
        }
        QuestObjective::ReviveDelver {
            actor_id,
            actor_name,
            delver,
        } => {
            super::quests_rescue::place_actor(
                floor,
                content,
                actor_id,
                actor_name,
                delver.as_deref(),
            );
        }
        QuestObjective::DeliverParcel {
            recipient_name,
            recipient_actor_id,
            recipient_role_hint,
            ..
        } => {
            let (bound_id, bound_name) = bind_or_spawn_delivery_recipient(
                floor,
                &quest_id,
                recipient_name,
                recipient_role_hint,
                content,
            );
            *recipient_actor_id = Some(bound_id);
            *recipient_name = bound_name;
        }
    }
}

pub(super) fn candidate_room_indices(floor: &GeneratedFloor) -> Vec<usize> {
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

fn place_investigation_sites(floor: &mut GeneratedFloor, quest_id: &str, sites: &[QuestSiteSpec]) {
    let candidates = candidate_room_indices(floor);
    if candidates.is_empty() {
        return;
    }
    for (idx, site) in sites.iter().enumerate() {
        let room_idx = candidates[(idx + 1) % candidates.len()];
        if floor.rooms[room_idx]
            .features
            .iter()
            .any(|f| f.id == site.id)
        {
            continue;
        }
        let lower_label = site.label.to_ascii_lowercase();
        let mut aliases = vec![
            lower_label.clone(),
            "study".to_string(),
            "inscription".to_string(),
            "examine".to_string(),
        ];
        if let Some(first_word) = lower_label.split_whitespace().next()
            && first_word != lower_label
        {
            aliases.push(first_word.to_string());
        }
        floor.rooms[room_idx].features.push(RoomFeatureDefinition {
            id: site.id.clone(),
            label: site.label.clone(),
            aliases,
            inspect_text: site.inspect_text.clone(),
            states: vec!["unexamined".to_string(), "studied".to_string()],
            state: "unexamined".to_string(),
            descriptions: vec![FeatureDescription {
                when: vec![Condition::FeatureIs {
                    feature: site.id.clone(),
                    state: "studied".to_string(),
                }],
                label: Some(format!("Studied {}", site.label)),
                inspect_text: "You have already recorded the markings here.".to_string(),
            }],
            interactions: vec![Interaction {
                id: format!("study_{}", site.id),
                label: format!("Study {}", site.label),
                aliases: vec![
                    "study".to_string(),
                    "examine".to_string(),
                    format!("study {lower_label}"),
                ],
                when: vec![Condition::FeatureIs {
                    feature: site.id.clone(),
                    state: "unexamined".to_string(),
                }],
                lines: Vec::new(),
                effects: vec![
                    WorldEffect::SetFeatureState {
                        feature: String::new(),
                        state: "studied".to_string(),
                    },
                    WorldEffect::StudyQuestSite {
                        quest_id: quest_id.to_string(),
                        site_id: site.id.clone(),
                    },
                ],
                repeatable: false,
            }],
            ..Default::default()
        });
    }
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
