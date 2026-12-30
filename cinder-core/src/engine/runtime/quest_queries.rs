use super::{CinderRuntime, ObjectiveSummary, QuestSummary};
use crate::engine::dialogue_grounding::render_story_text;
use crate::engine::dungeon::quests::{
    QuestObjective, QuestStatus, is_quest_ready_to_turn_in, quest_kind_str,
    quest_objective_summary, quest_progress_text, quest_reward_summary,
};
use std::error::Error;

impl CinderRuntime {
    pub fn current_objective_summaries(&self) -> Result<Vec<ObjectiveSummary>, Box<dyn Error>> {
        let state = self
            .state
            .lock()
            .map_err(|_| "failed to lock runtime state for objectives")?;
        Ok(state
            .active_objective_stage_ids
            .iter()
            .filter_map(|current_id| {
                self.content
                    .beats
                    .stages
                    .iter()
                    .find(|stage| stage.id == *current_id)
                    .filter(|stage| stage.quest_kind.as_deref() != Some("failed"))
                    .map(|stage| {
                        let summary = render_story_text(&stage.summary, &state);
                        let message = render_story_text(&stage.update_message, &state);
                        let quest_title = stage
                            .quest_title
                            .as_ref()
                            .map(|title| render_story_text(title, &state));
                        ObjectiveSummary {
                            stage_id: stage.id.clone(),
                            summary,
                            message,
                            quest_id: stage.quest_id.clone(),
                            quest_title,
                            quest_kind: stage.quest_kind.clone(),
                        }
                    })
            })
            .filter(|o| !o.summary.is_empty())
            .collect())
    }

    pub fn quest_summaries(&self) -> Result<Vec<QuestSummary>, Box<dyn Error>> {
        let state = self
            .state
            .lock()
            .map_err(|_| "failed to lock runtime state for quests")?;
        let mut quest_ids = Vec::new();
        for stage in &self.content.beats.stages {
            let Some(quest_id) = stage.quest_id.as_deref() else {
                continue;
            };
            let started = state
                .active_objective_stage_ids
                .iter()
                .any(|stage_id| stage_id == &stage.id)
                || state.completed_stage_ids.contains(&stage.id);
            if started && !quest_ids.iter().any(|id| id == quest_id) {
                quest_ids.push(quest_id.to_string());
            }
        }

        let mut summaries: Vec<QuestSummary> = quest_ids
            .into_iter()
            .filter_map(|quest_id| {
                let quest_stages = self
                    .content
                    .beats
                    .stages
                    .iter()
                    .filter(|stage| stage.quest_id.as_deref() == Some(quest_id.as_str()))
                    .collect::<Vec<_>>();
                let canonical = quest_stages
                    .iter()
                    .copied()
                    .find(|stage| stage.quest_kind.as_deref() != Some("failed"))
                    .or_else(|| quest_stages.first().copied())?;
                let active_stages = quest_stages
                    .iter()
                    .copied()
                    .filter(|stage| {
                        state
                            .active_objective_stage_ids
                            .iter()
                            .any(|stage_id| stage_id == &stage.id)
                    })
                    .collect::<Vec<_>>();
                let failed_stage = quest_stages.iter().copied().find(|stage| {
                    stage.quest_kind.as_deref() == Some("failed")
                        && (state
                            .active_objective_stage_ids
                            .iter()
                            .any(|stage_id| stage_id == &stage.id)
                            || state.completed_stage_ids.contains(&stage.id))
                });
                let display_stage = failed_stage
                    .or_else(|| active_stages.last().copied())
                    .or_else(|| {
                        quest_stages
                            .iter()
                            .rev()
                            .copied()
                            .find(|stage| state.completed_stage_ids.contains(&stage.id))
                    })?;
                let kind = canonical
                    .quest_kind
                    .clone()
                    .unwrap_or_else(|| "quest".to_string());
                let status = if failed_stage.is_some() {
                    "failed"
                } else if active_stages.is_empty() {
                    "completed"
                } else {
                    "active"
                };
                // A secret quest must not spoil itself while it is in play: keep
                // it out of the quest log until it resolves as completed.
                if kind == "secret" && status != "completed" {
                    return None;
                }
                Some(QuestSummary {
                    quest_id,
                    title: canonical
                        .quest_title
                        .as_deref()
                        .map(|title| render_story_text(title, &state))
                        .unwrap_or_else(|| canonical.id.clone()),
                    kind,
                    status: status.to_string(),
                    summary: render_story_text(&display_stage.summary, &state),
                    message: render_story_text(&display_stage.update_message, &state),
                    patron: None,
                    target_floor: None,
                    progress: None,
                    reward_summary: None,
                    ready_to_turn_in: false,
                    lore: None,
                    arc_title: None,
                    chain_step: None,
                })
            })
            .collect();

        for quest in &state.generated_world.quests {
            if quest.status != QuestStatus::Posted {
                summaries.push(generated_quest_summary(
                    self.content.as_ref(),
                    &state,
                    quest,
                ));
            }
        }

        Ok(summaries)
    }

