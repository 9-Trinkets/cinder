//! Engine-owned, reactive Guild commission authoring.
//!
//! Instead of overloading floor generation with quest bookkeeping and post-hoc
//! sanitizers, the engine deterministically decides:
//! 1. **When** a commission is posted (clearing a Floor Guardian posts a
//!    standalone commission for Floor `F + 1`; completing a commission can post
//!    a direct `Part 2` sequel for the next uncharted floor).
//! 2. **Who** posts it (dynamically picked from authored verbal surface NPCs in
//!    `ContentPack`, rotating least-recently-used; sequels automatically keep
//!    the parent's patron).
//! 3. **Which archetype & chain metadata** apply (`arc_id`, `arc_title`,
//!    `follows_quest_id`, `chain_step` are engine-owned).
//!
//! The LLM receives a small, positive-only prompt for that exact slot and only
//! authors the story, title, objective details, and lore payoff.

use super::quest_authoring_prompts::{fallback_quest_commission, slugify_arc};
use super::quests::{
    GeneratedCommissionSpec, GeneratedQuest, QuestStatus, commission_from_spec_with_history,
    quest_kind_str,
};
use crate::content::types::{ActorCapability, ContentPack};
use crate::engine::dialogue::DialogueGenerator;
use crate::engine::state::WorldState;
use serde::{Deserialize, Serialize};

const ARCHETYPE_POOL: [&str; 6] = [
    "retrieve_memento",
    "investigate_site",
    "deliver_parcel",
    "avenge_foe",
    "gather_flora",
    "gather_monster_drop",
];

/// Surface patron dynamically selected from `ContentPack` (or inherited from a
/// completed parent commission for a sequel).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SurfacePatronBrief {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub actor_id: Option<String>,
    pub name: String,
    #[serde(default)]
    pub bio: String,
}

/// Transient trigger queued by reducer events (Guardian defeat or quest
/// completion) and realized after the turn via `DialogueGenerator`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PendingQuestPost {
    Standalone {
        target_floor: u32,
        source_floor: Option<u32>,
    },
    Sequel {
        parent_quest_id: String,
        target_floor: u32,
    },
}

/// Engine-selected authoring mode: either a fresh standalone contract or a
/// direct continuation of one completed commission.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum QuestAuthoringMode {
    Standalone {
        archetype: String,
        patron: Option<SurfacePatronBrief>,
    },
    Sequel {
        archetype: String,
        parent_quest_id: String,
        parent_title: String,
        parent_story: String,
        parent_lore: String,
        existing_arc_title: Option<String>,
        chain_step: u32,
        patron: SurfacePatronBrief,
    },
}

impl QuestAuthoringMode {
    pub fn archetype(&self) -> &str {
        match self {
            Self::Standalone { archetype, .. } | Self::Sequel { archetype, .. } => archetype,
        }
    }

    pub fn patron(&self) -> Option<&SurfacePatronBrief> {
        match self {
            Self::Standalone { patron, .. } => patron.as_ref(),
            Self::Sequel { patron, .. } => Some(patron),
        }
    }
}

/// Focused single-purpose request sent to `DialogueGenerator::generate_quest_commission`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct QuestAuthoringRequest {
    pub target_floor: u32,
    pub locale: String,
    pub surface_landmarks: Vec<String>,
    pub source_floor_summary: Option<String>,
    pub chronicle_highlights: Vec<String>,
    pub existing_titles: Vec<String>,
    pub mode: QuestAuthoringMode,
}

/// Realizes any queued `PendingQuestPost` triggers after a turn resolves.
pub(crate) fn run_pending_quest_posts(
    content: &ContentPack,
    dialogue: &dyn DialogueGenerator,
    state: &mut WorldState,
) {
    if content.settings.dungeon.is_none() || state.pending_quest_posts.is_empty() {
        return;
    }
    let posts = std::mem::take(&mut state.pending_quest_posts);
    for post in posts {
        match post {
            PendingQuestPost::Standalone {
                target_floor,
                source_floor,
            } => post_standalone_commission(content, dialogue, state, target_floor, source_floor),
            PendingQuestPost::Sequel {
                parent_quest_id,
                target_floor,
            } => post_sequel_commission(content, dialogue, state, &parent_quest_id, target_floor),
        }
    }
}

