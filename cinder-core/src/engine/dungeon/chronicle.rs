use super::chronicle_facts::{WorldFact, WorldFactUpdate};
use super::chronicle_updates::{
    merge_arc, merge_cast_member, merge_faction, new_arc, new_cast_member, non_empty, normalize_id,
};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

const MAX_ACTIVE_ARCS: usize = 3;
const MAX_TOTAL_ARCS: usize = 8;
const MAX_FACTIONS: usize = 4;
const MAX_CAST: usize = 6;
const MAX_LEDGER_ENTRIES: usize = 16;
const MAX_RUMORS: usize = 6;
const MAX_PERSONAL_MEMORIES_PER_ACTOR: usize = 8;

/// Persistent, evolving campaign story bible stored inside `GeneratedWorld`.
/// Empty for static packs (omitted from serialized JSON).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct WorldChronicle {
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub arcs: Vec<StoryArc>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub factions: Vec<WorldFaction>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub cast: Vec<RecurringCharacter>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub player_ledger: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub rumors: Vec<String>,
    /// Durable objective lore used by future GM generations and, when public,
    /// by NPC dialogue. Mechanical rules remain authored in the content pack.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub facts: Vec<WorldFact>,
    /// Per-character direct memories (keyed by canonical `memory_id`) for
    /// non-dialogue events that specific NPC directly witnessed.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub personal_memories: BTreeMap<String, Vec<String>>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct StoryArc {
    pub id: String,
    pub title: String,
    #[serde(default)]
    pub premise: String,
    #[serde(default = "default_arc_stage")]
    pub stage: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub tension: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub involved_actors: Vec<String>,
    #[serde(default)]
    pub clues: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub resolution: Option<String>,
}