    pub fn completed_stage_ids(&self) -> Result<Vec<String>, Box<dyn Error>> {
        let state = self
            .state
            .lock()
            .map_err(|_| "failed to lock runtime state for completed stages")?;
        Ok(state.completed_stage_ids.iter().cloned().collect())
    }

    pub fn current_secret_progress(&self) -> Result<(usize, usize), Box<dyn Error>> {
        let state = self
            .state
            .lock()
            .map_err(|_| "failed to lock runtime state for secret progress")?;
        let secret_stages: Vec<_> = self
            .content
            .beats
            .stages
            .iter()
            .filter(|s| {
                s.advance_signals
                    .iter()
                    .any(|sig| sig.signal() == "stat_threshold")
            })
            .collect();
        let total = secret_stages.len();
        let found = secret_stages
            .iter()
            .filter(|s| !state.active_objective_stage_ids.contains(&s.id))
            .count();
        Ok((found, total))
    }
}

fn generated_quest_summary(
    content: &crate::content::types::ContentPack,
    state: &crate::engine::state::WorldState,
    quest: &crate::engine::dungeon::GeneratedQuest,
) -> QuestSummary {
    let reward_text = quest_reward_summary(content, &quest.reward);
    let ready = if let QuestObjective::DeliverParcel {
        recipient_actor_id,
        recipient_name,
        ..
    } = &quest.objective
    {
        is_quest_ready_to_turn_in(state, quest)
            && state.onstage_actors(content).any(|actor| {
                let matches_recipient = recipient_actor_id.as_deref().map_or_else(
                    || actor.name.eq_ignore_ascii_case(recipient_name.trim()),
                    |id| actor.id == id,
                );
                matches_recipient
                    && state.actor_is_in_room(content, &actor.id, &state.current_room_id)
            })
    } else {
        is_quest_ready_to_turn_in(state, quest)
    };
    QuestSummary {
        quest_id: quest.id.clone(),
        title: quest.title.clone(),
        kind: quest_kind_str(quest).to_string(),
        status: quest.status.as_str().to_string(),
        summary: quest_objective_summary(quest),
        message: quest.story.clone(),
        patron: Some(quest.patron_name.clone()),
        target_floor: Some(quest.target_floor),
        progress: Some(quest_progress_text(state, quest)),
        reward_summary: (!reward_text.is_empty()).then_some(reward_text),
        ready_to_turn_in: ready,
        lore: (quest.status == QuestStatus::Completed)
            .then(|| quest.lore.as_ref().map(|l| l.statement.clone()))
            .flatten(),
        arc_title: quest.arc_title.clone(),
        chain_step: quest.chain_step,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::content::types::BeatDefinition;
    use crate::engine::state::WorldState;
    use crate::engine::test_fixtures::minimal_test_pack;

    #[test]
    fn current_objective_summaries_includes_quest_metadata() {
        let mut content = minimal_test_pack();
        content.beats.initial_stage_ids = vec!["mq_1".to_string(), "sq_1".to_string()];
        content.beats.stages = vec![
            BeatDefinition {
                id: "mq_1".to_string(),
                quest_id: Some("teleport_scroll".to_string()),
                quest_title: Some("The Teleportation Scroll".to_string()),
                quest_kind: Some("main".to_string()),
                summary: "Find Commander Malik's safe".to_string(),
                update_message: "Infiltrate the bastion and find the safe.".to_string(),
                ..BeatDefinition::default()
            },
            BeatDefinition {
                id: "sq_1".to_string(),
                quest_id: Some("save_zayd".to_string()),
                quest_title: Some("Save the Boy Zayd".to_string()),
                quest_kind: Some("side".to_string()),
                summary: "Locate the steam prison cage".to_string(),
                update_message: "Search for Zayd in the military complex.".to_string(),
                ..BeatDefinition::default()
            },
        ];

        let runtime = CinderRuntime::new(content, false).unwrap();
        let objectives = runtime.current_objective_summaries().unwrap();

        assert_eq!(objectives.len(), 2);
        assert_eq!(objectives[0].quest_id.as_deref(), Some("teleport_scroll"));
        assert_eq!(
            objectives[0].quest_title.as_deref(),
            Some("The Teleportation Scroll")
        );
        assert_eq!(objectives[0].quest_kind.as_deref(), Some("main"));
        assert_eq!(objectives[0].summary, "Find Commander Malik's safe");

        assert_eq!(objectives[1].quest_id.as_deref(), Some("save_zayd"));
        assert_eq!(
            objectives[1].quest_title.as_deref(),
            Some("Save the Boy Zayd")
        );
        assert_eq!(objectives[1].quest_kind.as_deref(), Some("side"));
        assert_eq!(objectives[1].summary, "Locate the steam prison cage");
    }

    #[test]
    fn quest_summaries_include_history_while_failed_objectives_stay_out_of_sidebar() {
        let mut content = minimal_test_pack();
        content.beats.initial_stage_ids = vec!["active".to_string(), "failed".to_string()];
        content.beats.stages = vec![
            BeatDefinition {
                id: "completed".to_string(),
                quest_id: Some("old_quest".to_string()),
                quest_title: Some("Old Work".to_string()),
                quest_kind: Some("side".to_string()),
                summary: "The old work is done.".to_string(),
                ..BeatDefinition::default()
            },
            BeatDefinition {
                id: "active".to_string(),
                quest_id: Some("current_quest".to_string()),
                quest_title: Some("Current Work".to_string()),
                quest_kind: Some("main".to_string()),
                summary: "Keep moving.".to_string(),
                ..BeatDefinition::default()
            },
            BeatDefinition {
                id: "failed_origin".to_string(),
                quest_id: Some("failed_quest".to_string()),
                quest_title: Some("Fragile Work".to_string()),
                quest_kind: Some("side".to_string()),
                summary: "Protect the fragile work.".to_string(),
                ..BeatDefinition::default()
            },
            BeatDefinition {
                id: "failed".to_string(),
                quest_id: Some("failed_quest".to_string()),
                quest_title: Some("Fragile Work — Failed".to_string()),
                quest_kind: Some("failed".to_string()),
                summary: "The work was lost.".to_string(),
                ..BeatDefinition::default()
            },
        ];
        let mut state = WorldState::new(&content);
        state.completed_stage_ids.insert("completed".to_string());
        state
            .completed_stage_ids
            .insert("failed_origin".to_string());

        let runtime = CinderRuntime::from_state(content, state, false).unwrap();
        let objectives = runtime.current_objective_summaries().unwrap();
        assert_eq!(objectives.len(), 1);
        assert_eq!(objectives[0].quest_id.as_deref(), Some("current_quest"));

        let quests = runtime.quest_summaries().unwrap();
        assert_eq!(quests.len(), 3);
        assert_eq!(
            quests
                .iter()
                .find(|quest| quest.quest_id == "old_quest")
                .map(|quest| quest.status.as_str()),
            Some("completed")
        );
        let failed = quests
            .iter()
            .find(|quest| quest.quest_id == "failed_quest")
            .expect("failed quest is retained in history");
        assert_eq!(failed.status, "failed");
        assert_eq!(failed.title, "Fragile Work");
        assert_eq!(failed.kind, "side");
        assert_eq!(failed.summary, "The work was lost.");
    }

    #[test]
    fn secret_quests_stay_hidden_until_completed() {
        let mut content = minimal_test_pack();
        content.beats.initial_stage_ids = vec!["secret_open".to_string()];
        content.beats.stages = vec![
            BeatDefinition {
                id: "secret_open".to_string(),
                quest_id: Some("hidden_quest".to_string()),
                quest_title: Some("A Quiet Errand".to_string()),
                quest_kind: Some("secret".to_string()),
                summary: "Something stirs in the dark.".to_string(),
                ..BeatDefinition::default()
            },
            BeatDefinition {
                id: "secret_done".to_string(),
                quest_id: Some("solved_secret".to_string()),
                quest_title: Some("A Solved Secret".to_string()),
                quest_kind: Some("secret".to_string()),
                summary: "It is done.".to_string(),
                ..BeatDefinition::default()
            },
        ];
        let mut state = WorldState::new(&content);
        state.completed_stage_ids.insert("secret_done".to_string());

        let runtime = CinderRuntime::from_state(content, state, false).unwrap();
        let quests = runtime.quest_summaries().unwrap();

        assert!(
            quests.iter().all(|quest| quest.quest_id != "hidden_quest"),
            "an active secret quest must not surface in the quest log: {quests:?}"
        );
        let solved = quests
            .iter()
            .find(|quest| quest.quest_id == "solved_secret")
            .expect("a completed secret quest is revealed");
        assert_eq!(solved.kind, "secret");
        assert_eq!(solved.status, "completed");
    }
}