fn post_standalone_commission(
    content: &ContentPack,
    dialogue: &dyn DialogueGenerator,
    state: &mut WorldState,
    target_floor: u32,
    source_floor: Option<u32>,
) {
    if target_floor == 0 || state.generated_world.floors.contains_key(&target_floor) {
        return;
    }
    let already_has_standalone = state.generated_world.quests.iter().any(|q| {
        q.target_floor == target_floor
            && q.follows_quest_id.is_none()
            && matches!(q.status, QuestStatus::Posted | QuestStatus::Active)
    });
    if already_has_standalone {
        return;
    }
    let archetype = pick_fresh_archetype(target_floor, &state.generated_world.quests, None);
    let patron = pick_surface_patron(content, state);
    let request = build_authoring_request(
        content,
        state,
        target_floor,
        source_floor,
        QuestAuthoringMode::Standalone {
            archetype: archetype.to_string(),
            patron: patron.clone(),
        },
    );
    let spec = generate_or_fallback(dialogue, &request);
    let Some(mut quest) = commission_from_spec_with_history(
        &spec,
        target_floor,
        content,
        &state.generated_world.quests,
    ) else {
        return;
    };
    if let Some(p) = patron {
        quest.patron_name = p.name;
        quest.patron_actor_id = p.actor_id;
    }
    // Standalone commissions start clean (no orphan Part 1 badge until a sequel spawns).
    quest.arc_id = None;
    quest.arc_title = None;
    quest.follows_quest_id = None;
    quest.chain_step = None;
    state.generated_world.quests.push(quest);
}

fn post_sequel_commission(
    content: &ContentPack,
    dialogue: &dyn DialogueGenerator,
    state: &mut WorldState,
    parent_quest_id: &str,
    target_floor: u32,
) {
    if target_floor == 0 || state.generated_world.floors.contains_key(&target_floor) {
        return;
    }
    let has_open_sequel = state.generated_world.quests.iter().any(|q| {
        q.follows_quest_id.is_some()
            && matches!(q.status, QuestStatus::Posted | QuestStatus::Active)
    });
    if has_open_sequel {
        return;
    }
    let already_followed = state
        .generated_world
        .quests
        .iter()
        .any(|q| q.follows_quest_id.as_deref() == Some(parent_quest_id));
    if already_followed {
        return;
    }
    let Some(parent_idx) = state
        .generated_world
        .quests
        .iter()
        .position(|q| q.id == parent_quest_id && q.status == QuestStatus::Completed)
    else {
        return;
    };
    let parent = state.generated_world.quests[parent_idx].clone();
    let Some(lore) = parent.lore.as_ref() else {
        return;
    };
    let next_step = parent.chain_step.unwrap_or(1).saturating_add(1);
    if next_step > 2 {
        return;
    }

    let parent_family = archetype_family(quest_kind_str(&parent));
    let archetype = pick_fresh_archetype(
        target_floor,
        &state.generated_world.quests,
        Some(parent_family),
    );
    let patron = patron_brief_for_quest(content, &parent);
    let request = build_authoring_request(
        content,
        state,
        target_floor,
        Some(parent.target_floor),
        QuestAuthoringMode::Sequel {
            archetype: archetype.to_string(),
            parent_quest_id: parent.id.clone(),
            parent_title: parent.title.clone(),
            parent_story: parent.story.clone(),
            parent_lore: lore.statement.clone(),
            existing_arc_title: parent.arc_title.clone(),
            chain_step: next_step,
            patron: patron.clone(),
        },
    );
    let spec = generate_or_fallback(dialogue, &request);
    let Some(mut quest) = commission_from_spec_with_history(
        &spec,
        target_floor,
        content,
        &state.generated_world.quests,
    ) else {
        return;
    };

    let resolved_arc_title = parent
        .arc_title
        .clone()
        .or_else(|| {
            let coined = spec.arc_title.trim();
            (!coined.is_empty()).then(|| coined.to_string())
        })
        .unwrap_or_else(|| parent.title.clone());
    let resolved_arc_id = parent
        .arc_id
        .clone()
        .unwrap_or_else(|| slugify_arc(&resolved_arc_title));

    // Stamp Part 1 onto the completed parent and Part 2 onto the sequel with
    // identical engine-owned arc metadata and patron identity.
    let parent_mut = &mut state.generated_world.quests[parent_idx];
    parent_mut.arc_id = Some(resolved_arc_id.clone());
    parent_mut.arc_title = Some(resolved_arc_title.clone());
    parent_mut.chain_step = Some(parent_mut.chain_step.unwrap_or(1));

    quest.patron_name = patron.name;
    quest.patron_actor_id = patron.actor_id;
    quest.arc_id = Some(resolved_arc_id);
    quest.arc_title = Some(resolved_arc_title);
    quest.follows_quest_id = Some(parent.id);
    quest.chain_step = Some(next_step);
    state.generated_world.quests.push(quest);
}

