use serde::Serialize;

use super::state::WorldState;

#[derive(Clone, Debug)]
pub struct GameplayEvent {
    pub turn_number: u32,
    pub kind: GameplayEventKind,
}

#[derive(Clone, Debug, Serialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum GameplayEventKind {
    SkillUsed {
        skill_id: String,
    },
    NpcRecruited {
        actor_id: String,
        profile_ids: Vec<String>,
    },
    QuestAssigned {
        quest_id: String,
        quest_type: &'static str,
        automatic: bool,
    },
    QuestCompleted {
        quest_id: String,
        quest_type: &'static str,
    },
}

impl WorldState {
    pub(crate) fn emit_gameplay_event(&mut self, kind: GameplayEventKind) {
        if let Some(events) = self.gameplay_events.as_mut() {
            events.push(GameplayEvent {
                turn_number: self.clock.turn_number,
                kind,
            });
        }
    }
}