impl StoryArc {
    pub fn is_resolved(&self) -> bool {
        self.stage == "resolved"
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WorldFaction {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub agenda: String,
    #[serde(default)]
    pub disposition: i32,
    #[serde(default)]
    pub notes: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RecurringCharacter {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub role: String,
    #[serde(default)]
    pub goal: String,
    #[serde(default = "default_cast_status")]
    pub status: String,
    #[serde(default)]
    pub last_floor: u32,
    #[serde(default)]
    pub relationship: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub profiles: Vec<String>,
    #[serde(default)]
    pub persona_notes: Vec<String>,
}

/// Structured story progression returned by the AI GM when generating a floor.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ChronicleDelta {
    #[serde(default)]
    pub arc_updates: Vec<StoryArcUpdate>,
    #[serde(default)]
    pub faction_updates: Vec<FactionUpdate>,
    #[serde(default)]
    pub cast_updates: Vec<CastUpdate>,
    #[serde(default)]
    pub rumors: Vec<String>,
    #[serde(default)]
    pub fact_updates: Vec<WorldFactUpdate>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct StoryArcUpdate {
    pub id: String,
    #[serde(default)]
    pub title: String,
    #[serde(default)]
    pub premise: String,
    #[serde(default)]
    pub stage: Option<String>,
    #[serde(default)]
    pub tension: Option<String>,
    #[serde(default)]
    pub involved_actors: Vec<String>,
    #[serde(default)]
    pub new_clue: Option<String>,
    #[serde(default)]
    pub resolution: Option<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct FactionUpdate {
    pub id: String,
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub agenda: String,
    #[serde(default)]
    pub disposition_delta: i32,
    #[serde(default)]
    pub notes: String,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct CastUpdate {
    pub id: String,
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub role: String,
    #[serde(default)]
    pub goal: String,
    #[serde(default)]
    pub status: Option<String>,
    #[serde(default)]
    pub relationship: Option<String>,
    #[serde(default)]
    pub note: Option<String>,
}

/// Compact summary of one player-NPC conversation passed to the AI GM so
/// dialogue impacts upcoming floors and recurring characters.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ConversationDigest {
    pub actor_id: String,
    pub actor_name: String,
    pub summary: String,
}

impl WorldChronicle {
    pub fn is_empty(&self) -> bool {
        self.arcs.is_empty()
            && self.factions.is_empty()
            && self.cast.is_empty()
            && self.player_ledger.is_empty()
            && self.rumors.is_empty()
            && self.facts.is_empty()
            && self.personal_memories.is_empty()
    }

    /// Appends a deduplicated, bounded deed/consequence entry to the GM-only ledger.
    pub fn record_deed(&mut self, deed: impl Into<String>) {
        let trimmed = deed.into().trim().to_string();
        if trimmed.is_empty() || self.player_ledger.iter().any(|entry| entry == &trimmed) {
            return;
        }
        self.player_ledger.push(trimmed);
        if self.player_ledger.len() > MAX_LEDGER_ENTRIES {
            let excess = self.player_ledger.len() - MAX_LEDGER_ENTRIES;
            self.player_ledger.drain(0..excess);
        }
    }

    /// Appends an anonymous rumor visible to actors that follow public rumors.
    pub fn record_rumor(&mut self, rumor: impl Into<String>) {
        let trimmed = rumor.into().trim().to_string();
        if trimmed.is_empty() || self.rumors.iter().any(|r| r == &trimmed) {
            return;
        }
        self.rumors.push(trimmed);
        if self.rumors.len() > MAX_RUMORS {
            let excess = self.rumors.len() - MAX_RUMORS;
            self.rumors.drain(0..excess);
        }
    }

    /// Records a direct, private memory for one specific NPC (keyed by canonical
    /// `memory_id`) without sharing it with any other NPC.
    pub fn record_personal_memory(&mut self, memory_id: &str, memory: impl Into<String>) {
        let key = normalize_id(memory_id);
        let trimmed = memory.into().trim().to_string();
        if key.is_empty() || trimmed.is_empty() {
            return;
        }
        let entries = self.personal_memories.entry(key).or_default();
        if entries.iter().any(|entry| entry == &trimmed) {
            return;
        }
        entries.push(trimmed);
        if entries.len() > MAX_PERSONAL_MEMORIES_PER_ACTOR {
            let excess = entries.len() - MAX_PERSONAL_MEMORIES_PER_ACTOR;
            entries.drain(0..excess);
        }
    }

    /// Commits structured story updates from a newly generated floor.
    pub fn apply_delta(&mut self, floor_number: u32, delta: &ChronicleDelta) {
        self.apply_arc_updates(&delta.arc_updates);
        self.apply_faction_updates(&delta.faction_updates);
        self.apply_cast_updates(floor_number, &delta.cast_updates);
        self.apply_rumors(&delta.rumors);
        self.apply_fact_updates(floor_number, &delta.fact_updates);
    }

    /// Records or updates a persistent dungeon NPC in the chronicle roster,
    /// preserving their established profiles and updating their latest floor.
    pub fn register_floor_npc(
        &mut self,
        floor_number: u32,
        actor_id: &str,
        name: &str,
        profiles: &[String],
        persona_notes: &[String],
    ) {
        let id = normalize_id(actor_id);
        if id.is_empty() {
            return;
        }
        let trimmed_name = name.trim();
        if let Some(existing) = self.cast.iter_mut().find(|c| {
            c.id == id
                || format!("npc_{}", c.id) == id
                || (!trimmed_name.is_empty() && c.name.eq_ignore_ascii_case(trimmed_name))
        }) {
            existing.id = id;
            existing.last_floor = floor_number;
            if existing.profiles.is_empty() && !profiles.is_empty() {
                existing.profiles = profiles.to_vec();
            }
            if existing.persona_notes.is_empty() {
                existing.persona_notes = persona_notes.iter().take(3).cloned().collect();
            }
        } else {
            self.cast.push(RecurringCharacter {
                id,
                name: trimmed_name.to_string(),
                role: "delver".to_string(),
                goal: format!("Exploring Floor {floor_number} of the Labyrinth."),
                status: "delving".to_string(),
                last_floor: floor_number,
                relationship: "stranger".to_string(),
                profiles: profiles.to_vec(),
                persona_notes: persona_notes.iter().take(3).cloned().collect(),
            });
        }
    }

    fn apply_arc_updates(&mut self, updates: &[StoryArcUpdate]) {
        for update in updates {
            let id = normalize_id(&update.id);
            if id.is_empty() {
                continue;
            }
            if let Some(existing) = self.arcs.iter_mut().find(|a| a.id == id) {
                merge_arc(existing, update);
                continue;
            }
            let active_count = self.arcs.iter().filter(|a| !a.is_resolved()).count();
            let incoming = new_arc(id, update);
            if !incoming.is_resolved() && active_count >= MAX_ACTIVE_ARCS {
                continue;
            }
            self.arcs.push(incoming);
            if self.arcs.len() > MAX_TOTAL_ARCS
                && let Some(oldest_resolved) = self.arcs.iter().position(StoryArc::is_resolved)
            {
                self.arcs.remove(oldest_resolved);
            }
        }
    }

    fn apply_faction_updates(&mut self, updates: &[FactionUpdate]) {
        for update in updates {
            let id = normalize_id(&update.id);
            if id.is_empty() {
                continue;
            }
            if let Some(existing) = self.factions.iter_mut().find(|f| f.id == id) {
                merge_faction(existing, update);
            } else if self.factions.len() < MAX_FACTIONS {
                self.factions.push(WorldFaction {
                    id: id.clone(),
                    name: non_empty(&update.name, &id),
                    agenda: update.agenda.trim().to_string(),
                    disposition: update.disposition_delta.clamp(-5, 5),
                    notes: update.notes.trim().to_string(),
                });
            }
        }
    }

    fn apply_cast_updates(&mut self, floor_number: u32, updates: &[CastUpdate]) {
        for update in updates {
            let id = normalize_id(&update.id);
            if id.is_empty() {
                continue;
            }
            if let Some(existing) = self.cast.iter_mut().find(|c| c.id == id) {
                merge_cast_member(existing, floor_number, update);
            } else if self.cast.len() < MAX_CAST {
                self.cast.push(new_cast_member(id, floor_number, update));
            }
        }
    }

    fn apply_rumors(&mut self, rumors: &[String]) {
        for rumor in rumors {
            let trimmed = rumor.trim();
            if trimmed.is_empty() || self.rumors.iter().any(|r| r == trimmed) {
                continue;
            }
            self.rumors.push(trimmed.to_string());
            if self.rumors.len() > MAX_RUMORS {
                self.rumors.remove(0);
            }
        }
    }
}

fn default_arc_stage() -> String {
    "foreshadowed".to_string()
}

fn default_cast_status() -> String {
    "delving".to_string()
}