fn generate_or_fallback(
    dialogue: &dyn DialogueGenerator,
    request: &QuestAuthoringRequest,
) -> GeneratedCommissionSpec {
    match dialogue.generate_quest_commission(request) {
        Ok(spec) if !spec.title.trim().is_empty() && !spec.story.trim().is_empty() => spec,
        Ok(_) => fallback_quest_commission(request),
        Err(error) => {
            eprintln!(
                "[cinder] quest authoring fallback for Floor {}: {error}",
                request.target_floor
            );
            fallback_quest_commission(request)
        }
    }
}

fn build_authoring_request(
    content: &ContentPack,
    state: &WorldState,
    target_floor: u32,
    source_floor: Option<u32>,
    mode: QuestAuthoringMode,
) -> QuestAuthoringRequest {
    let surface_landmarks: Vec<String> = content
        .rooms
        .iter()
        .filter(|r| !is_generated_room(state, &r.id))
        .map(|r| r.title.clone())
        .collect();
    let source_floor_summary = source_floor
        .and_then(|f| state.generated_world.floors.get(&f))
        .map(|floor| {
            format!(
                "Floor {} — {} ({}): {}",
                floor.floor_number, floor.title, floor.biome, floor.summary
            )
        });
    let mut chronicle_highlights = Vec::new();
    for fact in state.generated_world.chronicle.facts.iter().rev().take(4) {
        chronicle_highlights.push(fact.statement.clone());
    }
    for deed in state
        .generated_world
        .chronicle
        .player_ledger
        .iter()
        .rev()
        .take(3)
    {
        chronicle_highlights.push(deed.clone());
    }
    let existing_titles = state
        .generated_world
        .quests
        .iter()
        .map(|q| q.title.clone())
        .collect();

    QuestAuthoringRequest {
        target_floor,
        locale: content.locale.clone(),
        surface_landmarks,
        source_floor_summary,
        chronicle_highlights,
        existing_titles,
        mode,
    }
}

fn is_generated_room(state: &WorldState, room_id: &str) -> bool {
    state
        .generated_world
        .floors
        .values()
        .any(|f| f.rooms.iter().any(|r| r.id == room_id))
}

fn is_generated_actor(state: &WorldState, actor_id: &str) -> bool {
    state
        .generated_world
        .floors
        .values()
        .any(|f| f.actors.iter().any(|a| a.id == actor_id))
}

