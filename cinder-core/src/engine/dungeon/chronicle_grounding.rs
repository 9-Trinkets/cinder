use super::chronicle::{ConversationDigest, RecurringCharacter, WorldChronicle};
use super::spec::{DungeonFloorRequest, KnownDungeonNpc};
use crate::content::types::{ActorCapability, ContentPack};
use crate::engine::state::{ActorStance, WorldState};
use std::collections::BTreeMap;

impl WorldChronicle {
    /// Distills durable conversation summaries, recent story choices, and live
    /// party-companion / fallen-delver status from `WorldState` into GM-only
    /// world memory (`player_ledger`), per-NPC `personal_memories`, and `cast`.
    pub fn distill_from_state(&mut self, content: &ContentPack, state: &WorldState) {
        for digest in collect_conversation_digests(content, state) {
            self.record_deed(format!(
                "Conversation with {}: {}",
                digest.actor_name, digest.summary
            ));
        }
        for (key, value) in state.story_vars.to_map() {
            if let Some(rest) = key.strip_prefix("choice_memory:")
                && let Some((npc_memory_id, _)) = rest.split_once(':')
                && !value.trim().is_empty()
            {
                self.record_personal_memory(npc_memory_id, value);
            } else if key.starts_with("choice_deed:") && !value.trim().is_empty() {
                self.record_deed(value);
            }
        }
        self.sync_cast_from_state(content, state);
    }

    fn sync_cast_from_state(&mut self, content: &ContentPack, state: &WorldState) {
        for member in &mut self.cast {
            let actor_id = resolve_cast_actor_id(state, &member.id);
            if actor_id != member.id {
                member.id = actor_id.clone();
            }
            if super::recovery::is_actor_currently_fallen(state, &actor_id) {
                member.status = "fallen".to_string();
            } else if state.follows_player(&actor_id)
                || state.stance(&actor_id) == ActorStance::Allied
            {
                member.status = "in_party".to_string();
                member.relationship = "companion".to_string();
            } else if matches!(member.status.as_str(), "in_party" | "fallen") {
                member.status = "delving".to_string();
            }
        }
        self.ensure_active_companions_in_cast(content, state);
    }

    fn ensure_active_companions_in_cast(&mut self, content: &ContentPack, state: &WorldState) {
        for (&floor_number, floor) in &state.generated_world.floors {
            for actor in &floor.actors {
                if actor.attackable || content.is_player_actor(&actor.id) {
                    continue;
                }
                let in_party = state.follows_player(&actor.id)
                    || state.stance(&actor.id) == ActorStance::Allied;
                if !in_party || self.cast.iter().any(|c| c.id == actor.id) {
                    continue;
                }
                let status = if super::recovery::is_actor_currently_fallen(state, &actor.id) {
                    "fallen"
                } else {
                    "in_party"
                };
                self.cast.push(RecurringCharacter {
                    id: actor.id.clone(),
                    name: actor.name.clone(),
                    role: "delver".to_string(),
                    goal: "Traveling alongside the player as a party companion.".to_string(),
                    status: status.to_string(),
                    last_floor: floor_number,
                    relationship: "companion".to_string(),
                    profiles: actor.profiles.clone(),
                    persona_notes: Vec::new(),
                });
            }
        }
    }

    /// Produces strictly scoped grounding bullets for one specific NPC:
    /// - Direct `personal_memories` witnessed by this character alone.
    /// - Anonymous public `rumors` for actors that follow public rumors.
    /// - The character's own ongoing goal (if in the recurring cast).
    ///
    /// Never exposes GM-only `player_ledger`, other NPCs' private conversations,
    /// or the player's name before they introduce themselves.
    pub fn grounding_notes_for_actor(
        &self,
        memory_actor_id: &str,
        actor_capabilities: &[ActorCapability],
    ) -> Vec<String> {
        if self.is_empty() {
            return Vec::new();
        }
        let mut notes = Vec::new();
        let follows_public_rumors =
            actor_capabilities.contains(&ActorCapability::PublicRumorListener);

        if let Some(memories) = self.personal_memories.get(memory_actor_id) {
            for mem in memories.iter().rev().take(4) {
                notes.push(format!("Direct memory with this adventurer: {mem}"));
            }
        }

        if follows_public_rumors {
            for rumor in self.rumors.iter().rev().take(3) {
                notes.push(format!("Public rumor you heard: {rumor}"));
            }
        } else if let Some(member) = self.cast.iter().find(|c| c.id == memory_actor_id)
            && !member.goal.trim().is_empty()
        {
            notes.push(format!(
                "Your current goal in the Labyrinth: {}",
                member.goal
            ));
        }

        notes
    }
}

