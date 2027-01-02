use super::quests::{QuestObjective, QuestReward};
use crate::content::types::{ContentPack, ItemKind};

pub(super) fn compute_floor_reward(
    target_floor: u32,
    objective: &QuestObjective,
    content: &ContentPack,
) -> QuestReward {
    let f = target_floor.max(1) as i32;
    let bonus = match objective {
        QuestObjective::AvengeFoe { .. } | QuestObjective::ReviveDelver { .. } => 20,
        QuestObjective::RetrieveMemento { .. } | QuestObjective::InvestigateSite { .. } => 10,
        QuestObjective::DeliverParcel { .. } | QuestObjective::GatherItems { .. } => 0,
    };
    let gold = 35 + f * 20 + bonus;
    let xp = 25 + target_floor.max(1) * 18 + (bonus as u32);
    let reward_item_id = pick_supply_reward_item(content, target_floor);
    QuestReward {
        gold,
        xp,
        reward_item_id,
    }
}

fn pick_supply_reward_item(content: &ContentPack, target_floor: u32) -> Option<String> {
    let potions: Vec<&str> = content
        .items
        .iter()
        .filter(|item| item.kind == ItemKind::Potion && !item.tags.iter().any(|t| t == "generated"))
        .map(|item| item.id.as_str())
        .collect();
    if potions.is_empty() {
        return None;
    }
    Some(potions[(target_floor as usize) % potions.len()].to_string())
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
