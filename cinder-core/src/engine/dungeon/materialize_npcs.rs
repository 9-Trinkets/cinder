use super::materialize::non_empty;
use super::materialize_npc_choices::build_story_choice_interaction;
use super::spec::GeneratedNpcFlavor;
use crate::content::types::{
    ActorCapability, ActorDefinition, ActorPromptContext, ContentPack, Interaction, PackMessage,
    ShopListing, WorldEffect,
};
use crate::engine::narrative::NarrativeLineKind;
use crate::engine::state::{ActorStance, WorldState};
use std::collections::BTreeMap;

pub(crate) const RECRUIT_INTERACTION_ID: &str = "recruit_to_party";
const RECRUITMENT_LINE_KEY: &str = "recruitment_line";

/// Dynamic `Invite to Party` interaction offered automatically on any living,
/// non-hostile, unrecruited combat-capable dungeon NPC (`DungeonDelver`).
pub(crate) fn dynamic_recruitment_interactions_for_actor(
    content: &ContentPack,
    state: &WorldState,
    actor: &ActorDefinition,
) -> Vec<Interaction> {
    if content.settings.player_party().is_none()
        || content.is_player_actor(&actor.id)
        || actor.attackable
        || actor.is_offstage()
        || !actor.has_capability(ActorCapability::DungeonDelver)
        || state.follows_player(&actor.id)
        || matches!(
            state.stance(&actor.id),
            ActorStance::Allied | ActorStance::Hostile
        )
        || state.actor_is_defeated(&actor.id, &content.settings.combat.health_stat_id)
        || super::recovery::is_actor_currently_fallen(state, &actor.id)
    {
        return Vec::new();
    }
    let label = content
        .render_message("ui.recruit_to_party", &[])
        .unwrap_or_else(|| "Invite to Party".to_string());
    let acceptance = actor
        .game_data
        .get(RECRUITMENT_LINE_KEY)
        .cloned()
        .or_else(|| content.render_message("party.recruit_acceptance", &[]))
        .unwrap_or_else(|| "I'll join you. We'll watch each other's backs down there.".to_string());
    let joined_line = content
        .render_message("party.actor_joined", &[("actor", actor.name.as_str())])
        .unwrap_or_else(|| format!("{} joins your party.", actor.name));
    vec![Interaction {
        id: RECRUIT_INTERACTION_ID.to_string(),
        label,
        aliases: vec![
            "invite".to_string(),
            "recruit".to_string(),
            "join party".to_string(),
            "invite to party".to_string(),
        ],
        when: Vec::new(),
        lines: vec![
            PackMessage::Styled {
                kind: NarrativeLineKind::Speech,
                text: acceptance,
                speaker: Some(actor.id.clone()),
                target: None,
            },
            PackMessage::styled(NarrativeLineKind::Narration, joined_line),
        ],
        effects: vec![
            WorldEffect::ConvertActorToAlly {
                actor_id: actor.id.clone(),
                follows_player: true,
                messages: Vec::new(),
            },
            WorldEffect::SetStoryVar {
                key: format!("choice_memory:{}:joined_party", actor.id),
                value: "Joined the adventurer's party to delve deeper together.".to_string(),
                messages: Vec::new(),
            },
        ],
        repeatable: false,
    }]
}

