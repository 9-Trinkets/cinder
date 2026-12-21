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

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct QuestSummary {
    pub quest_id: String,
    pub title: String,
    pub kind: String,
    pub status: String,
    pub summary: String,
    pub message: String,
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

    pub fn new(mut content: ContentPack, trace_events: bool) -> Result<Self, Box<dyn Error>> {
        let workflow_id = if content.settings.workflow_id.is_empty() {
            "cinder_turn".to_string()
        } else {
            content.settings.workflow_id.clone()
        };
        let workflow = load_workflow(&workflow_path_for_id(&workflow_id))?;
        let in_test = cfg!(test)
            || std::env::var("RUST_TEST_THREADS").is_ok()
            || std::env::var("CARGO_TARGET_TMPDIR").is_ok()
            || std::env::current_exe()
                .map(|p| p.to_string_lossy().contains("/deps/"))
                .unwrap_or(false);
        let dynamic_llm_env = std::env::var("CINDER_DYNAMIC_LLM").as_deref() == Ok("1")
            || std::env::var("CINDER_DYNAMIC_LLM").as_deref() == Ok("true");
        let dynamic_enabled =
            (content.settings.dynamic_content_generation && !in_test) || dynamic_llm_env;
        if dynamic_enabled {
            let is_default_gen = content
                .generator
                .generate_description(&crate::content::generator::DescriptionContext::default())
                .map(|d| d.contains("identified as"))
                .unwrap_or(false);
            if is_default_gen {
                if let Ok(neuron_gen) =
                    crate::content::generator::NeuronContentGenerator::new(workflow.clone())
                {
                    let gen_arc = Arc::new(neuron_gen);
                    content.generator = gen_arc.clone();
                    content.prefetch =
                        Arc::new(crate::content::generator::PrefetchBuffer::new(gen_arc));
                }
            }
        }
        let dialogue = Arc::new(
            SynapseDialogueGenerator::new(workflow.clone())
                .map_err(|error| format!("failed to configure dialogue roles: {error}"))?,
        );
        let state = WorldState::new(&content);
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
        state.reconcile_authored_actor_skills(&content);
        sync_dynamic_state_to_content(&mut content, &state);

        let workflow_id = if content.settings.workflow_id.is_empty() {
            "cinder_turn".to_string()
        } else {
            content.settings.workflow_id.clone()
        };
        let workflow = load_workflow(&workflow_path_for_id(&workflow_id))?;
        configure_dynamic_generator(&mut content, &workflow);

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

    pub fn export_state(&self) -> Result<WorldState, Box<dyn Error>> {
        self.state
            .lock()
            .map_err(|_| "failed to lock runtime state for export".into())
            .map(|state| state.clone())
    }

    fn new_with_dialogue_generator_and_workflows(
        content: ContentPack,
        state: WorldState,
        trace_events: bool,
        dialogue: Arc<dyn DialogueGenerator>,
        workflow: WorkflowDefinition,
        actor_tick_workflow: WorkflowDefinition,
        trace_dir: PathBuf,
    ) -> Result<Self, Box<dyn Error>> {
        let mut state = state;
        state.combat.actor_stat_defs = content.stats.actor.clone();
        state.combat.pair_stat_defs = content.stats.pair.clone();
        for initial_id in &content.beats.initial_stage_ids {
            if !state.active_objective_stage_ids.contains(initial_id)
                && !state.completed_stage_ids.contains(initial_id)
            {
                state.active_objective_stage_ids.push(initial_id.clone());
            }
        }
        crate::engine::waves::activation::seed_initial_dynamic_drops(&mut state, &content);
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
        let outcome = turn_runner::run_turn(
            Arc::clone(&self.content),
            Arc::clone(&self.dialogue),
            Arc::clone(&self.state),
            self.workflow.clone(),
            self.trace_events,
            &self.trace_dir,
            raw_input,
        )?;
        let mut outcome = self.apply_stage_assignments(outcome)?;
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

fn sync_dynamic_state_to_content(content: &mut ContentPack, state: &WorldState) {
    for item in state.dynamic_items.values() {
        content.insert_dynamic_item(item.clone());
    }
    for actor in state.dynamic_actors.values() {
        content.insert_dynamic_actor(actor.clone());
    }
    for wave in state.dynamic_waves.values() {
        content.insert_dynamic_wave(wave.clone());
    }
    for key in state.inventory.room_item_stock.keys() {
        if let Some((_room, item_id)) = key.split_once("::") {
            let _ = content.item(item_id);
        }
    }
    for item_id in state.inventory.player_inventory.keys() {
        let _ = content.item(item_id);
    }
    for actor_inv in state.inventory.actor_inventories.values() {
        for item_id in actor_inv.keys() {
            let _ = content.item(item_id);
        }
    }
}

fn is_dynamic_generation_enabled(content: &ContentPack) -> bool {
    let in_test = cfg!(test)
        || std::env::var("RUST_TEST_THREADS").is_ok()
        || std::env::var("CARGO_TARGET_TMPDIR").is_ok()
        || std::env::current_exe()
            .map(|p| p.to_string_lossy().contains("/deps/"))
            .unwrap_or(false);
    let dynamic_llm_env = std::env::var("CINDER_DYNAMIC_LLM").as_deref() == Ok("1")
        || std::env::var("CINDER_DYNAMIC_LLM").as_deref() == Ok("true");
    (content.settings.dynamic_content_generation && !in_test) || dynamic_llm_env
}

fn configure_dynamic_generator(content: &mut ContentPack, workflow: &WorkflowDefinition) {
    if !is_dynamic_generation_enabled(content) {
        return;
    }
    let is_default_gen = content
        .generator
        .generate_description(&crate::content::generator::DescriptionContext::default())
        .map(|d| d.contains("identified as"))
        .unwrap_or(false);
    if is_default_gen {
        if let Ok(neuron_gen) =
            crate::content::generator::NeuronContentGenerator::new(workflow.clone())
        {
            let gen_arc = Arc::new(neuron_gen.with_catalog(Arc::clone(&content.dynamic_drops)));
            content.generator = gen_arc.clone();
            content.prefetch = Arc::new(crate::content::generator::PrefetchBuffer::new(gen_arc));
        }
    }
}

mod actor_ticks;
mod menus;
mod queries;
mod quest_queries;
mod relationships;
mod stage_assignment;
#[cfg(test)]
mod stage_assignment_fixtures;
mod stats_trace;

pub use self::relationships::RelationshipPair;