/// Collects compact summaries of conversations the player has had with NPCs
/// (for the GM's world view only).
pub fn collect_conversation_digests(
    content: &ContentPack,
    state: &WorldState,
) -> Vec<ConversationDigest> {
    let viewer_id = format!("viewer:{}", content.opening.id);
    let mut digests = collect_summary_digests(content, state, &viewer_id);
    if digests.is_empty() {
        digests = collect_recent_memory_digests(content, state, &viewer_id);
    }
    digests.truncate(6);
    digests
}

fn collect_summary_digests(
    content: &ContentPack,
    state: &WorldState,
    viewer_id: &str,
) -> Vec<ConversationDigest> {
    let mut digests = Vec::new();
    for (key, summary_state) in &state.conversation_summaries {
        let Some(trimmed) = summary_state
            .summary
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
        else {
            continue;
        };
        let Some(other_id) = other_participant(key, viewer_id) else {
            continue;
        };
        let actor_name = resolve_participant_label(content, state, other_id);
        digests.push(ConversationDigest {
            actor_id: other_id.to_string(),
            actor_name,
            summary: trimmed.to_string(),
        });
    }
    digests
}

fn collect_recent_memory_digests(
    content: &ContentPack,
    state: &WorldState,
    viewer_id: &str,
) -> Vec<ConversationDigest> {
    let mut digests = Vec::new();
    for (key, lines) in &state.conversation_memory {
        let Some(other_id) = other_participant(key, viewer_id) else {
            continue;
        };
        let recent: Vec<String> = lines
            .iter()
            .rev()
            .take(2)
            .map(|l| format!("{}: {}", l.speaker_name, l.text.trim()))
            .collect::<Vec<_>>()
            .into_iter()
            .rev()
            .collect();
        if recent.is_empty() {
            continue;
        }
        let actor_name = resolve_participant_label(content, state, other_id);
        digests.push(ConversationDigest {
            actor_id: other_id.to_string(),
            actor_name,
            summary: recent.join(" / "),
        });
    }
    digests
}

fn resolve_participant_label(content: &ContentPack, state: &WorldState, other_id: &str) -> String {
    if let Some(name) = state.actor_display_name(content, other_id) {
        return name.to_string();
    }
    content
        .actors
        .iter()
        .find(|a| a.memory_id.as_deref() == Some(other_id))
        .map(|a| a.name.clone())
        .unwrap_or_else(|| other_id.to_string())
}

fn other_participant<'a>(key: &'a str, viewer_id: &str) -> Option<&'a str> {
    let (a, b) = WorldState::conversation_participants(key)?;
    if a == viewer_id {
        Some(b)
    } else if b == viewer_id {
        Some(a)
    } else {
        None
    }
}

/// Collects the most relevant persistent dungeon NPCs across all discovered
/// floors for prompt windowing, prioritizing NPCs the player actually talked
/// to, traded with, or helped, then most recently encountered floors.
pub fn collect_known_dungeon_npcs(
    content: &ContentPack,
    state: &WorldState,
    max_count: usize,
) -> Vec<KnownDungeonNpc> {
    let viewer_id = format!("viewer:{}", content.opening.id);
    let mut by_id: BTreeMap<String, KnownDungeonNpc> = BTreeMap::new();

    for (&floor_number, floor) in &state.generated_world.floors {
        for actor in floor.actors.iter().filter(|a| {
            !a.attackable
                && !content.is_player_actor(&a.id)
                && !super::is_actor_protected_from_relocation(state, &a.id)
        }) {
            let interacted = player_interacted_with_npc(state, &viewer_id, &actor.id);
            let summary = state
                .generated_world
                .chronicle
                .cast
                .iter()
                .find(|c| c.id == actor.id)
                .map(|c| c.goal.clone())
                .filter(|g| !g.trim().is_empty())
                .unwrap_or_else(|| actor.inspect_text.clone());
            by_id.insert(
                actor.id.clone(),
                KnownDungeonNpc {
                    actor_id: actor.id.clone(),
                    name: actor.name.clone(),
                    title: actor.title.clone(),
                    last_floor: floor_number,
                    profiles: actor.profiles.clone(),
                    summary,
                    interacted,
                },
            );
        }
    }

    let mut list: Vec<KnownDungeonNpc> = by_id.into_values().collect();
    list.sort_by(|a, b| {
        b.interacted
            .cmp(&a.interacted)
            .then_with(|| b.last_floor.cmp(&a.last_floor))
            .then_with(|| a.name.cmp(&b.name))
    });
    list.truncate(max_count);
    list
}

fn player_interacted_with_npc(state: &WorldState, viewer_id: &str, actor_id: &str) -> bool {
    if state
        .generated_world
        .chronicle
        .personal_memories
        .get(actor_id)
        .is_some_and(|m| !m.is_empty())
    {
        return true;
    }
    let has_conv = state
        .conversation_memory
        .keys()
        .any(|key| other_participant(key, viewer_id).is_some_and(|other| other == actor_id))
        || state
            .conversation_summaries
            .keys()
            .any(|key| other_participant(key, viewer_id).is_some_and(|other| other == actor_id));
    has_conv
}

