//! Dynamic Guild commissions and story-driven dungeon quests.
//!
//! Commissions live in `GeneratedWorld::quests` and are surfaced physically on
//! any `RoomFeatureDefinition` with `quest_board: true`. Selecting a posted
//! commission on the board activates it immediately and cues any
//! `ActorCapability::QuestRegistrar` NPC in the room to remark on it in voice.
//! Turning in a satisfied commission to a `QuestRegistrar` consumes required
//! items, awards currency/XP/items, writes a permanent `WorldFact` into
//! `WorldChronicle`, and cues a grounded thank-you reaction.

use crate::content::types::{
    ActorCapability, ActorDefinition, ContentPack, DungeonStarterQuestDefinition, Interaction,
    ItemDefinition, ItemKind, RoomFeatureDefinition, WorldEffect,
};
use crate::engine::narrative::{NarrativeLine, NarrativeLines};
use crate::engine::state::WorldState;
use serde::{Deserialize, Serialize};

pub(crate) use super::quests_flow::{accept_quest, complete_quest};
pub use super::quests_materialize::materialize_floor_quests;
pub use super::quests_spec::{
    GeneratedCommissionSpec, GeneratedQuarryFlavor, QuestHistoryBrief, QuestObligation,
    build_quest_history_digest, build_quest_obligations, commission_from_spec,
    fallback_commission_for_next_floor,
};

const QUEST_ITEM_TAG: &str = "quest_item";
const READ_BOARD_INTERACTION_ID: &str = "read_commission_board";
const ACCEPT_QUEST_PREFIX: &str = "accept_quest_";
const COMPLETE_QUEST_PREFIX: &str = "complete_quest_";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum QuestStatus {
    Posted,
    Active,
    Completed,
    Failed,
}

