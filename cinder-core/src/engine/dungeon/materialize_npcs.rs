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
    choice_reward_ids: &[Option<String>],
    content: &ContentPack,
) -> ActorDefinition {
    let raw_name = non_empty(&npc.name, "Wandering Delver");
    let (actor_id, existing) = resolve_persistent_npc_identity(npc, &raw_name, content);
    let name = existing
        .map(|actor| actor.name.clone())
        .filter(|existing_name| !existing_name.trim().is_empty())
        .unwrap_or(raw_name);
    let greeting = non_empty(
        &npc.greeting,
        "Stay sharp down here, adventurer. Watch for elemental weaknesses.",
    );

    let mut tags = existing
        .map(|actor| actor.tags.clone())
        .unwrap_or_else(|| vec!["npc".to_string()]);
    let floor_tag = format!("floor_{floor}");
    if !tags.iter().any(|tag| tag == &floor_tag) {
        tags.push(floor_tag);
    }

    let interactions: Vec<Interaction> = npc
        .choices
        .iter()
        .enumerate()
        .filter(|(_, choice)| choice.has_mechanical_outcome())
        .filter_map(|(index, choice)| {
            let reward_id = choice_reward_ids.get(index).and_then(|id| id.as_deref());
            build_story_choice_interaction(
                floor, index, &actor_id, &name, choice, reward_id, content,
            )
        })
        .take(2)
        .collect();

    let inspect_text = non_empty(
        &npc.inspect_text,
        existing
            .map(|actor| actor.inspect_text.as_str())
            .unwrap_or("A weathered dungeon explorer resting by lantern light."),
    );
    let mut character_notes = merge_character_notes(existing, npc, &greeting);
    character_notes.extend(
        npc.choices
            .iter()
            .filter(|choice| !choice.has_mechanical_outcome())
            .filter_map(|choice| {
                let response = choice.response_line.trim();
                (!response.is_empty()).then(|| response.to_string())
            }),
    );
    let profiles = resolve_npc_profiles(npc, existing, &actor_id, content);
    let level = existing.map_or(floor, |actor| floor.max(actor.level));
    let mut actor = ActorDefinition {
        id: actor_id,
        name,
        room_id: room_id.to_string(),
        level,
        profiles,
        initial_stats: BTreeMap::new(),
        tags,
        appearance: Some(inspect_text.clone()),
        memory_id: None,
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

/// Resolves a stable, world-wide actor id for a generated dungeon NPC.
/// If `npc.actor_id` (or the normalized `npc_<name>` slug) matches an existing
/// generated dungeon NPC, that exact actor is relocated instead of cloned.
fn resolve_persistent_npc_identity<'a>(
    npc: &GeneratedNpcFlavor,
    name: &str,
    content: &'a ContentPack,
) -> (String, Option<&'a ActorDefinition>) {
    if let Some(requested) = npc
        .actor_id
        .as_deref()
        .map(normalize_npc_slug)
        .filter(|slug| !slug.is_empty())
    {
        if let Some(actor) = find_generated_npc(content, &requested) {
            return (actor.id.clone(), Some(actor));
        }
        let prefixed = ensure_npc_prefix(&requested);
        if let Some(actor) = find_generated_npc(content, &prefixed) {
            return (actor.id.clone(), Some(actor));
        }
        return (unique_non_static_id(&prefixed, content), None);
    }

    let slug = normalize_npc_slug(name);
    let candidate = ensure_npc_prefix(if slug.is_empty() { "delver" } else { &slug });
    if let Some(actor) = find_generated_npc(content, &candidate) {
        return (actor.id.clone(), Some(actor));
    }
    (unique_non_static_id(&candidate, content), None)
}

fn find_generated_npc<'a>(content: &'a ContentPack, id: &str) -> Option<&'a ActorDefinition> {
    content.actor(id).filter(|actor| {
        !content.is_player_actor(&actor.id) && !actor.attackable && is_generated_npc(actor)
    })
}

