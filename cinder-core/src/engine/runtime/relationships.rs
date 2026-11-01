use super::CinderRuntime;
use crate::engine::state::WorldState;
use serde::{Deserialize, Serialize};
use std::error::Error;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RelationshipPair {
    pub actor_a: String,
    pub actor_b: String,
    pub connection: i32,
    pub attraction: i32,
    pub safety: i32,
}

impl CinderRuntime {
    fn display_actor_name_for_state(&self, _state: &WorldState, actor_id: &str) -> String {
        self.content
            .actor(actor_id)
            .map(|actor| actor.name.clone())
            .unwrap_or_else(|| actor_id.to_string())
    }

    pub fn relationship_pairs(&self) -> Result<Vec<RelationshipPair>, Box<dyn Error>> {
        let state = self
            .state
            .lock()
            .map_err(|_| "failed to lock runtime state for relationship pairs")?;
        let mut pairs = Vec::new();
        for (index, actor) in self.content.actors.iter().enumerate() {
            for other in self.content.actors.iter().skip(index + 1) {
                let stats = state.pair_stats_snapshot(&actor.id, &other.id);
                if stats.is_empty() {
                    continue;
                }
                let connection = stats.get("connection").copied().unwrap_or(0);
                if connection == 0 {
                    continue;
                }
                pairs.push(RelationshipPair {
                    actor_a: self.display_actor_name_for_state(&state, &actor.id),
                    actor_b: self.display_actor_name_for_state(&state, &other.id),
                    connection,
                    attraction: stats.get("attraction").copied().unwrap_or(0),
                    safety: stats.get("safety").copied().unwrap_or(0),
                });
            }
        }
        pairs.sort_by(|a, b| b.connection.cmp(&a.connection));
        Ok(pairs)
    }
}
