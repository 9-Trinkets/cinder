use super::materialize::non_empty;
use super::spec::GeneratedStoryChoice;
use crate::content::types::{
    Condition, ContentPack, Interaction, PackMessage, PathCondition, WorldEffect,
};
use crate::engine::narrative::NarrativeLineKind;

pub(super) fn build_story_choice_interaction(
    floor: u32,
    index: usize,
    actor_id: &str,
    npc_name: &str,
    choice: &GeneratedStoryChoice,
    generated_reward_id: Option<&str>,
    content: &ContentPack,
) -> Option<Interaction> {
    let label = choice.label.trim();
    if label.is_empty() {
        return None;
    }

    let validated_cost = resolve_pack_item_id(choice.cost_item.as_deref(), content)?;
    let validated_reward = match generated_reward_id {
        Some(id) => Some(id.to_string()),
        None => resolve_pack_item_id(choice.reward_item.as_deref(), content)?,
    };
    let gold_reward = choice
        .reward_gold
        .filter(|&gold| gold > 0)
        .filter(|_| content.settings.currency.is_some());
    let gold_cost = resolve_choice_gold_cost(choice, gold_reward, content)?;
    if validated_cost.is_none()
        && gold_cost.is_none()
        && label_claims_unbacked_currency_cost(label, content)
    {
        return None;
    }
    let has_other_reward =
        validated_reward.is_some() || gold_reward.is_some() || choice.join_as_ally;
    if !has_other_reward && !choice.reveal_floor_map {
        return None;
    }

    let id = non_empty(&choice.id, &format!("choice_{floor}_{index}"));
    let flag = non_empty(&choice.story_flag, &format!("floor_{floor}_{id}"));
    let map_flag = format!("floor_{floor}_map_revealed");
    let mut when = vec![Condition::Not(Box::new(Condition::StoryVar(flag.clone())))];
    if choice.reveal_floor_map && !has_other_reward {
        when.push(Condition::Not(Box::new(Condition::StoryVar(
            map_flag.clone(),
        ))));
    }
    let mut effects = vec![WorldEffect::SetStoryVar {
        key: flag.clone(),
        value: "true".to_string(),
        messages: Vec::new(),
    }];

    let deed = non_empty(&choice.deed_summary, &format!("{label} ({npc_name})"));
    effects.push(WorldEffect::SetStoryVar {
        key: format!("choice_deed:{flag}"),
        value: deed.clone(),
        messages: Vec::new(),
    });
    effects.push(WorldEffect::SetStoryVar {
        key: format!("choice_memory:{actor_id}:{flag}"),
        value: deed,
        messages: Vec::new(),
    });

    let mut lines = Vec::new();
    let display_label = append_choice_costs(
        label,
        npc_name,
        validated_cost,
        gold_cost,
        content,
        &mut when,
        &mut effects,
        &mut lines,
    );

    let response = non_empty(&choice.response_line, "I appreciate it. Stay sharp ahead.");
    lines.push(PackMessage::Styled {
        kind: NarrativeLineKind::Speech,
        text: response,
        speaker: Some(actor_id.to_string()),
        target: None,
    });

    append_choice_rewards(
        floor,
        actor_id,
        npc_name,
        choice,
        validated_reward,
        gold_reward,
        map_flag,
        content,
        &mut effects,
        &mut lines,
    );

    Some(Interaction {
        id,
        label: display_label,
        when,
        lines,
        effects,
        ..Default::default()
    })
}

fn resolve_choice_gold_cost(
    choice: &GeneratedStoryChoice,
    gold_reward: Option<i32>,
    content: &ContentPack,
) -> Option<Option<i32>> {
    let raw_cost = choice
        .cost_gold
        .filter(|&gold| gold > 0)
        .or_else(|| choice.reward_gold.filter(|&gold| gold < 0).map(i32::abs));
    let Some(cost) = raw_cost else {
        return Some(None);
    };
    if content.settings.currency.is_none() || gold_reward.is_some() {
        return None;
    }
    Some(Some(cost.min(150)))
}

