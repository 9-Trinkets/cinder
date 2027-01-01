use super::{ActiveArc, ArcFinale};
use crate::engine::dungeon::quests::{GeneratedQuest, QuestStatus};
use serde::Serialize;

#[derive(Serialize)]
pub struct PlannedArcSnapshot {
    ordinal: u32,
    title: String,
    resolved: bool,
    finale_location: String,
    completed: usize,
    total: usize,
    beats: Vec<PlannedQuestSnapshot>,
}

#[derive(Serialize)]
struct PlannedQuestSnapshot {
    step: usize,
    title: String,
    quest_type: &'static str,
    objective: String,
    discovery: String,
    status: &'static str,
    floor: Option<u32>,
}

impl ActiveArc {
    /// Includes unfinished beats, even if unrevealed, for admin inspection.
    pub fn inspection_snapshot(&self, quests: &[GeneratedQuest]) -> PlannedArcSnapshot {
        let ArcFinale::UnlockLocation { room_title, .. } = &self.plan.finale;
        let mut completed = 0;
        let mut beats = Vec::new();
        for (index, beat) in self.plan.beats.iter().enumerate() {
            let quest = self
                .quest_ids
                .get(index)
                .and_then(|id| quests.iter().find(|quest| quest.id == *id));
            if quest.is_some_and(|quest| quest.status == QuestStatus::Completed) {
                completed += 1;
                continue;
            }
            beats.push(PlannedQuestSnapshot {
                step: index + 1,
                title: beat.title.clone(),
                quest_type: beat.archetype(),
                objective: beat.objective.clone(),
                discovery: beat.discovery.clone(),
                status: quest.map_or("planned", |quest| quest.status.as_str()),
                floor: quest.map(|quest| quest.target_floor),
            });
        }
        PlannedArcSnapshot {
            ordinal: self.ordinal,
            title: self.plan.title.clone(),
            resolved: self.resolved,
            finale_location: room_title.clone(),
            completed,
            total: self.plan.beats.len(),
            beats,
        }
    }
}
