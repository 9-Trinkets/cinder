use super::{ActiveArc, ArcFinale, ArcPlan, ArcPlanningRequest};
use crate::engine::campaign::{CampaignLore, CampaignLoreKind};
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

const RECENT_ARC_LIMIT: usize = 5;

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub(super) struct ArcHistory {
    explored_charter_lore: BTreeSet<String>,
    recent_resolutions: Vec<ArcResolution>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct ArcResolution {
    title: String,
    central_question: String,
    discovery_id: String,
    discovery: String,
    location: String,
    revelation: String,
}

impl ArcHistory {
    pub(super) fn is_empty(&self) -> bool {
        self.recent_resolutions.is_empty() && self.explored_charter_lore.is_empty()
    }

    pub(super) fn including(arc: &ActiveArc, lore: &[CampaignLore]) -> Self {
        let mut history = arc.history.clone();
        // Older plans did not distinguish a primary source; use their first dungeon citation.
        let primary_candidates = if arc.plan.central_question.is_empty() {
            arc.plan.lore_ids.as_slice()
        } else {
            arc.plan.lore_ids.get(..1).unwrap_or_default()
        };
        if let Some(id) = primary_candidates.iter().find(|id| {
            lore.iter()
                .any(|entry| entry.kind == CampaignLoreKind::Dungeon && entry.id == **id)
        }) {
            history.explored_charter_lore.insert(id.clone());
        }
        let ArcFinale::UnlockLocation {
            room_title,
            revelation,
            ..
        } = &arc.plan.finale;
        if let Some((quest_id, beat)) = arc.quest_ids.last().zip(arc.plan.beats.last()) {
            history.recent_resolutions.insert(
                0,
                ArcResolution {
                    title: arc.plan.title.clone(),
                    central_question: arc.plan.central_question.clone(),
                    discovery_id: format!("{quest_id}_discovery"),
                    discovery: beat.discovery.clone(),
                    location: room_title.clone(),
                    revelation: revelation.clone(),
                },
            );
            history.recent_resolutions.truncate(RECENT_ARC_LIMIT);
        }
        history
    }

    pub(super) fn primary_sources(&self, lore: &[CampaignLore]) -> Vec<String> {
        let unused: Vec<_> = lore
            .iter()
            .filter(|entry| {
                entry.kind == CampaignLoreKind::Dungeon
                    && !self.explored_charter_lore.contains(&entry.id)
            })
            .map(|entry| entry.id.clone())
            .collect();
        if unused.is_empty() {
            return self
                .recent_resolutions
                .first()
                .map(|arc| arc.discovery_id.clone())
                .into_iter()
                .collect();
        }
        unused
    }

    pub(super) fn has_discovery(&self, id: &str) -> bool {
        self.recent_resolutions
            .iter()
            .any(|arc| arc.discovery_id == id)
    }

    fn validate_novelty(&self, plan: &ArcPlan) -> Result<(), String> {
        let ArcFinale::UnlockLocation {
            room_title,
            revelation,
            ..
        } = &plan.finale;
        let final_discovery = &plan.beats.last().expect("validated beat count").discovery;
        for arc in &self.recent_resolutions {
            if same_content(&plan.central_question, &arc.central_question) {
                return Err("central_question repeats a resolved mystery".into());
            }
            if same_content(room_title, &arc.location) {
                return Err("finale.room_title repeats a location already uncovered".into());
            }
            if [final_discovery, revelation].iter().any(|text| {
                same_content(text, &arc.discovery) || same_content(text, &arc.revelation)
            }) {
                return Err("finale repeats a discovery already revealed".into());
            }
        }
        Ok(())
    }
}

impl ArcPlanningRequest {
    pub(super) fn focus_on_successor(&mut self, arc: &ActiveArc) {
        self.history = ArcHistory::including(arc, &self.lore);
        self.available_primary_lore_ids = self.history.primary_sources(&self.lore);
    }

    pub(super) fn validate_novelty(&self, plan: &ArcPlan) -> Result<(), String> {
        self.history.validate_novelty(plan)
    }
}

fn same_content(left: &str, right: &str) -> bool {
    fn key(text: &str) -> String {
        text.chars()
            .filter(|character| character.is_alphanumeric())
            .flat_map(char::to_lowercase)
            .collect()
    }
    let right = key(right);
    !right.is_empty() && key(left) == right
}
