use super::chronicle::{ConversationDigest, WorldChronicle};
use crate::content::types::{ActorCapability, ContentPack};
use crate::engine::state::WorldState;

impl WorldChronicle {
    /// Distills durable conversation summaries and recent story choices from
    /// live `WorldState` into GM-only world memory (`player_ledger`) and
    /// per-NPC `personal_memories`.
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