pub(super) fn build_floor_npc(
    floor: u32,
    room_id: &str,
    npc: &GeneratedNpcFlavor,
    merchant_stock_ids: &[String],
    choice_reward_ids: &[Option<String>],
    content: &ContentPack,
    quest_actor_id: Option<&str>,
) -> ActorDefinition {
    let raw_name = non_empty(&npc.name, "Wandering Delver");
    let ((actor_id, existing), parsed_name, parsed_title) = match quest_actor_id {
        Some(id) => ((id.to_string(), None), raw_name, npc.title.clone()),
        None => {
            let (name, title) = split_name_and_title(&raw_name, npc.title.as_deref());
            (
                resolve_persistent_npc_identity(npc, &name, content),
                name,
                title,
            )
        }
    };
    let name = existing
        .map(|actor| actor.name.clone())
        .filter(|existing_name| !existing_name.trim().is_empty())
        .unwrap_or(parsed_name);
    let title = existing
        .and_then(|actor| actor.title.clone())
        .filter(|existing_title| !existing_title.trim().is_empty())
        .or(parsed_title);
    let aliases = merge_npc_aliases(existing, &name, title.as_deref());
    let greeting = npc.greeting.trim();
    let greeting = if greeting.is_empty() && quest_actor_id.is_none() {
        "Stay sharp down here, adventurer. Watch for elemental weaknesses."
    } else {
        greeting
    };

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
    let mut character_notes = merge_character_notes(existing, npc, title.as_deref(), greeting);
    character_notes.extend(
        npc.choices
            .iter()
            .filter(|choice| !choice.has_mechanical_outcome())
            .filter_map(|choice| {
                let response = choice.response_line.trim();
                (!response.is_empty()).then(|| response.to_string())
            }),
    );
    let profiles = quest_actor_id.map_or_else(
        || resolve_npc_profiles(npc, existing, &actor_id, content),
        |_| npc.profiles.clone(),
    );
    let level = existing.map_or(floor, |actor| floor.max(actor.level));
    let mut actor = ActorDefinition {
        id: actor_id,
        name,
        title,
        room_id: room_id.to_string(),
        level,
        aliases,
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
    if let Some(line) = npc
        .recruitment_line
        .as_deref()
        .map(str::trim)
        .filter(|line| !line.is_empty())
        .or_else(|| {
            existing
                .and_then(|actor| actor.game_data.get(RECRUITMENT_LINE_KEY))
                .map(String::as_str)
        })
    {
        actor
            .game_data
            .insert(RECRUITMENT_LINE_KEY.to_string(), line.to_string());
    }
    content.apply_actor_profiles(&mut actor);
    let health = &content.settings.combat.health_stat_id;
    let default_hp = quest_actor_id.map_or(30, |_| {
        content
            .stats
            .actor
            .get(health)
            .map_or(1, |stat| stat.default.max(1))
    });
    actor
        .initial_stats
        .entry(health.clone())
        .or_insert(default_hp);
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

/// Separates a concise given name from an optional epithet/title.
///
/// Honors an explicit `title` when provided (stripping any accidental duplicate
/// suffix from `raw_name`), and defensively splits `"Name, Title"` or
/// `"Name the Title"` when `explicit_title` is absent.
pub(super) fn split_name_and_title(
    raw_name: &str,
    explicit_title: Option<&str>,
) -> (String, Option<String>) {
    let trimmed_name = raw_name.trim();
    if let Some(title) = explicit_title.map(str::trim).filter(|t| !t.is_empty()) {
        let cleaned = strip_repeated_title_suffix(trimmed_name, title);
        let short_name = cleaned
            .split_once(", ")
            .map(|(left, _)| left.trim())
            .filter(|left| !left.is_empty())
            .unwrap_or(cleaned);
        return (short_name.to_string(), Some(title.to_string()));
    }
    if let Some((left, right)) = trimmed_name.split_once(", ") {
        let left = left.trim();
        let right = right.trim();
        if !left.is_empty() && !right.is_empty() {
            return (left.to_string(), Some(right.to_string()));
        }
    }
    if let Some((left, right)) = trimmed_name.split_once(" the ") {
        let left = left.trim();
        let right = right.trim();
        if !left.is_empty() && !right.is_empty() {
            return (left.to_string(), Some(format!("the {right}")));
        }
    }
    (trimmed_name.to_string(), None)
}

fn strip_repeated_title_suffix<'a>(name: &'a str, title: &str) -> &'a str {
    let lower_name = name.to_ascii_lowercase();
    let lower_title = title.to_ascii_lowercase();
    for sep in [", ", " "] {
        let suffix = format!("{sep}{lower_title}");
        if lower_name.ends_with(&suffix) && name.len() > suffix.len() {
            let trimmed = name[..name.len() - suffix.len()].trim();
            if !trimmed.is_empty() {
                return trimmed;
            }
        }
    }
    name
}

pub(super) fn merge_npc_aliases(
    existing: Option<&ActorDefinition>,
    name: &str,
    title: Option<&str>,
) -> Vec<String> {
    let mut aliases = existing
        .map(|actor| actor.aliases.clone())
        .unwrap_or_default();
    let Some(title) = title.map(str::trim).filter(|t| !t.is_empty()) else {
        return aliases;
    };
    let mut candidates = vec![format!("{name}, {title}"), title.to_string()];
    if title.to_ascii_lowercase().starts_with("the ") {
        candidates.push(format!("{name} {title}"));
    }
    for candidate in candidates {
        if !aliases
            .iter()
            .any(|existing_alias| existing_alias.eq_ignore_ascii_case(&candidate))
        {
            aliases.push(candidate);
        }
    }
    aliases
}

fn merge_character_notes(
    existing: Option<&ActorDefinition>,
    npc: &GeneratedNpcFlavor,
    title: Option<&str>,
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
    if let Some(title) = title.map(str::trim).filter(|t| !t.is_empty()) {
        let title_lower = title.to_ascii_lowercase();
        if !notes
            .iter()
            .any(|note| note.to_ascii_lowercase().contains(&title_lower))
        {
            notes.push(format!("You are known by the title \"{title}\"."));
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
    if !greeting.is_empty() {
        notes.push(format!("Opening conversational context: {greeting}"));
    }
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
            content.actor_profile(profile_id).is_some_and(|profile| {
                profile.combat.is_none()
                    && profile.capabilities.iter().any(|capability| {
                        matches!(
                            capability,
                            ActorCapability::DungeonDelver | ActorCapability::Merchant
                        )
                    })
            })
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

#[cfg(test)]
#[path = "materialize_npcs_tests.rs"]
mod tests;