fn is_generated_npc(actor: &ActorDefinition) -> bool {
    actor.id.starts_with("npc_") || actor.tags.iter().any(|tag| tag.starts_with("floor_"))
}

fn unique_non_static_id(base: &str, content: &ContentPack) -> String {
    if content.actor(base).is_none() {
        return base.to_string();
    }
    let mut suffix = 2u32;
    loop {
        let candidate = format!("{base}_{suffix}");
        if content.actor(&candidate).is_none() {
            return candidate;
        }
        suffix += 1;
    }
}

fn ensure_npc_prefix(slug: &str) -> String {
    if slug.starts_with("npc_") {
        slug.to_string()
    } else {
        format!("npc_{slug}")
    }
}

fn normalize_npc_slug(raw: &str) -> String {
    let mut slug = String::new();
    let mut prev_sep = false;
    for ch in raw.trim().chars() {
        if ch.is_ascii_alphanumeric() {
            slug.push(ch.to_ascii_lowercase());
            prev_sep = false;
        } else if !prev_sep && !slug.is_empty() {
            slug.push('_');
            prev_sep = true;
        }
    }
    slug.trim_matches('_').to_string()
}

fn merge_character_notes(
    existing: Option<&ActorDefinition>,
    npc: &GeneratedNpcFlavor,
    greeting: &str,
) -> Vec<String> {
    let mut notes = Vec::new();
    if let Some(prior) = existing {
        for note in &prior.prompt_context.character_notes {
            if !note.starts_with("Opening conversational context:")
                && !notes.iter().any(|n| n == note)
            {
                notes.push(note.clone());
            }
        }
    }
    for note in &npc.persona_notes {
        let trimmed = note.trim();
        if !trimmed.is_empty() && !notes.iter().any(|n| n == trimmed) {
            notes.push(trimmed.to_string());
        }
    }
    if notes.len() > 6 {
        let drain_count = notes.len() - 6;
        notes.drain(0..drain_count);
    }
    notes.push(format!("Opening conversational context: {greeting}"));
    notes
}

fn resolve_npc_profiles(
    npc: &GeneratedNpcFlavor,
    existing: Option<&ActorDefinition>,
    canonical_id: &str,
    content: &ContentPack,
) -> Vec<String> {
    // Preserve an existing persistent NPC's established profile(s) when they
    // relocate deeper into the Labyrinth.
    if let Some(prior) = existing
        && !prior.profiles.is_empty()
    {
        return prior.profiles.clone();
    }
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
    if validated_cost.is_none()
        && validated_reward.is_none()
        && gold_reward.is_none()
        && !choice.join_as_ally
    {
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
        key: format!("choice_memory:{actor_id}:{flag}"),
        value: deed,
        messages: Vec::new(),
    });

    if let Some(cost_item) = validated_cost {
        when.push(Condition::Carries(cost_item.clone()));
        effects.push(WorldEffect::ConsumeItem { item_id: cost_item });
    }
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
    }
    if choice.join_as_ally {
        effects.push(WorldEffect::ConvertActorToAlly {
            actor_id: actor_id.to_string(),
            follows_player: true,
            messages: Vec::new(),
        });
    }

    let mut response = non_empty(
        &choice.response_line,
        &format!("{npc_name} nods solemnly and remembers your choice."),
    );
    if let Some(gold) = gold_reward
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

fn resolve_pack_item_id(raw: Option<&str>, content: &ContentPack) -> Option<Option<String>> {
    let Some(trimmed) = raw.map(str::trim).filter(|s| !s.is_empty()) else {
        return Some(None);
    };
    content.item(trimmed).map(|_| Some(trimmed.to_string()))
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
            actor_id: None,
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

        let actor = build_wandering_npc(2, "lounge", &npc, &[], &[], &content);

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
        let actor = build_wandering_npc(2, "lounge", &npc, &[], &[], &content);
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