fn label_claims_unbacked_currency_cost(label: &str, content: &ContentPack) -> bool {
    let Some(currency) = content.settings.currency.as_ref() else {
        return false;
    };
    let lower = label.to_ascii_lowercase();
    let currency_word = currency.label.to_ascii_lowercase();
    let mentions_currency = lower.contains(&currency_word) || lower.contains(&currency.stat_id);
    mentions_currency
        && (lower.contains("trade ")
            || lower.contains("pay ")
            || lower.contains("buy ")
            || lower.contains("spend "))
}

#[allow(clippy::too_many_arguments)]
fn append_choice_costs(
    label: &str,
    npc_name: &str,
    validated_cost: Option<String>,
    gold_cost: Option<i32>,
    content: &ContentPack,
    when: &mut Vec<Condition>,
    effects: &mut Vec<WorldEffect>,
    lines: &mut Vec<PackMessage>,
) -> String {
    if let Some(cost_item) = validated_cost {
        let cost_label = content.item_label(&cost_item).to_string();
        when.push(Condition::Carries(cost_item.clone()));
        effects.push(WorldEffect::RemoveItem {
            item_id: cost_item,
            count: 1,
            message: String::new(),
        });
        lines.push(PackMessage::styled(
            NarrativeLineKind::Narration,
            format!("You hand {cost_label} to {npc_name}."),
        ));
    }
    if let Some(cost) = gold_cost
        && let Some(currency) = content.settings.currency.as_ref()
    {
        let player_id = content.settings.combat.player_actor_id.clone();
        when.push(Condition::Path(PathCondition {
            path: format!("actor_stats.{player_id}.{}", currency.stat_id),
            operator: "gte".to_string(),
            value: serde_json::json!(cost),
        }));
        effects.push(WorldEffect::AdjustActorStat {
            actor_id: player_id,
            stat: currency.stat_id.clone(),
            delta: -cost,
        });
        lines.push(PackMessage::styled(
            NarrativeLineKind::Narration,
            format!("You hand {cost} {} to {npc_name}.", currency.label),
        ));
        if !label.contains(&cost.to_string()) {
            return format!("{label} · {cost} {}", currency.label);
        }
    }
    label.to_string()
}

#[allow(clippy::too_many_arguments)]
fn append_choice_rewards(
    floor: u32,
    actor_id: &str,
    npc_name: &str,
    choice: &GeneratedStoryChoice,
    validated_reward: Option<String>,
    gold_reward: Option<i32>,
    map_flag: String,
    content: &ContentPack,
    effects: &mut Vec<WorldEffect>,
    lines: &mut Vec<PackMessage>,
) {
    if let Some(reward_item) = validated_reward {
        effects.push(WorldEffect::AcquireItem {
            item_id: reward_item,
            from_actor_id: Some(actor_id.to_string()),
        });
    }
    if let Some(gold) = gold_reward
        && let Some(currency) = content.settings.currency.as_ref()
    {
        effects.push(WorldEffect::AdjustActorStat {
            actor_id: content.settings.combat.player_actor_id.clone(),
            stat: currency.stat_id.clone(),
            delta: gold.min(100),
        });
        lines.push(PackMessage::styled(
            NarrativeLineKind::Narration,
            format!("You receive {gold} {}.", currency.label),
        ));
    }
    if choice.reveal_floor_map {
        effects.push(WorldEffect::SetStoryVar {
            key: map_flag,
            value: "true".to_string(),
            messages: Vec::new(),
        });
        lines.push(PackMessage::styled(
            NarrativeLineKind::Narration,
            format!("The full layout of Floor {floor} is now charted on your map."),
        ));
    }
    if choice.join_as_ally {
        effects.push(WorldEffect::ConvertActorToAlly {
            actor_id: actor_id.to_string(),
            follows_player: true,
            messages: Vec::new(),
        });
        lines.push(PackMessage::styled(
            NarrativeLineKind::Narration,
            format!("{npc_name} joins your party."),
        ));
    }
}

fn resolve_pack_item_id(raw: Option<&str>, content: &ContentPack) -> Option<Option<String>> {
    let Some(trimmed) = raw.map(str::trim).filter(|s| !s.is_empty()) else {
        return Some(None);
    };
    content.item(trimmed).map(|_| Some(trimmed.to_string()))
}
