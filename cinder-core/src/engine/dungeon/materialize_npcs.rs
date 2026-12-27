use super::materialize::non_empty;
use super::spec::{GeneratedNpcFlavor, GeneratedStoryChoice};
use crate::content::types::{
    ActorCapability, ActorDefinition, ActorPromptContext, Condition, ContentPack, Interaction,
    PackMessage, ShopListing, WorldEffect,
};
use crate::engine::narrative::NarrativeLineKind;
use std::collections::BTreeMap;

pub(super) fn build_wandering_npc(
    floor: u32,
    room_id: &str,
    npc: &GeneratedNpcFlavor,
    merchant_stock_ids: &[String],
    content: &ContentPack,
) -> ActorDefinition {
    let actor_id = format!("floor_{floor}_npc");
    let mut initial_stats = BTreeMap::new();
    initial_stats.insert(content.settings.combat.health_stat_id.clone(), 30);
    let name = non_empty(&npc.name, "Wandering Delver");
    let greeting = non_empty(
        &npc.greeting,
        "Stay sharp down here, adventurer. Watch for elemental weaknesses.",
    );

    let mut tags = vec!["npc".to_string(), format!("floor_{floor}")];
    let memory_id = npc
        .recurring_id
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(|s| s.to_ascii_lowercase());
    if let Some(ref recurring_id) = memory_id {
        tags.push(recurring_id.clone());
    }
    let canonical_id = memory_id.as_deref().unwrap_or(actor_id.as_str());

    let mut interactions = vec![Interaction {
        id: "greet".to_string(),
        label: format!("Speak with {name}"),
        lines: vec![PackMessage::styled(
            NarrativeLineKind::Speech,
            format!("{name}: \"{greeting}\""),
        )],
        repeatable: true,
        ..Default::default()
    }];
    for (index, choice) in npc.choices.iter().take(2).enumerate() {
        if let Some(interaction) = build_story_choice_interaction(
            floor,
            index,
            &actor_id,
            canonical_id,
            &name,
            choice,
            content,
        ) {
            interactions.push(interaction);
        }
    }

    let inspect_text = non_empty(
        &npc.inspect_text,
        "A weathered dungeon explorer resting by lantern light.",
    );
    let mut actor = ActorDefinition {
        id: actor_id,
        name,
        room_id: room_id.to_string(),
        level: floor,
        profiles: npc
            .profiles
            .iter()
            .filter(|profile_id| {
                content
                    .actor_profile(profile_id)
                    .is_some_and(|profile| profile.combat.is_none())
            })
            .cloned()
            .collect(),
        initial_stats,
        tags,
        appearance: Some(inspect_text.clone()),
        memory_id,
        inspect_text,
        prompt_context: ActorPromptContext {
            character_notes: npc.persona_notes.clone(),
            response_notes: vec![
                "Speak briefly and warmly in 1-2 sentences like a fellow dungeon explorer."
                    .to_string(),
            ],
            ..Default::default()
        },
        interactions,
        ..Default::default()
    };
    content.apply_actor_profiles(&mut actor);
    if actor.has_capability(ActorCapability::Merchant) {
        actor
            .shop_inventory
            .extend(merchant_stock_ids.iter().map(|item_id| ShopListing {
                item_id: item_id.clone(),
                price: None,
                when: Vec::new(),
            }));
    }
    actor
}

fn build_story_choice_interaction(
    floor: u32,
    index: usize,
    npc_actor_id: &str,
    canonical_npc_id: &str,
    npc_name: &str,
    choice: &GeneratedStoryChoice,
    content: &ContentPack,
) -> Option<Interaction> {
    let label = choice.label.trim();
    if label.is_empty() {
        return None;
    }

    let id = non_empty(&choice.id, &format!("choice_{floor}_{index}"));
    let flag = non_empty(&choice.story_flag, &format!("floor_{floor}_{id}"));
    let mut when = vec![Condition::Not(Box::new(Condition::StoryVar(flag.clone())))];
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
        key: format!("choice_memory:{canonical_npc_id}:{flag}"),
        value: deed,
        messages: Vec::new(),
    });

    if let Some(cost_item) = choice
        .cost_item
        .as_deref()
        .map(str::trim)
        .filter(|id| !id.is_empty() && content.item(id).is_some())
    {
        when.push(Condition::Carries(cost_item.to_string()));
        effects.push(WorldEffect::ConsumeItem {
            item_id: cost_item.to_string(),
        });
    }
    if let Some(reward_item) = choice
        .reward_item
        .as_deref()
        .map(str::trim)
        .filter(|id| !id.is_empty() && content.item(id).is_some())
    {
        effects.push(WorldEffect::AcquireItem {
            item_id: reward_item.to_string(),
            from_actor_id: Some(npc_actor_id.to_string()),
        });
    }
    if let Some(gold) = choice.reward_gold.filter(|&gold| gold > 0)
        && let Some(currency) = content.settings.currency.as_ref()
    {
        effects.push(WorldEffect::AdjustActorStat {
            actor_id: content.settings.combat.player_actor_id.clone(),
            stat: currency.stat_id.clone(),
            delta: gold.min(100),
        });
    }
    if choice.join_as_ally {
        effects.push(WorldEffect::ConvertActorToAlly {
            actor_id: npc_actor_id.to_string(),
            follows_player: true,
            messages: Vec::new(),
        });
    }

    let response = non_empty(
        &choice.response_line,
        &format!("{npc_name} nods solemnly and remembers your choice."),
    );
    Some(Interaction {
        id,
        label: label.to_string(),
        when,
        lines: vec![PackMessage::styled(NarrativeLineKind::Narration, response)],
        effects,
        ..Default::default()
    })
}
