//! Dynamic Guild commissions and story-driven dungeon quests.
//!
//! Commissions live in `GeneratedWorld::quests` and are surfaced physically on
//! any `RoomFeatureDefinition` with `quest_board: true`. Each posted commission
//! can be read individually or accepted directly from the board. Turning in a
//! satisfied commission to a `QuestRegistrar` (or directly to the dungeon NPC
//! recipient for `DeliverParcel`) awards currency/XP/items, writes a permanent
//! `WorldFact` into `WorldChronicle`, and cues a grounded thank-you reaction.

use super::item_blueprints::{GeneratedItemBlueprint, GeneratedItemTemplate};
use super::materialize::humanize_label;
use super::materialize_items::materialize_equipment;
use super::quests_delivery::{destination_label, normalized_name};
use super::types::GeneratedWorld;
use crate::content::types::{ContentPack, ItemDefinition, ItemKind};
use crate::engine::state::WorldState;
use serde::{Deserialize, Serialize};

pub use super::quests_delivery::DeliveryDestination;
pub(crate) use super::quests_flow::{
    accept_quest, auto_complete_satisfied_quests, complete_quest, study_quest_site,
};
pub(crate) use super::quests_interactions::{
    dynamic_quest_board_interactions, dynamic_quest_delivery_interactions,
    dynamic_quest_registrar_interactions, quest_grounding_notes_for_actor, read_quest_board,
};
pub use super::quests_materialize::materialize_floor_quests;
pub use super::quests_rescue::RescuedDelver;
pub use super::quests_rewards::quest_reward_summary;
pub use super::quests_spec::{
    GeneratedCommissionSpec, GeneratedQuarryFlavor, QuestHistoryBrief, QuestObligation,
    QuestSiteDraft, build_quest_history_digest, build_quest_obligations, commission_from_spec,
    commission_from_spec_with_history, fallback_commission_for_next_floor,
};

const QUEST_ITEM_TAG: &str = "quest_item";

pub(super) fn repeats_recovered_memento(
    objective: &QuestObjective,
    quests: &[GeneratedQuest],
    parent: Option<&str>,
    arc: Option<&str>,
) -> bool {
    use super::quests_delivery::normalized_name;
    let QuestObjective::RetrieveMemento { item_label, .. } = objective else {
        return false;
    };
    let label = normalized_name(item_label);
    quests.iter().any(|quest| {
        quest.status == QuestStatus::Completed
            && (parent == Some(quest.id.as_str()) || arc.is_some_and(|arc| quest.arc_id.as_deref() == Some(arc)))
            && matches!(&quest.objective, QuestObjective::RetrieveMemento { item_label, .. } if label == normalized_name(item_label))
    })
}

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
        #[serde(default, skip_serializing_if = "Option::is_none")]
        equipment_template: Option<GeneratedItemTemplate>,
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
    ReviveDelver {
        actor_id: String,
        actor_name: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        delver: Option<Box<RescuedDelver>>,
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
        #[serde(default, skip_serializing_if = "Option::is_none")]
        destination: Option<DeliveryDestination>,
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

/// Builds item definitions for all posted/active/completed quest items so they
/// hydrate onto `ContentPack` idempotently.
pub(super) fn quest_item_definitions(
    quests: &[GeneratedQuest],
    content: &ContentPack,
) -> Vec<ItemDefinition> {
    quests
        .iter()
        .filter_map(|quest| quest_item_definition(quest, content))
        .collect()
}

pub(super) fn bounty_trophy_label(quarry: &str, label: &str) -> String {
    let label = humanize_label(label, "");
    let key = normalized_name(&label);
    if !label.contains(['<', '>']) && !key.is_empty() && key != normalized_name(quarry) {
        return label;
    }
    let quarry = quarry.trim();
    let name = match quarry.get(..4) {
        Some(prefix) if prefix.eq_ignore_ascii_case("the ") => quarry[4..].trim(),
        _ => quarry,
    };
    format!("{name} Trophy")
}

impl GeneratedWorld {
    pub(crate) fn repair_bounty_trophies(&mut self, content: &mut ContentPack) {
        for quest in &mut self.quests {
            let QuestObjective::AvengeFoe {
                quarry_name,
                trophy_label,
                ..
            } = &mut quest.objective
            else {
                continue;
            };
            let label = bounty_trophy_label(quarry_name, trophy_label);
            if label == *trophy_label {
                continue;
            }
            *trophy_label = label;
            let Some(trophy) = quest_item_definition(quest, content) else {
                continue;
            };
            let floor_items = self
                .floors
                .get_mut(&quest.target_floor)
                .into_iter()
                .flat_map(|floor| &mut floor.items);
            for item in floor_items
                .chain(&mut content.items)
                .filter(|item| item.id == trophy.id)
            {
                item.label.clone_from(&trophy.label);
                item.aliases.clone_from(&trophy.aliases);
            }
        }
    }
}

pub(super) fn quest_item_definition(
    quest: &GeneratedQuest,
    content: &ContentPack,
) -> Option<ItemDefinition> {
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
        QuestObjective::InvestigateSite { .. } | QuestObjective::ReviveDelver { .. } => {
            return None;
        }
    };
    let lower = item_label.to_ascii_lowercase();
    let mut aliases = vec![lower.clone()];
    if let Some(first) = lower.split_whitespace().next()
        && first != lower
    {
        aliases.push(first.to_string());
    }
    let mut item = ItemDefinition {
        id: item_id.clone(),
        label: item_label.clone(),
        aliases,
        description: item_description.clone(),
        kind: ItemKind::Misc,
        tags: vec![QUEST_ITEM_TAG.to_string()],
        value: None,
        ..Default::default()
    };
    if let QuestObjective::RetrieveMemento {
        equipment_template: Some(template),
        ..
    } = quest.objective
    {
        let blueprint = GeneratedItemBlueprint {
            name: item_label.clone(),
            description: item_description.clone(),
            template,
        };
        let mut gear =
            materialize_equipment(item_id, &blueprint, quest.target_floor, false, content);
        gear.aliases = item.aliases;
        gear.tags.push(QUEST_ITEM_TAG.to_string());
        item = gear;
    }
    Some(item)
}