impl QuestStatus {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Posted => "posted",
            Self::Active => "active",
            Self::Completed => "completed",
            Self::Failed => "failed",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum GatherSource {
    Flora {
        feature_label: String,
        feature_inspect: String,
    },
    MonsterDrop,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum QuestObjective {
    GatherItems {
        item_id: String,
        item_label: String,
        item_description: String,
        required_count: u32,
        source: GatherSource,
    },
    RetrieveMemento {
        item_id: String,
        item_label: String,
        item_description: String,
        cache_label: String,
        cache_inspect: String,
        #[serde(default)]
        discovery_note: String,
    },
    AvengeFoe {
        quarry_actor_id: String,
        quarry_name: String,
        quarry_inspect: String,
        trophy_item_id: String,
        trophy_label: String,
        trophy_description: String,
    },
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct QuestReward {
    #[serde(default)]
    pub gold: i32,
    #[serde(default)]
    pub xp: u32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reward_item_id: Option<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct QuestLorePayoff {
    pub fact_id: String,
    #[serde(default)]
    pub topics: Vec<String>,
    pub statement: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GeneratedQuest {
    pub id: String,
    pub title: String,
    pub patron_name: String,
    pub story: String,
    pub target_floor: u32,
    pub status: QuestStatus,
    pub objective: QuestObjective,
    #[serde(default)]
    pub reward: QuestReward,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lore: Option<QuestLorePayoff>,
}

/// Seeds the pack's authored starter commission (if any) onto the Guild
/// Commission Board as `QuestStatus::Posted`.
pub(crate) fn seed_starter_quest(state: &mut WorldState, content: &ContentPack) {
    let Some(def) = content
        .settings
        .dungeon
        .as_ref()
        .and_then(|dungeon| dungeon.starter_quest.as_ref())
    else {
        return;
    };
    if state
        .generated_world
        .quests
        .iter()
        .any(|quest| quest.id == def.id)
    {
        return;
    }
    state
        .generated_world
        .quests
        .push(quest_from_starter_def(def));
}

fn quest_from_starter_def(def: &DungeonStarterQuestDefinition) -> GeneratedQuest {
    let source = if def.source_kind.eq_ignore_ascii_case("monster_drop") {
        GatherSource::MonsterDrop
    } else {
        GatherSource::Flora {
            feature_label: if def.feature_label.trim().is_empty() {
                def.item_label.clone()
            } else {
                def.feature_label.clone()
            },
            feature_inspect: if def.feature_inspect.trim().is_empty() {
                def.item_description.clone()
            } else {
                def.feature_inspect.clone()
            },
        }
    };
    let lore = (!def.lore_fact_id.trim().is_empty() && !def.lore_fact_statement.trim().is_empty())
        .then(|| QuestLorePayoff {
            fact_id: def.lore_fact_id.clone(),
            topics: def.lore_fact_topics.clone(),
            statement: def.lore_fact_statement.clone(),
        });
    GeneratedQuest {
        id: def.id.clone(),
        title: def.title.clone(),
        patron_name: def.patron_name.clone(),
        story: def.story.clone(),
        target_floor: def.target_floor.max(1),
        status: QuestStatus::Posted,
        objective: QuestObjective::GatherItems {
            item_id: def.item_id.clone(),
            item_label: def.item_label.clone(),
            item_description: def.item_description.clone(),
            required_count: def.required_count.max(1),
            source,
        },
        reward: QuestReward {
            gold: def.reward_gold,
            xp: def.reward_xp,
            reward_item_id: def.reward_item_id.clone(),
        },
        lore,
    }
}

/// Builds item definitions for all posted/active/completed quest items so they
/// hydrate onto `ContentPack` idempotently.
pub(super) fn quest_item_definitions(quests: &[GeneratedQuest]) -> Vec<ItemDefinition> {
    quests.iter().map(quest_item_definition).collect()
}

pub(super) fn quest_item_definition(quest: &GeneratedQuest) -> ItemDefinition {
    let (item_id, item_label, item_description) = match &quest.objective {
        QuestObjective::GatherItems {
            item_id,
            item_label,
            item_description,
            ..
        } => (item_id, item_label, item_description),
        QuestObjective::RetrieveMemento {
            item_id,
            item_label,
            item_description,
            ..
        } => (item_id, item_label, item_description),
        QuestObjective::AvengeFoe {
            trophy_item_id,
            trophy_label,
            trophy_description,
            ..
        } => (trophy_item_id, trophy_label, trophy_description),
    };
    let lower = item_label.to_ascii_lowercase();
    let mut aliases = vec![lower.clone()];
    if let Some(first) = lower.split_whitespace().next()
        && first != lower
    {
        aliases.push(first.to_string());
    }
    ItemDefinition {
        id: item_id.clone(),
        label: item_label.clone(),
        aliases,
        description: item_description.clone(),
        kind: ItemKind::Misc,
        tags: vec![QUEST_ITEM_TAG.to_string()],
        value: None,
        ..Default::default()
    }
}

pub fn quest_kind_str(quest: &GeneratedQuest) -> &'static str {
    match &quest.objective {
        QuestObjective::GatherItems { .. } => "gathering",
        QuestObjective::RetrieveMemento { .. } => "memento",
        QuestObjective::AvengeFoe { .. } => "vendetta",
    }
}

pub fn is_quest_ready_to_turn_in(state: &WorldState, quest: &GeneratedQuest) -> bool {
    if quest.status != QuestStatus::Active {
        return false;
    }
    match &quest.objective {
        QuestObjective::GatherItems {
            item_id,
            required_count,
            ..
        } => state.item_count(item_id) >= *required_count,
        QuestObjective::RetrieveMemento { item_id, .. } => state.has_item(item_id),
        QuestObjective::AvengeFoe { trophy_item_id, .. } => state.has_item(trophy_item_id),
    }
}

pub fn quest_objective_summary(quest: &GeneratedQuest) -> String {
    match &quest.objective {
        QuestObjective::GatherItems {
            item_label,
            required_count,
            source,
            ..
        } => {
            let origin = match source {
                GatherSource::Flora { .. } => "growing on",
                GatherSource::MonsterDrop => "from monsters on",
            };
            format!(
                "Gather {required_count} {item_label} {origin} Floor {} and return to the Guild Hall.",
                quest.target_floor
            )
        }
        QuestObjective::RetrieveMemento { item_label, .. } => format!(
            "Recover {item_label} on Floor {} and bring it back to the Guild Hall.",
            quest.target_floor
        ),
        QuestObjective::AvengeFoe {
            quarry_name,
            trophy_label,
            ..
        } => format!(
            "Slay {quarry_name} on Floor {} and bring {trophy_label} back to the Guild Hall as proof.",
            quest.target_floor
        ),
    }
}

pub fn quest_progress_text(state: &WorldState, quest: &GeneratedQuest) -> String {
    match &quest.objective {
        QuestObjective::GatherItems {
            item_id,
            item_label,
            required_count,
            ..
        } => {
            let count = if quest.status == QuestStatus::Completed {
                *required_count
            } else {
                state.item_count(item_id).min(*required_count)
            };
            format!("{count} / {required_count} {item_label}")
        }
        QuestObjective::RetrieveMemento {
            item_id,
            item_label,
            ..
        } => {
            if quest.status == QuestStatus::Completed || state.has_item(item_id) {
                format!("{item_label} recovered")
            } else {
                format!("{item_label} not yet found")
            }
        }
        QuestObjective::AvengeFoe {
            quarry_name,
            trophy_item_id,
            trophy_label,
            ..
        } => {
            if quest.status == QuestStatus::Completed || state.has_item(trophy_item_id) {
                format!("{trophy_label} claimed")
            } else {
                format!("{quarry_name} stalks Floor {}", quest.target_floor)
            }
        }
    }
}

pub fn quest_reward_summary(content: &ContentPack, reward: &QuestReward) -> String {
    let mut parts = Vec::new();
    let currency_label = content
        .settings
        .currency
        .as_ref()
        .map(|c| c.label.as_str())
        .unwrap_or("Gold");
    let xp_label = content.settings.combat.xp_label.as_deref().unwrap_or("EXP");
    if reward.gold > 0 {
        parts.push(format!("{} {currency_label}", reward.gold));
    }
    if reward.xp > 0 {
        parts.push(format!("{} {xp_label}", reward.xp));
    }
    if let Some(item_id) = reward.reward_item_id.as_deref() {
        parts.push(content.item_label(item_id).to_string());
    }
    parts.join(" · ")
}

fn posted_quests_deepest_first(state: &WorldState) -> Vec<&GeneratedQuest> {
    let mut posted: Vec<&GeneratedQuest> = state
        .generated_world
        .quests
        .iter()
        .filter(|q| q.status == QuestStatus::Posted)
        .collect();
    posted.sort_by(|a, b| b.target_floor.cmp(&a.target_floor));
    posted
}

/// Dynamic interactions exposed by any feature marked `quest_board: true`.
pub(crate) fn dynamic_quest_board_interactions(
    state: &WorldState,
    feature: &RoomFeatureDefinition,
) -> Vec<Interaction> {
    if !feature.quest_board {
        return Vec::new();
    }
    let mut interactions = vec![Interaction {
        id: READ_BOARD_INTERACTION_ID.to_string(),
        label: "Read Commission Board".to_string(),
        aliases: vec![
            "read board".to_string(),
            "browse board".to_string(),
            "commissions".to_string(),
            "read commissions".to_string(),
        ],
        when: Vec::new(),
        lines: Vec::new(),
        effects: vec![WorldEffect::ReadQuestBoard],
        repeatable: true,
    }];
    for quest in posted_quests_deepest_first(state) {
        let lower = quest.title.to_ascii_lowercase();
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
/// player has fulfilled an active Guild commission.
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
        .filter(|quest| is_quest_ready_to_turn_in(state, quest))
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

/// Resolves [`WorldEffect::ReadQuestBoard`], rendering a readable commission
/// board notice in the transcript (newest/deepest floor first).
pub(crate) fn read_quest_board(
    state: &WorldState,
    content: &ContentPack,
    lines: Option<&mut NarrativeLines>,
) {
    let Some(lines) = lines else {
        return;
    };
    let posted = posted_quests_deepest_first(state);
    if posted.is_empty() {
        let fallback = content
            .render_message("quest.board_empty", &[])
            .unwrap_or_else(|| {
                "The Commission Board holds no unclaimed slips right now. Check back after delving deeper into the Labyrinth."
                    .to_string()
            });
        lines.0.push(NarrativeLine::note(
            Some("Guild Commission Board".to_string()),
            fallback,
        ));
        return;
    }
    let mut blocks = Vec::new();
    for quest in posted {
        let reward_text = quest_reward_summary(content, &quest.reward);
        let objective = quest_objective_summary(quest);
        blocks.push(format!(
            "{} (Floor {} · Patron: {})\n{}\nTask: {}\nReward: {}",
            quest.title, quest.target_floor, quest.patron_name, quest.story, objective, reward_text
        ));
    }
    blocks.push(
        "Select a commission on the board to accept it directly, then turn it in to the Guild registrar once complete."
            .to_string(),
    );
    lines.0.push(NarrativeLine::note(
        Some("Guild Commission Board".to_string()),
        blocks.join("\n\n"),
    ));
}
