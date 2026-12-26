use super::chronicle::{ConversationDigest, WorldChronicle};
use crate::content::types::ContentPack;
use crate::engine::state::WorldState;

impl WorldChronicle {
    /// Distills durable conversation summaries and recent story choices from
    /// live `WorldState` into the chronicle before generating the next floor.
    pub fn distill_from_state(&mut self, content: &ContentPack, state: &WorldState) {
        for digest in collect_conversation_digests(content, state) {
            self.record_deed(format!(
                "Conversation with {}: {}",
                digest.actor_name, digest.summary
            ));
        }
        for (key, value) in state.story_vars.to_map() {
            if key.starts_with("choice_deed:") && !value.trim().is_empty() {
                self.record_deed(value);
            }
        }
    }

    /// Produces actor-specific grounding bullets injected into NPC dialogue prompts
    /// so surface hub NPCs (Elda, Maren) and floor delvers react to the living world.
    pub fn grounding_notes_for_actor(&self, actor_id: &str, actor_tags: &[String]) -> Vec<String> {
        if self.is_empty() {
            return Vec::new();
        }
        let mut notes = Vec::new();
        let is_hub_npc = actor_tags
            .iter()
            .any(|t| t == "guild" || t == "merchant" || t == "hub");

        for arc in self.arcs.iter().take(2) {
            let latest_clue = arc
                .clues
                .last()
                .map(|c| format!(" Latest clue: {c}"))
                .unwrap_or_default();
            notes.push(format!(
                "Ongoing Labyrinth mystery '{}' ({}): {}.{}",
                arc.title, arc.stage, arc.premise, latest_clue
            ));
        }

        if is_hub_npc {
            for rumor in self.rumors.iter().rev().take(3) {
                notes.push(format!("Recent Guild rumor: {rumor}"));
            }
            for member in self.cast.iter().take(3) {
                notes.push(format!(
                    "Fellow delver {} ({}, last seen Floor {}, status: {}): {}",
                    member.name, member.role, member.last_floor, member.status, member.goal
                ));
            }
        } else if let Some(member) = self
            .cast
            .iter()
            .find(|c| actor_id.contains(&c.id) || actor_tags.iter().any(|t| t == &c.id))
        {
            notes.push(format!(
                "Your ongoing goal: {} (relationship with player: {}).",
                member.goal, member.relationship
            ));
        }

        for deed in self.player_ledger.iter().rev().take(4) {
            notes.push(format!("Recent expedition event: {deed}"));
        }

        notes
    }
}

/// Collects compact summaries of conversations the player has had with NPCs.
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
        let actor_name = state
            .actor_display_name(content, other_id)
            .unwrap_or(other_id)
            .to_string();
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
        let actor_name = state
            .actor_display_name(content, other_id)
            .unwrap_or(other_id)
            .to_string();
        digests.push(ConversationDigest {
            actor_id: other_id.to_string(),
            actor_name,
            summary: recent.join(" / "),
        });
    }
    digests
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
