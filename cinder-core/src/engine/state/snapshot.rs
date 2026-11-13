use crate::engine::narrative::{NarrativeLine, NarrativeLines};
use crate::engine::state::GamePhase;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TurnOutcome {
    pub phase: GamePhase,
    /// The narrative lines produced by the turn, each tagged with how it
    /// should be styled. This is the single source of truth for narrative output.
    #[serde(default)]
    pub lines: Vec<NarrativeLine>,
}

impl TurnOutcome {
    pub fn new(phase: GamePhase, lines: Vec<NarrativeLine>) -> Self {
        Self { phase, lines }
    }

    /// Convenience accessor joining the line texts with double newlines.
    pub fn text(&self) -> String {
        NarrativeLines(self.lines.clone()).to_text()
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WorldSnapshot {
    pub turn_number: u32,
    pub current_room_id: String,
}