pub(super) fn format_chronicle_section(request: &DungeonFloorRequest) -> String {
    let mut lines = Vec::new();
    let c = &request.chronicle;
    if !c.arcs.is_empty() {
        lines.push("Active Story Arcs:".to_string());
        for arc in &c.arcs {
            lines.push(format!(
                "- [{}] {} ({}): {} | Clues: {}",
                arc.id,
                arc.title,
                arc.stage,
                arc.premise,
                if arc.clues.is_empty() {
                    "none".to_string()
                } else {
                    arc.clues.join("; ")
                }
            ));
        }
    }
    if !c.factions.is_empty() {
        lines.push("Factions:".to_string());
        for f in &c.factions {
            lines.push(format!(
                "- [{}] {} (disposition {}): {}",
                f.id, f.name, f.disposition, f.agenda
            ));
        }
    }
    append_cast_lines(&c.cast, &mut lines);
    if !c.player_ledger.is_empty() {
        lines.push("Recent Player Deeds:".to_string());
        for deed in c.player_ledger.iter().rev().take(6) {
            lines.push(format!("- {deed}"));
        }
    }
    if !c.facts.is_empty() {
        lines.push("Durable World Facts (preserve these; never contradict them):".to_string());
        for fact in &c.facts {
            lines.push(format!(
                "- [{}] ({}, {}) {} | Topics: {}",
                fact.id,
                fact.kind.as_str(),
                fact.visibility.as_str(),
                fact.statement,
                fact.topics.join(", ")
            ));
        }
    }
    if !request.recent_conversations.is_empty() {
        lines.push("Recent Conversations:".to_string());
        for conv in &request.recent_conversations {
            lines.push(format!("- {}: {}", conv.actor_name, conv.summary));
        }
    }
    if lines.is_empty() {
        "Fresh expedition — seed 1-2 compelling overarching mysteries, 1-2 factions, and introduce the first fellow delver.".to_string()
    } else {
        lines.join("\n")
    }
}

fn resolve_cast_actor_id(state: &WorldState, cast_id: &str) -> String {
    if super::is_actor_protected_from_relocation(state, cast_id) {
        return cast_id.to_string();
    }
    let prefixed = format!("npc_{cast_id}");
    if super::is_actor_protected_from_relocation(state, &prefixed) {
        return prefixed;
    }
    cast_id.to_string()
}

fn append_cast_lines(cast: &[RecurringCharacter], lines: &mut Vec<String>) {
    let party: Vec<&RecurringCharacter> = cast.iter().filter(|m| m.status == "in_party").collect();
    let others: Vec<&RecurringCharacter> = cast.iter().filter(|m| m.status != "in_party").collect();
    if !party.is_empty() {
        lines.push(
            "Current Party Companions (traveling with the player right now — do NOT spawn or relocate as a floor NPC):"
                .to_string(),
        );
        for m in party {
            lines.push(format!("- [{}] {} ({}): {}", m.id, m.name, m.role, m.goal));
        }
    }
    if !others.is_empty() {
        lines.push("Other Known Characters:".to_string());
        for m in others {
            lines.push(format!(
                "- [{}] {} ({}, status: {}, last Floor {}, rel: {}): {}",
                m.id, m.name, m.role, m.status, m.last_floor, m.relationship, m.goal
            ));
        }
    }
}

pub(super) fn format_telemetry_section(request: &DungeonFloorRequest) -> String {
    let p = &request.tactical_profile;
    let mut lines = Vec::new();
    if !p.dominant_style.is_empty() {
        lines.push(format!("- Dominant Style: {}", p.dominant_style));
    }
    if !p.top_skills.is_empty() {
        lines.push(format!("- Top Skills Used: {}", p.top_skills.join(", ")));
    }
    if !p.unlocked_damage_kinds.is_empty() {
        lines.push(format!(
            "- Unlocked Damage Kinds (never make a foe immune to all of these!): {}",
            p.unlocked_damage_kinds.join(", ")
        ));
    }
    lines.push(format!(
        "- Knockouts: {}, Potions Used: {}",
        p.knockouts, p.potions_used
    ));
    if !p.recent_doctrines.is_empty() {
        let hist: Vec<String> = p
            .recent_doctrines
            .iter()
            .map(|d| {
                format!(
                    "F{}: {} [{}]",
                    d.floor_number,
                    d.doctrine_name,
                    d.motifs.join(", ")
                )
            })
            .collect();
        lines.push(format!(
            "- Recent Floor Doctrines (DO NOT repeat): {}",
            hist.join(" | ")
        ));
    }
    lines.join("\n")
}
