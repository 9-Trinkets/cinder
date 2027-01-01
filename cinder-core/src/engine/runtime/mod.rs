use crate::content::types::{ContentPack, OpeningMenuOptionDefinition};
use crate::engine::dialogue::{DialogueGenerator, SynapseDialogueGenerator};
use crate::engine::narrative::NarrativeLines;
use crate::engine::neuron::{WorkflowDefinition, load_workflow};
use crate::engine::scripted::drain_scripted_sequences;
use crate::engine::state::{GamePhase, TurnOutcome, WorldState};
use crate::engine::turn_runner;
use crate::engine::workflows::{cinder_npc_tick_workflow_path, workflow_path_for_id};
use serde::{Deserialize, Serialize};
use std::error::Error;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ObjectiveSummary {
    pub stage_id: String,
    pub summary: String,
    pub message: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub quest_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub quest_title: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub quest_kind: Option<String>,
}

fn is_false(value: &bool) -> bool {
    !*value
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct QuestSummary {
    pub quest_id: String,
    pub title: String,
    pub kind: String,
    pub status: String,
    pub summary: String,
    pub message: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub patron: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub target_floor: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub progress: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reward_summary: Option<String>,
    #[serde(default, skip_serializing_if = "is_false")]
    pub ready_to_turn_in: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lore: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub arc_title: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub chain_step: Option<u32>,
}

pub struct CinderRuntime {
    content: Arc<ContentPack>,
    dialogue: Arc<dyn DialogueGenerator>,
    state: Arc<Mutex<WorldState>>,
    workflow: WorkflowDefinition,
    actor_tick_workflow: WorkflowDefinition,
    trace_events: bool,
    trace_dir: PathBuf,
}

impl Clone for CinderRuntime {
    fn clone(&self) -> Self {
        Self {
            content: Arc::clone(&self.content),
            dialogue: Arc::clone(&self.dialogue),
            state: Arc::clone(&self.state),
            workflow: self.workflow.clone(),
            actor_tick_workflow: self.actor_tick_workflow.clone(),
            trace_events: self.trace_events,
            trace_dir: self.trace_dir.clone(),
        }
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct PanelOption {
    pub id: String,
    pub title: String,
    pub command: String,
    pub menu_text: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub group: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct ActiveMenuInfo {
    pub prompt: String,
    pub options: Vec<OpeningMenuOptionDefinition>,
    #[serde(default)]
    pub max_selections: usize,
    #[serde(default)]
    pub min_selections: usize,
    #[serde(default)]
    pub selected_ids: Vec<String>,
}

impl CinderRuntime {
    pub fn drain_scripted_sequences(&self) -> Result<NarrativeLines, Box<dyn Error>> {
        let mut state = self
            .state
            .lock()
            .map_err(|_| "failed to lock runtime state for scripted sequences")?;
        Ok(drain_scripted_sequences(self.content.as_ref(), &mut state))
    }

    pub fn new(content: ContentPack, trace_events: bool) -> Result<Self, Box<dyn Error>> {
        Self::build_fresh(content, trace_events, None)
    }

    pub fn new_game(content: ContentPack, seed: u64) -> Result<Self, Box<dyn Error>> {
        Self::build_fresh(content, false, Some(seed))
    }

    fn build_fresh(
        content: ContentPack,
        trace_events: bool,
        campaign_seed: Option<u64>,
    ) -> Result<Self, Box<dyn Error>> {
        let workflow_id = if content.settings.workflow_id.is_empty() {
            "cinder_turn".to_string()
        } else {
            content.settings.workflow_id.clone()
        };
        let workflow = load_workflow(&workflow_path_for_id(&workflow_id))?;
        let dialogue = Arc::new(
            SynapseDialogueGenerator::new(workflow.clone())
                .map_err(|error| format!("failed to configure dialogue roles: {error}"))?,
        );
        let mut state = WorldState::new(&content);
        if let Some(seed) = campaign_seed {
            crate::engine::campaign::initialize(&content, &mut state, dialogue.as_ref(), seed)?;
        }
        Self::new_with_dialogue_generator_and_workflows(
            content,
            state,
            trace_events,
            dialogue,
            workflow,
            load_workflow(&cinder_npc_tick_workflow_path())?,
            crate::project_dir().join(".cinder-state"),
        )
    }

    pub fn from_state(
        mut content: ContentPack,
        mut state: WorldState,
        trace_events: bool,
    ) -> Result<Self, Box<dyn Error>> {
        state.generated_world.apply_to(&mut content);
        state.reconcile_authored_actor_skills(&content);

        let workflow_id = if content.settings.workflow_id.is_empty() {
            "cinder_turn".to_string()
        } else {
            content.settings.workflow_id.clone()
        };
        let workflow = load_workflow(&workflow_path_for_id(&workflow_id))?;

        let dialogue = Arc::new(
            SynapseDialogueGenerator::new(workflow.clone())
                .map_err(|error| format!("failed to configure dialogue roles: {error}"))?,
        );
        Self::new_with_dialogue_generator_and_workflows(
            content,
            state,
            trace_events,
            dialogue,
            workflow,
            load_workflow(&cinder_npc_tick_workflow_path())?,
            crate::project_dir().join(".cinder-state"),
        )
    }

    pub fn with_dialogue_generator(
        content: ContentPack,
        state: WorldState,
        dialogue: Arc<dyn DialogueGenerator>,
    ) -> Result<Self, Box<dyn Error>> {
        let workflow_id = if content.settings.workflow_id.is_empty() {
            "cinder_turn".to_string()
        } else {
            content.settings.workflow_id.clone()
        };
        let workflow = load_workflow(&workflow_path_for_id(&workflow_id))?;
        Self::new_with_dialogue_generator_and_workflows(
            content,
            state,
            false,
            dialogue,
            workflow,
            load_workflow(&cinder_npc_tick_workflow_path())?,
            crate::project_dir().join(".cinder-state"),
        )
    }

    pub fn new_game_with_dialogue_generator(
        content: ContentPack,
        dialogue: Arc<dyn DialogueGenerator>,
        seed: u64,
    ) -> Result<Self, Box<dyn Error>> {
        let mut state = WorldState::new(&content);
        crate::engine::campaign::initialize(&content, &mut state, dialogue.as_ref(), seed)?;
        Self::with_dialogue_generator(content, state, dialogue)
    }

    pub fn export_state(&self) -> Result<WorldState, Box<dyn Error>> {
        self.state
            .lock()
            .map_err(|_| "failed to lock runtime state for export".into())
            .map(|state| state.clone())
    }

    pub fn capture_gameplay_events(&self) -> Result<(), Box<dyn Error>> {
        self.state
            .lock()
            .map_err(|_| "failed to lock runtime state for event capture")?
            .gameplay_events
            .get_or_insert_with(Vec::new);
        Ok(())
    }

    pub fn take_gameplay_events(
        &self,
    ) -> Result<Vec<super::gameplay_events::GameplayEvent>, Box<dyn Error>> {
        let mut state = self
            .state
            .lock()
            .map_err(|_| "failed to lock runtime state for event collection")?;
        Ok(state
            .gameplay_events
            .as_mut()
            .map(std::mem::take)
            .unwrap_or_default())
    }

    fn new_with_dialogue_generator_and_workflows(
        mut content: ContentPack,
        mut state: WorldState,
        trace_events: bool,
        dialogue: Arc<dyn DialogueGenerator>,
        workflow: WorkflowDefinition,
        actor_tick_workflow: WorkflowDefinition,
        trace_dir: PathBuf,
    ) -> Result<Self, Box<dyn Error>> {
        state.generated_world.repair_bounty_trophies(&mut content);
        state.generated_world.apply_to(&mut content);
        state.combat.actor_stat_defs = content.stats.actor.clone();
        state.combat.pair_stat_defs = content.stats.pair.clone();
        for initial_id in &content.beats.initial_stage_ids {
            if !state.active_objective_stage_ids.contains(initial_id)
                && !state.completed_stage_ids.contains(initial_id)
            {
                state.active_objective_stage_ids.push(initial_id.clone());
            }
        }
        Ok(Self {
            state: Arc::new(Mutex::new(state)),
            content: Arc::new(content),
            dialogue,
            workflow,
            actor_tick_workflow,
            trace_events,
            trace_dir,
        })
    }

    pub fn run_turn(&self, raw_input: &str) -> Result<TurnOutcome, Box<dyn Error>> {
        let mut outcome = turn_runner::run_turn(
            Arc::clone(&self.content),
            Arc::clone(&self.dialogue),
            Arc::clone(&self.state),
            self.workflow.clone(),
            self.trace_events,
            &self.trace_dir,
            raw_input,
        )?;
        match outcome.phase {
            GamePhase::ActEnded | GamePhase::GameEnded => {
                let ended_text = &self.content.presentation.presentation_text.act_ended;
                if !ended_text.is_empty() {
                    outcome
                        .lines
                        .push(crate::engine::narrative::NarrativeLine::narration(
                            ended_text.clone(),
                        ));
                }
            }
            GamePhase::Active => {}
        };
        Ok(outcome)
    }

    /// Carries the game on after an act ends. The world is kept and only
    /// act-scoped variables are cleared. The `act_continued` signal then lets
    /// the next act begin, and the lines it produces are returned.
    pub fn continue_after_act(
        &self,
    ) -> Result<Vec<crate::engine::narrative::NarrativeLine>, Box<dyn Error>> {
        let lines = {
            let mut state = self
                .state
                .lock()
                .map_err(|_| "failed to lock runtime state for act continuation")?;
            if state.phase != GamePhase::ActEnded {
                return Ok(Vec::new());
            }
            state.phase = GamePhase::Active;
            state
                .story_vars
                .clear_scoped(crate::engine::state::VariableScope::Act);
            crate::engine::reducer::beat_advance::advance_objective_for_signal(
                &mut state,
                self.content.as_ref(),
                "act_continued",
            )
        };
        Ok(lines)
    }
}

mod actor_ticks;
mod dungeon;
mod menus;
mod queries;
mod quest_queries;
mod relationships;
mod stats_trace;

pub use self::relationships::RelationshipPair;
