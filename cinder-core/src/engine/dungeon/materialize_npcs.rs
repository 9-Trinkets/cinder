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

    let mut interactions = Vec::new();
    for (index, choice) in npc
        .choices
        .iter()
        .filter(|choice| choice.has_mechanical_outcome())
        .take(2)
        .enumerate()
    {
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
    let mut character_notes = npc.persona_notes.clone();
    character_notes.push(format!("Opening conversational context: {greeting}"));
    character_notes.extend(
        npc.choices
            .iter()
            .filter(|choice| !choice.has_mechanical_outcome())
            .filter_map(|choice| {
                let response = choice.response_line.trim();
                (!response.is_empty()).then(|| response.to_string())
            }),
    );
    let profiles = resolve_npc_profiles(npc, canonical_id, content);
    let mut actor = ActorDefinition {
        id: actor_id,
        name,
        room_id: room_id.to_string(),
        level: floor,
        profiles,
        initial_stats: BTreeMap::new(),
        tags,
        appearance: Some(inspect_text.clone()),
        memory_id,
        inspect_text,
        prompt_context: ActorPromptContext {
            character_notes,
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
    actor
        .initial_stats
        .entry(content.settings.combat.health_stat_id.clone())
        .or_insert(30);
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

fn resolve_npc_profiles(
    npc: &GeneratedNpcFlavor,
    canonical_id: &str,
    content: &ContentPack,
) -> Vec<String> {
    let mut profiles: Vec<String> = npc
        .profiles
        .iter()
        .filter(|profile_id| {
            content
                .actor_profile(profile_id)
                .is_some_and(|profile| profile.combat.is_none())
        })
        .cloned()
        .collect();
    let is_merchant = profiles.iter().any(|profile_id| {
        content
            .actor_profile(profile_id)
            .is_some_and(|profile| profile.capabilities.contains(&ActorCapability::Merchant))
    });
    let has_delver = profiles.iter().any(|profile_id| {
        content.actor_profile(profile_id).is_some_and(|profile| {
            profile
                .capabilities
                .contains(&ActorCapability::DungeonDelver)
        })
    });
    if !is_merchant
        && !has_delver
        && let Some(delver_profile_id) = select_delver_profile_id(content, canonical_id)
    {
        profiles.push(delver_profile_id);
    }
    profiles
}

fn select_delver_profile_id(content: &ContentPack, canonical_id: &str) -> Option<String> {
    let delvers = content.actor_profiles_with_capability(ActorCapability::DungeonDelver);
    if delvers.is_empty() {
        return None;
    }
    let hash = canonical_id.bytes().fold(0usize, |acc, b| {
        acc.wrapping_mul(31).wrapping_add(b as usize)
    });
    Some(delvers[hash % delvers.len()].id.clone())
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

    let mut response = non_empty(
        &choice.response_line,
        &format!("{npc_name} nods solemnly and remembers your choice."),
    );
    if let Some(gold) = choice.reward_gold.filter(|&gold| gold > 0)
        && let Some(currency) = content.settings.currency.as_ref()
    {
        response.push_str(&format!("\n\nYou receive {gold} {}.", currency.label));
    }
    Some(Interaction {
        id,
        label: label.to_string(),
        when,
        lines: vec![PackMessage::styled(NarrativeLineKind::Narration, response)],
        effects,
        ..Default::default()
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::content::loader::load_named_pack;
    use crate::engine::effects::{EffectContext, apply_world_effects_strict};
    use crate::engine::state::WorldState;
    use crate::engine::test_fixtures::minimal_test_pack;

    fn npc_with_choices(choices: Vec<GeneratedStoryChoice>) -> GeneratedNpcFlavor {
        GeneratedNpcFlavor {
            recurring_id: None,
            name: "Bram the Tinker".to_string(),
            inspect_text: "A soot-streaked tinker.".to_string(),
            greeting: "The seals shift when the guardians wake.".to_string(),
            persona_notes: vec!["Knows the lower tunnels.".to_string()],
            choices,
            profiles: Vec::new(),
            merchant_stock: Vec::new(),
        }
    }

    #[test]
    fn generated_npc_keeps_dialogue_in_conversation_and_only_materializes_mechanics() {
        let content = minimal_test_pack();
        let npc = npc_with_choices(vec![
            GeneratedStoryChoice {
                id: "ask_seals".to_string(),
                label: "Ask about the shifting seals".to_string(),
                response_line: "Each guardian carries part of the old key.".to_string(),
                ..Default::default()
            },
            GeneratedStoryChoice {
                id: "join".to_string(),
                label: "Invite Bram to join".to_string(),
                join_as_ally: true,
                ..Default::default()
            },
        ]);

        let actor = build_wandering_npc(2, "lounge", &npc, &[], &content);

        assert_eq!(actor.interactions.len(), 1);
        assert_eq!(actor.interactions[0].id, "join");
        assert!(
            actor
                .prompt_context
                .character_notes
                .iter()
                .any(|note| note.contains("guardian") && note.contains("old key"))
        );
        assert!(
            actor
                .prompt_context
                .character_notes
                .iter()
                .any(|note| note.contains("seals shift"))
        );
    }

    #[test]
    fn generated_exchange_applies_and_reports_its_gold_reward() {
        let content = load_named_pack("lyra", None).expect("Lyra pack");
        let npc = npc_with_choices(vec![GeneratedStoryChoice {
            id: "share_tonic".to_string(),
            label: "Share a Herb Draught".to_string(),
            response_line: "Bram accepts the draught.".to_string(),
            cost_item: Some("herb_draught".to_string()),
            reward_gold: Some(20),
            ..Default::default()
        }]);
        let actor = build_wandering_npc(2, "lounge", &npc, &[], &content);
        let exchange = actor.interactions.first().expect("exchange");
        let mut state = WorldState::new(&content);
        let starting_gold = state.actor_stat("player", "gold");
        let starting_draughts = state.item_count("herb_draught");

        apply_world_effects_strict(
            &mut state,
            &content,
            &exchange.effects,
            EffectContext::stage(),
            None,
        )
        .expect("exchange effects");

        assert_eq!(state.actor_stat("player", "gold"), starting_gold + 20);
        assert_eq!(state.item_count("herb_draught"), starting_draughts - 1);
        assert!(
            exchange
                .lines
                .iter()
                .any(|line| line.text().contains("You receive 20 Gold."))
        );
    }
}
