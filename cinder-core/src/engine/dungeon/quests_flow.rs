//! Commission acceptance, completion, and floor target materialization.

use super::chronicle_facts::{WorldFactKind, WorldFactUpdate, WorldFactVisibility};
use super::quests::{
    GatherSource, GeneratedQuest, QuestObjective, QuestStatus, is_quest_ready_to_turn_in,
    quest_item_definition, quest_objective_summary, quest_reward_summary,
};
use super::types::GeneratedFloor;
use crate::content::types::{
    ActorCapability, Condition, ContentPack, DropSpec, FeatureDescription, Interaction,
    RoomFeatureDefinition, WorldEffect,
};
use crate::engine::narrative::NarrativeLines;
use crate::engine::state::{PendingActorReaction, WorldState};

/// Resolves [`WorldEffect::AcceptQuest`]: activates a posted commission and
/// cues any `QuestRegistrar` NPC in the room to speak spontaneously about it.
pub(crate) fn accept_quest(
    state: &mut WorldState,
    content: &ContentPack,
    quest_id: &str,
    lines: Option<&mut NarrativeLines>,
) {
    let Some(quest_idx) = state
        .generated_world
        .quests
        .iter()
        .position(|q| q.id == quest_id && q.status == QuestStatus::Posted)
    else {
        return;
    };
    state.generated_world.quests[quest_idx].status = QuestStatus::Active;
    let quest = state.generated_world.quests[quest_idx].clone();
    let objective = quest_objective_summary(&quest);

    if let Some(lines) = lines {
        let floor_str = quest.target_floor.to_string();
        let vars = [
            ("title", quest.title.as_str()),
            ("patron", quest.patron_name.as_str()),
            ("floor", floor_str.as_str()),
        ];
        let text = content
            .render_message("quest.accepted", &vars)
            .unwrap_or_else(|| {
                format!(
                    "You pull \"{}\" from the Commission Board and tuck the parchment slip into your satchel.",
                    quest.title
                )
            });
        lines.narration(text);
    }

    let room_id = state.current_room_id.clone();
    if let Some((registrar_id, _)) = find_quest_registrar_in_room(content, state, &room_id) {
        let canonical_id = content.actor_memory_id(&registrar_id).to_string();
        state.generated_world.chronicle.record_personal_memory(
            &canonical_id,
            format!(
                "This adventurer took the Guild commission '{}' for {} (Floor {}).",
                quest.title, quest.patron_name, quest.target_floor
            ),
        );
        state.pending_actor_reactions.push(PendingActorReaction {
            actor_id: registrar_id,
            room_id,
            situation_note: format!(
                "The adventurer standing in front of you just pulled the commission \"{}\" (posted by {}, targeting Floor {}) off the Guild Commission Board. Context: {} Task: {} Speak spontaneously in 1 to 2 warm, practical sentences in your own voice, acknowledging that you have logged the commission for them and sharing a brief detail about the patron or what to look for.",
                quest.title, quest.patron_name, quest.target_floor, quest.story, objective
            ),
        });
    }
}

/// Resolves [`WorldEffect::CompleteQuest`]: consumes required items, grants
/// rewards, records lore and rumors, and cues the registrar's thank-you line.
pub(crate) fn complete_quest(
    state: &mut WorldState,
    content: &ContentPack,
    quest_id: &str,
    mut lines: Option<&mut NarrativeLines>,
) {
    let Some(quest_idx) = state
        .generated_world
        .quests
        .iter()
        .position(|q| q.id == quest_id && is_quest_ready_to_turn_in(state, q))
    else {
        return;
    };
    let quest = state.generated_world.quests[quest_idx].clone();
    consume_quest_items(state, &quest);
    state.generated_world.quests[quest_idx].status = QuestStatus::Completed;

    let player_id = content.settings.combat.player_actor_id.clone();
    let (currency_stat, currency_label) = content
        .settings
        .currency
        .as_ref()
        .map(|c| (c.stat_id.as_str(), c.label.as_str()))
        .unwrap_or(("gold", "Gold"));
    grant_quest_rewards(state, content, &player_id, currency_stat, &quest);
    record_quest_chronicle_effects(state, &quest);

    let room_id = state.current_room_id.clone();
    let registrar = find_quest_registrar_in_room(content, state, &room_id);
    let registrar_name = registrar
        .as_ref()
        .map(|(_, name)| name.clone())
        .unwrap_or_else(|| "The Guild".to_string());
    let reward_text = quest_reward_summary(content, &quest.reward);

    if let Some((registrar_id, _)) = registrar {
        let canonical_id = content.actor_memory_id(&registrar_id).to_string();
        state.generated_world.chronicle.record_personal_memory(
            &canonical_id,
            format!(
                "This adventurer completed the Guild commission '{}' for {}.",
                quest.title, quest.patron_name
            ),
        );
        state.pending_actor_reactions.push(PendingActorReaction {
            actor_id: registrar_id,
            room_id,
            situation_note: format!(
                "The adventurer standing before you just turned in the completed Guild commission \"{}\" for {} and received {}. Speak warmly in 1 to 2 sentences in your own voice, thanking them and noting how glad {} will be.",
                quest.title, quest.patron_name, reward_text, quest.patron_name
            ),
        });
    }

    if let Some(lines) = lines.as_deref_mut() {
        let gold_str = quest.reward.gold.to_string();
        let vars = [
            ("registrar", registrar_name.as_str()),
            ("title", quest.title.as_str()),
            ("patron", quest.patron_name.as_str()),
            ("reward", reward_text.as_str()),
            ("gold", gold_str.as_str()),
            ("currency", currency_label),
        ];
        let text = content
            .render_message("quest.completed", &vars)
            .unwrap_or_else(|| {
                format!(
                    "{registrar_name} stamps \"{}\" complete in the Guild ledger and hands over your reward: {reward_text}.",
                    quest.title
                )
            });
        lines.narration(text);
    }

    if quest.reward.xp > 0 {
        let mut fallback = NarrativeLines::default();
        let out = lines.unwrap_or(&mut fallback);
        crate::engine::reducer::combat::apply_actor_xp_award(
            state,
            content,
            &player_id,
            quest.reward.xp,
            &player_id,
            out,
        );
    }
}

