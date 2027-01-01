use super::{ActiveArc, ArcFinale};
use crate::engine::dungeon::quests::GeneratedQuest;
use serde::Serialize;

#[derive(Serialize)]
pub struct PlannedArcSnapshot {
    ordinal: u32,
    title: String,
    resolved: bool,
    finale_location: String,
    beats: Vec<PlannedQuestSnapshot>,
}

#[derive(Serialize)]
struct PlannedQuestSnapshot {
    title: String,
    quest_type: &'static str,
    objective: String,
    discovery: String,
    status: &'static str,
    floor: Option<u32>,
}

impl ActiveArc {
    /// Includes unrevealed beats for admin inspection, not player-facing snapshots.
    pub fn inspection_snapshot(&self, quests: &[GeneratedQuest]) -> PlannedArcSnapshot {
        let ArcFinale::UnlockLocation { room_title, .. } = &self.plan.finale;
        PlannedArcSnapshot {
            ordinal: self.ordinal,
            title: self.plan.title.clone(),
            resolved: self.resolved,
            finale_location: room_title.clone(),
            beats: self
                .plan
                .beats
                .iter()
                .enumerate()
                .map(|(index, beat)| {
                    let quest = self
                        .quest_ids
                        .get(index)
                        .and_then(|id| quests.iter().find(|quest| quest.id == *id));
                    PlannedQuestSnapshot {
                        title: beat.title.clone(),
                        quest_type: beat.archetype(),
                        objective: beat.objective.clone(),
                        discovery: beat.discovery.clone(),
                        status: quest.map_or("planned", |quest| quest.status.as_str()),
                        floor: quest.map(|quest| quest.target_floor),
                    }
                })
                .collect(),
        }
    }
}