/// Dynamically discovers eligible verbal, non-hostile surface actors authored
/// in `ContentPack` (returning `None` if none exist) and selects the least
/// recently used patron, preferring non-registrar townsfolk first.
pub fn pick_surface_patron(
    content: &ContentPack,
    state: &WorldState,
) -> Option<SurfacePatronBrief> {
    let existing_quests = &state.generated_world.quests;
    let mut candidates: Vec<(bool, usize, usize, SurfacePatronBrief)> = content
        .actors
        .iter()
        .enumerate()
        .filter(|(_, actor)| {
            !content.is_player_actor(&actor.id)
                && !actor.attackable
                && !actor.has_capability(ActorCapability::Nonverbal)
                && !actor.has_capability(ActorCapability::DungeonDelver)
                && !is_generated_actor(state, &actor.id)
                && !actor.room_id.is_empty()
                && content.room(&actor.room_id).is_some()
                && !is_generated_room(state, &actor.room_id)
        })
        .map(|(idx, actor)| {
            let is_registrar = actor.has_capability(ActorCapability::QuestRegistrar);
            let use_count = existing_quests
                .iter()
                .filter(|q| {
                    q.patron_actor_id.as_deref() == Some(actor.id.as_str())
                        || q.patron_name.eq_ignore_ascii_case(&actor.name)
                })
                .count();
            (is_registrar, use_count, idx, actor_to_patron_brief(actor))
        })
        .collect();
    if candidates.is_empty() {
        return None;
    }
    // Least-used first; among ties, prefer non-registrar townsfolk/merchants/keepers,
    // then authored declaration order.
    candidates.sort_by_key(|(is_registrar, use_count, idx, _)| (*use_count, *is_registrar, *idx));
    candidates.into_iter().next().map(|(_, _, _, brief)| brief)
}

fn patron_brief_for_quest(content: &ContentPack, quest: &GeneratedQuest) -> SurfacePatronBrief {
    if let Some(actor_id) = quest.patron_actor_id.as_deref()
        && let Some(actor) = content.actor(actor_id)
    {
        return actor_to_patron_brief(actor);
    }
    if let Some(actor) = content.actors.iter().find(|a| {
        !content.is_player_actor(&a.id) && a.name.eq_ignore_ascii_case(&quest.patron_name)
    }) {
        return actor_to_patron_brief(actor);
    }
    SurfacePatronBrief {
        actor_id: quest.patron_actor_id.clone(),
        name: quest.patron_name.clone(),
        bio: String::new(),
    }
}

fn actor_to_patron_brief(actor: &crate::content::types::ActorDefinition) -> SurfacePatronBrief {
    let bio = actor
        .prompt_context
        .character_notes
        .first()
        .map(|s| s.trim())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| actor.inspect_text.trim())
        .to_string();
    SurfacePatronBrief {
        actor_id: Some(actor.id.clone()),
        name: actor.name.clone(),
        bio,
    }
}

pub(super) fn archetype_family(raw: &str) -> &'static str {
    match raw.trim().to_ascii_lowercase().as_str() {
        "investigate_site" | "investigation" => "investigation",
        "deliver_parcel" | "delivery" => "delivery",
        "retrieve_memento" | "memento" => "memento",
        "avenge_foe" | "vendetta" => "vendetta",
        "gather_flora" | "gather_monster_drop" | "gathering" => "gathering",
        _ => "",
    }
}

fn pick_fresh_archetype(
    target_floor: u32,
    existing_quests: &[GeneratedQuest],
    avoid_family: Option<&str>,
) -> &'static str {
    let latest_family = existing_quests
        .iter()
        .max_by_key(|q| q.target_floor)
        .map(|q| archetype_family(quest_kind_str(q)))
        .unwrap_or("");
    let offset = (target_floor as usize) % ARCHETYPE_POOL.len();
    let rotated =
        (0..ARCHETYPE_POOL.len()).map(|i| ARCHETYPE_POOL[(offset + i) % ARCHETYPE_POOL.len()]);

    let blocked = |fam: &str| fam == latest_family || avoid_family == Some(fam);
    if let Some(unused) = rotated.clone().find(|cand| {
        let fam = archetype_family(cand);
        !blocked(fam)
            && !existing_quests
                .iter()
                .any(|q| archetype_family(quest_kind_str(q)) == fam)
    }) {
        return unused;
    }
    rotated
        .filter(|cand| !blocked(archetype_family(cand)))
        .next()
        .unwrap_or("retrieve_memento")
}
