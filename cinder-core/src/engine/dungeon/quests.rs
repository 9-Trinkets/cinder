//! Dynamic Guild commissions and story-driven dungeon quests.
//!
//! Commissions live in `GeneratedWorld::quests` and are surfaced physically on
//! any `RoomFeatureDefinition` with `quest_board: true`. Each posted commission
//! can be read individually or accepted directly from the board. Turning in a
//! satisfied commission to a `QuestRegistrar` (or directly to the dungeon NPC
//! recipient for `DeliverParcel`) awards currency/XP/items, writes a permanent
//! `WorldFact` into `WorldChronicle`, and cues a grounded thank-you reaction.

use crate::content::types::{ContentPack, DungeonStarterQuestDefinition, ItemDefinition, ItemKind};
use crate::engine::state::WorldState;
use serde::{Deserialize, Serialize};

pub(crate) use super::quests_flow::{accept_quest, complete_quest, study_quest_site};
pub(crate) use super::quests_interactions::{
    dynamic_quest_board_interactions, dynamic_quest_delivery_interactions,
    dynamic_quest_registrar_interactions, is_delivery_recipient, quest_grounding_notes_for_actor,
    read_quest_board,
};
pub use super::quests_materialize::materialize_floor_quests;
pub use super::quests_spec::{
    GeneratedCommissionSpec, GeneratedQuarryFlavor, QuestHistoryBrief, QuestObligation,
    QuestSiteDraft, build_quest_history_digest, build_quest_obligations, commission_from_spec,
    commission_from_spec_with_history, fallback_commission_for_next_floor,
};

const QUEST_ITEM_TAG: &str = "quest_item";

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
pub struct QuestSiteSpec {
    pub id: String,
    pub label: String,
    pub inspect_text: String,
    pub clue: String,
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
    InvestigateSite {
        sites: Vec<QuestSiteSpec>,
        #[serde(default)]
        studied_site_ids: Vec<String>,
    },
    DeliverParcel {
        parcel_item_id: String,
        parcel_label: String,
        parcel_description: String,
        recipient_name: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        recipient_actor_id: Option<String>,
        #[serde(default)]
        recipient_role_hint: String,
        #[serde(default)]
        delivery_note: String,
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
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub patron_actor_id: Option<String>,
    pub story: String,
    pub target_floor: u32,
    pub status: QuestStatus,
    pub objective: QuestObjective,
    #[serde(default)]
    pub reward: QuestReward,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lore: Option<QuestLorePayoff>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub arc_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub arc_title: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub follows_quest_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub chain_step: Option<u32>,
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
        .push(quest_from_starter_def(def, content));
}

fn quest_from_starter_def(
    def: &DungeonStarterQuestDefinition,
    content: &ContentPack,
) -> GeneratedQuest {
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
    let patron_actor_id = content
        .actors
        .iter()
        .find(|actor| {
            !content.is_player_actor(&actor.id)
                && actor.name.eq_ignore_ascii_case(def.patron_name.trim())
        })
        .map(|actor| actor.id.clone());
    GeneratedQuest {
        id: def.id.clone(),
        title: def.title.clone(),
        patron_name: def.patron_name.clone(),
        patron_actor_id,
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
        arc_id: None,
        arc_title: None,
        follows_quest_id: None,
        chain_step: None,
    }
}

/// Builds item definitions for all posted/active/completed quest items so they
/// hydrate onto `ContentPack` idempotently.
pub(super) fn quest_item_definitions(quests: &[GeneratedQuest]) -> Vec<ItemDefinition> {
    quests.iter().filter_map(quest_item_definition).collect()
}

pub(super) fn quest_item_definition(quest: &GeneratedQuest) -> Option<ItemDefinition> {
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
        QuestObjective::DeliverParcel {
            parcel_item_id,
            parcel_label,
            parcel_description,
            ..
        } => (parcel_item_id, parcel_label, parcel_description),
        QuestObjective::InvestigateSite { .. } => return None,
    };
    let lower = item_label.to_ascii_lowercase();
    let mut aliases = vec![lower.clone()];
    if let Some(first) = lower.split_whitespace().next()
        && first != lower
    {
        aliases.push(first.to_string());
    }
    Some(ItemDefinition {
        id: item_id.clone(),
        label: item_label.clone(),
        aliases,
        description: item_description.clone(),
        kind: ItemKind::Misc,
        tags: vec![QUEST_ITEM_TAG.to_string()],
        value: None,
        ..Default::default()
    })
}

pub fn quest_kind_str(quest: &GeneratedQuest) -> &'static str {
    match &quest.objective {
        QuestObjective::GatherItems { .. } => "gathering",
        QuestObjective::RetrieveMemento { .. } => "memento",
        QuestObjective::AvengeFoe { .. } => "vendetta",
        QuestObjective::InvestigateSite { .. } => "investigation",
        QuestObjective::DeliverParcel { .. } => "delivery",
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
        QuestObjective::InvestigateSite {
            sites,
            studied_site_ids,
        } => !sites.is_empty() && studied_site_ids.len() >= sites.len(),
        QuestObjective::DeliverParcel { parcel_item_id, .. } => state.has_item(parcel_item_id),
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
        QuestObjective::InvestigateSite { sites, .. } => format!(
            "Examine {} marked sites on Floor {} and report your findings to the Guild Hall.",
            sites.len().max(1),
            quest.target_floor
        ),
        QuestObjective::DeliverParcel {
            parcel_label,
            recipient_name,
            ..
        } => format!(
            "Deliver {parcel_label} to {recipient_name} on Floor {}.",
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
        QuestObjective::InvestigateSite {
            sites,
            studied_site_ids,
        } => {
            let total = sites.len().max(1);
            let count = if quest.status == QuestStatus::Completed {
                total
            } else {
                studied_site_ids.len().min(total)
            };
            format!("{count} / {total} sites examined")
        }
        QuestObjective::DeliverParcel {
            parcel_label,
            recipient_name,
            ..
        } => {
            if quest.status == QuestStatus::Completed {
                format!("Delivered to {recipient_name}")
            } else {
                format!(
                    "Carry {parcel_label} to {recipient_name} (Floor {})",
                    quest.target_floor
                )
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

pub(super) fn posted_quests_deepest_first(state: &WorldState) -> Vec<&GeneratedQuest> {
    let mut posted: Vec<&GeneratedQuest> = state
        .generated_world
        .quests
        .iter()
        .filter(|q| q.status == QuestStatus::Posted)
        .collect();
    posted.sort_by(|a, b| b.target_floor.cmp(&a.target_floor));
    posted
}
