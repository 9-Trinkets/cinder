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
        label: label.to_string(),
        when,
        lines,
        effects,
        ..Default::default()
    })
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

#[cfg(test)]
#[path = "materialize_npcs_tests.rs"]
mod tests;