fn consume_quest_items(state: &mut WorldState, quest: &GeneratedQuest) {
    match &quest.objective {
        QuestObjective::GatherItems {
            item_id,
            required_count,
            ..
        } => {
            for _ in 0..*required_count {
                state.remove_item(item_id);
            }
        }
    }
}

fn grant_quest_rewards(
    state: &mut WorldState,
    content: &ContentPack,
    player_id: &str,
    currency_stat: &str,
    quest: &GeneratedQuest,
) {
    if quest.reward.gold > 0 && content.stats.actor.contains_key(currency_stat) {
        let _ = state.adjust_actor_stat(content, player_id, currency_stat, quest.reward.gold);
    }
    if let Some(reward_item_id) = quest.reward.reward_item_id.as_deref() {
        state.add_item(reward_item_id);
    }
}

fn record_quest_chronicle_effects(state: &mut WorldState, quest: &GeneratedQuest) {
    if let Some(lore) = &quest.lore {
        state.generated_world.chronicle.record_fact(
            quest.target_floor,
            WorldFactUpdate {
                id: lore.fact_id.clone(),
                topics: lore.topics.clone(),
                statement: lore.statement.clone(),
                kind: WorldFactKind::Culture,
                visibility: WorldFactVisibility::Public,
            },
        );
    }
    state.generated_world.chronicle.record_rumor(format!(
        "Word around the Guild is an adventurer completed '{}' for {} on Floor {}.",
        quest.title, quest.patron_name, quest.target_floor
    ));
}

/// Injects harvestable flora or guaranteed monster drops into `floor` for every
/// `Posted` or `Active` commission targeting `floor.floor_number`.
pub fn materialize_floor_quests(floor: &mut GeneratedFloor, quests: &[GeneratedQuest]) {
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
        }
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
    let mut candidate_indices: Vec<usize> = floor
        .rooms
        .iter()
        .enumerate()
        .filter(|(_, room)| room.id != floor.entrance_room_id && room.id != floor.guardian_room_id)
        .map(|(idx, _)| idx)
        .collect();
    if candidate_indices.is_empty() {
        candidate_indices = floor
            .rooms
            .iter()
            .enumerate()
            .filter(|(_, room)| room.id != floor.entrance_room_id)
            .map(|(idx, _)| idx)
            .collect();
    }
    if candidate_indices.is_empty() {
        return;
    }

    for n in 0..required_count {
        let room_idx = candidate_indices[(n as usize) % candidate_indices.len()];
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

fn attach_monster_quest_drops(floor: &mut GeneratedFloor, item_id: &str, required_count: u32) {
    let monster_indices: Vec<usize> = floor
        .actors
        .iter()
        .enumerate()
        .filter(|(_, actor)| {
            actor.attackable && floor.guardian_actor_id.as_deref() != Some(actor.id.as_str())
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

fn find_quest_registrar_in_room(
    content: &ContentPack,
    state: &WorldState,
    room_id: &str,
) -> Option<(String, String)> {
    state
        .onstage_actors(content)
        .find(|actor| {
            actor.has_capability(ActorCapability::QuestRegistrar)
                && state.actor_is_in_room(content, &actor.id, room_id)
        })
        .map(|actor| (actor.id.clone(), actor.name.clone()))
}
