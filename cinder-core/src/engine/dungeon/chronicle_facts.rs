use super::chronicle::WorldChronicle;
use serde::{Deserialize, Serialize};

const MAX_WORLD_FACTS: usize = 24;
const MAX_FACT_TOPICS: usize = 8;
const MAX_FACT_UPDATES_PER_FLOOR: usize = 2;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum WorldFactKind {
    Mythology,
    Species,
    Location,
    History,
    Culture,
    Institution,
    #[default]
    Other,
}

impl WorldFactKind {
    pub(crate) fn as_str(self) -> &'static str {
        match self {
            Self::Mythology => "mythology",
            Self::Species => "species",
            Self::Location => "location",
            Self::History => "history",
            Self::Culture => "culture",
            Self::Institution => "institution",
            Self::Other => "other",
        }
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum WorldFactVisibility {
    Public,
    #[default]
    GmOnly,
}

impl WorldFactVisibility {
    pub(crate) fn as_str(self) -> &'static str {
        match self {
            Self::Public => "public",
            Self::GmOnly => "gm_only",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WorldFact {
    pub id: String,
    #[serde(default)]
    pub topics: Vec<String>,
    pub statement: String,
    #[serde(default)]
    pub kind: WorldFactKind,
    #[serde(default)]
    pub visibility: WorldFactVisibility,
    pub introduced_on_floor: u32,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct WorldFactUpdate {
    pub id: String,
    #[serde(default)]
    pub topics: Vec<String>,
    pub statement: String,
    #[serde(default)]
    pub kind: WorldFactKind,
    #[serde(default)]
    pub visibility: WorldFactVisibility,
}

impl WorldChronicle {
    pub fn record_fact(&mut self, floor_number: u32, update: WorldFactUpdate) {
        self.apply_fact_updates(floor_number, &[update]);
    }

    pub(super) fn apply_fact_updates(&mut self, floor_number: u32, updates: &[WorldFactUpdate]) {
        for update in updates.iter().take(MAX_FACT_UPDATES_PER_FLOOR) {
            let id = normalize_id(&update.id);
            let statement = update.statement.trim();
            if id.is_empty() || statement.is_empty() {
                continue;
            }
            let topics = normalized_topics(&id, &update.topics);
            if let Some(existing) = self.facts.iter_mut().find(|fact| fact.id == id) {
                merge_topics(&mut existing.topics, &topics);
                if existing.visibility == WorldFactVisibility::GmOnly
                    && update.visibility == WorldFactVisibility::Public
                {
                    existing.visibility = WorldFactVisibility::Public;
                }
            } else if self
                .facts
                .iter()
                .filter(|fact| fact.introduced_on_floor != 0)
                .count()
                < MAX_WORLD_FACTS
            {
                self.facts.push(WorldFact {
                    id,
                    topics,
                    statement: statement.to_string(),
                    kind: update.kind,
                    visibility: update.visibility,
                    introduced_on_floor: floor_number,
                });
            }
        }
    }
}

fn normalized_topics(id: &str, topics: &[String]) -> Vec<String> {
    let mut normalized = vec![id.replace('_', " ")];
    for topic in topics {
        let topic = topic.trim();
        if !topic.is_empty()
            && !normalized
                .iter()
                .any(|existing| existing.eq_ignore_ascii_case(topic))
        {
            normalized.push(topic.to_string());
            if normalized.len() == MAX_FACT_TOPICS {
                break;
            }
        }
    }
    normalized
}

fn merge_topics(existing: &mut Vec<String>, incoming: &[String]) {
    for topic in incoming {
        if !existing
            .iter()
            .any(|current| current.eq_ignore_ascii_case(topic))
        {
            existing.push(topic.clone());
            if existing.len() == MAX_FACT_TOPICS {
                break;
            }
        }
    }
}

fn normalize_id(raw: &str) -> String {
    raw.trim()
        .to_ascii_lowercase()
        .chars()
        .map(|character| {
            if character.is_ascii_alphanumeric() {
                character
            } else {
                '_'
            }
        })
        .collect::<String>()
        .trim_matches('_')
        .to_string()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::dungeon::ChronicleDelta;

    #[test]
    fn world_facts_are_bounded_immutable_and_can_become_public() {
        let mut chronicle = WorldChronicle::default();
        chronicle.apply_delta(
            2,
            &ChronicleDelta {
                fact_updates: vec![
                    fact_update(
                        "moon_moth",
                        "Moon moths carry memories in their silver wing scales.",
                        WorldFactVisibility::GmOnly,
                    ),
                    fact_update(
                        "ashen_court",
                        "The Ashen Court once ruled the lower vaults.",
                        WorldFactVisibility::Public,
                    ),
                    fact_update(
                        "ignored_third_fact",
                        "Only two facts may be introduced by one floor.",
                        WorldFactVisibility::Public,
                    ),
                ],
                ..ChronicleDelta::default()
            },
        );

        assert_eq!(chronicle.facts.len(), 2);
        assert_eq!(chronicle.facts[0].introduced_on_floor, 2);
        assert_eq!(chronicle.facts[0].visibility, WorldFactVisibility::GmOnly);

        chronicle.record_fact(
            3,
            fact_update(
                "moon_moth",
                "A contradictory replacement must not overwrite the established fact.",
                WorldFactVisibility::Public,
            ),
        );
        assert_eq!(
            chronicle.facts[0].statement,
            "Moon moths carry memories in their silver wing scales."
        );
        assert_eq!(chronicle.facts[0].visibility, WorldFactVisibility::Public);
    }

    fn fact_update(id: &str, statement: &str, visibility: WorldFactVisibility) -> WorldFactUpdate {
        WorldFactUpdate {
            id: id.to_string(),
            topics: vec![id.replace('_', " ")],
            statement: statement.to_string(),
            kind: WorldFactKind::Mythology,
            visibility,
        }
    }
}