pub fn quest_kind_str(quest: &GeneratedQuest) -> &'static str {
    match &quest.objective {
        QuestObjective::GatherItems { .. } => "gathering",
        QuestObjective::RetrieveMemento { .. } => "memento",
        QuestObjective::AvengeFoe { .. } => "vendetta",
        QuestObjective::InvestigateSite { .. } => "investigation",
        QuestObjective::ReviveDelver { .. } => "rescue",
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
        QuestObjective::ReviveDelver { actor_id, .. } => {
            state
                .generated_world
                .delver_revival_counts
                .get(actor_id)
                .copied()
                .unwrap_or(0)
                > 0
        }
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
                "Gather {required_count} {item_label} {origin} Floor {}.",
                quest.target_floor
            )
        }
        QuestObjective::RetrieveMemento { item_label, .. } => {
            format!("Recover {item_label} on Floor {}.", quest.target_floor)
        }
        QuestObjective::AvengeFoe {
            quarry_name,
            trophy_label,
            ..
        } => format!(
            "Slay {quarry_name} on Floor {} and claim {trophy_label}.",
            quest.target_floor
        ),
        QuestObjective::InvestigateSite { sites, .. } => format!(
            "Examine {} marked sites on Floor {}.",
            sites.len().max(1),
            quest.target_floor
        ),
        QuestObjective::ReviveDelver { actor_name, .. } => format!(
            "Recover {actor_name}'s body from Floor {} and have them revived at a surface altar.",
            quest.target_floor
        ),
        QuestObjective::DeliverParcel {
            parcel_label,
            recipient_name,
            destination,
            ..
        } => format!(
            "Collect {parcel_label} from {recipient_name} on Floor {} and deliver it to {}.",
            quest.target_floor,
            destination_label(destination.as_ref())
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
        QuestObjective::ReviveDelver {
            actor_id,
            actor_name,
            ..
        } => super::quests_rescue::progress_text(state, quest.status, actor_id, actor_name),
        QuestObjective::DeliverParcel {
            parcel_item_id,
            parcel_label,
            recipient_name,
            destination,
            ..
        } => {
            let destination = destination_label(destination.as_ref());
            if quest.status == QuestStatus::Completed {
                format!("{parcel_label} delivered to {destination}")
            } else if state.has_item(parcel_item_id) {
                format!("Deliver {parcel_label} to {destination}")
            } else {
                format!(
                    "Pick up {parcel_label} from {recipient_name} (Floor {})",
                    quest.target_floor
                )
            }
        }
    }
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
