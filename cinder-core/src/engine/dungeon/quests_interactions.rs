//! Dynamic board, registrar, and delivery recipient interactions for quests.

use super::quests::{
    GeneratedQuest, QuestObjective, QuestStatus, is_quest_ready_to_turn_in,
    posted_quests_deepest_first,
};
use crate::content::types::{
    ActorCapability, ActorDefinition, Interaction, RoomFeatureDefinition, WorldEffect,
};
use crate::engine::state::WorldState;

const READ_BOARD_INTERACTION_ID: &str = "read_commission_board";
const READ_QUEST_PREFIX: &str = "read_quest_";
const ACCEPT_QUEST_PREFIX: &str = "accept_quest_";
const COMPLETE_QUEST_PREFIX: &str = "complete_quest_";
const DELIVER_QUEST_PREFIX: &str = "deliver_quest_";

/// Dynamic interactions exposed by any feature marked `quest_board: true`.
pub(crate) fn dynamic_quest_board_interactions(
    state: &WorldState,
    feature: &RoomFeatureDefinition,
) -> Vec<Interaction> {
    if !feature.quest_board {
        return Vec::new();
    }
    let posted = posted_quests_deepest_first(state);
    if posted.is_empty() {
        return vec![Interaction {
            id: READ_BOARD_INTERACTION_ID.to_string(),
            label: "Check Commission Board".to_string(),
            aliases: vec![
                "read board".to_string(),
                "check board".to_string(),
                "commissions".to_string(),
            ],
            when: Vec::new(),
            lines: Vec::new(),
            effects: vec![WorldEffect::ReadQuestBoard { quest_id: None }],
            repeatable: true,
        }];
    }
    let mut interactions = Vec::with_capacity(posted.len() * 2);
    for quest in posted {
        let lower = quest.title.to_ascii_lowercase();
        interactions.push(Interaction {
            id: format!("{READ_QUEST_PREFIX}{}", quest.id),
            label: format!("Read · {}", quest.title),
            aliases: vec![format!("read {lower}")],
            when: Vec::new(),
            lines: Vec::new(),
            effects: vec![WorldEffect::ReadQuestBoard {
                quest_id: Some(quest.id.clone()),
            }],
            repeatable: true,
        });
        interactions.push(Interaction {
            id: format!("{ACCEPT_QUEST_PREFIX}{}", quest.id),
            label: format!("Accept · {}", quest.title),
            aliases: vec![format!("accept {lower}"), lower],
            when: Vec::new(),
            lines: Vec::new(),
            effects: vec![WorldEffect::AcceptQuest {
                quest_id: quest.id.clone(),
            }],
            repeatable: true,
        });
    }
    interactions
}

/// Dynamic turn-in interactions exposed by any `QuestRegistrar` NPC when the
/// player has fulfilled a Guild-return commission (excludes direct dungeon deliveries).
pub(crate) fn dynamic_quest_registrar_interactions(
    state: &WorldState,
    actor: &ActorDefinition,
) -> Vec<Interaction> {
    if !actor.has_capability(ActorCapability::QuestRegistrar) {
        return Vec::new();
    }
    state
        .generated_world
        .quests
        .iter()
        .filter(|quest| {
            !matches!(quest.objective, QuestObjective::DeliverParcel { .. })
                && is_quest_ready_to_turn_in(state, quest)
        })
        .map(|quest| {
            let lower = quest.title.to_ascii_lowercase();
            Interaction {
                id: format!("{COMPLETE_QUEST_PREFIX}{}", quest.id),
                label: format!("Turn In · {}", quest.title),
                aliases: vec![
                    format!("turn in {lower}"),
                    format!("complete {lower}"),
                    "turn in".to_string(),
                ],
                when: Vec::new(),
                lines: Vec::new(),
                effects: vec![WorldEffect::CompleteQuest {
                    quest_id: quest.id.clone(),
                }],
                repeatable: true,
            }
        })
        .collect()
}

/// Dynamic hand-over interactions exposed by a dungeon NPC who is the recipient
/// of an active `DeliverParcel` commission.
pub(crate) fn dynamic_quest_delivery_interactions(
    state: &WorldState,
    actor: &ActorDefinition,
) -> Vec<Interaction> {
    state
        .generated_world
        .quests
        .iter()
        .filter(|quest| {
            quest.status == QuestStatus::Active
                && is_delivery_recipient(quest, actor)
                && is_quest_ready_to_turn_in(state, quest)
        })
        .map(|quest| {
            let lower = quest.title.to_ascii_lowercase();
            Interaction {
                id: format!("{DELIVER_QUEST_PREFIX}{}", quest.id),
                label: format!("Deliver · {}", quest.title),
                aliases: vec![format!("deliver {lower}"), "deliver".to_string()],
                when: Vec::new(),
                lines: Vec::new(),
                effects: vec![WorldEffect::CompleteQuest {
                    quest_id: quest.id.clone(),
                }],
                repeatable: true,
            }
        })
        .collect()
}

pub(crate) fn is_delivery_recipient(quest: &GeneratedQuest, actor: &ActorDefinition) -> bool {
    let QuestObjective::DeliverParcel {
        recipient_actor_id,
        recipient_name,
        ..
    } = &quest.objective
    else {
        return false;
    };
    if let Some(expected_id) = recipient_actor_id.as_deref() {
        return actor.id == expected_id;
    }
    !recipient_name.trim().is_empty() && actor.name.eq_ignore_ascii_case(recipient_name.trim())
}
