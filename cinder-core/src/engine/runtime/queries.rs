use super::CinderRuntime;
use crate::content::types::{
    ActionDefinition, ContentPack, ItemStorageTarget, OpeningMovieDefinition,
};
use crate::engine::commands::player_command_help_text;
use crate::engine::neuron::WorkflowDefinition;
use crate::engine::state::display_actor_name;
use std::collections::HashMap;
use std::error::Error;

impl CinderRuntime {
    pub fn current_intro_text(&self) -> Result<String, Box<dyn Error>> {
        Ok(self.content.opening.intro_text.clone())
    }

    pub fn current_intro_lines(
        &self,
    ) -> Result<Vec<crate::engine::narrative::NarrativeLine>, Box<dyn Error>> {
        use crate::content::types::{PackMessage, PackMessageVoice};
        use crate::engine::narrative::NarrativeLine;

        if !self.content.opening.intro_lines.is_empty() {
            let lines = self
                .content
                .opening
                .intro_lines
                .iter()
                .map(|msg| match msg {
                    PackMessage::Narration(text) => NarrativeLine::narration(text.clone()),
                    PackMessage::Voiced {
                        voice,
                        text,
                        speaker,
                        target,
                    } => match voice {
                        PackMessageVoice::Speaker => {
                            let speaker_name = speaker
                                .as_deref()
                                .and_then(|id| self.content.actor(id))
                                .map(|a| a.name.clone())
                                .or_else(|| speaker.clone())
                                .unwrap_or_else(|| "Speaker".to_string());
                            let target_name = target
                                .as_deref()
                                .and_then(|id| self.content.actor(id))
                                .map(|a| a.name.clone())
                                .or_else(|| target.clone());
                            NarrativeLine::speech(speaker_name, target_name, text.clone())
                        }
                        PackMessageVoice::System => NarrativeLine::system(text.clone()),
                        PackMessageVoice::Handler => NarrativeLine::narration(text.clone()),
                        PackMessageVoice::Narration => NarrativeLine::narration(text.clone()),
                    },
                })
                .collect();
            Ok(lines)
        } else {
            let lines = self
                .content
                .opening
                .intro_text
                .split("\n\n")
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(|p| NarrativeLine::narration(p.to_string()))
                .collect();
            Ok(lines)
        }
    }

    pub fn actor_display_name(&self, actor_id: &str) -> Result<Option<String>, Box<dyn Error>> {
        let state = self
            .state
            .lock()
            .map_err(|_| "failed to lock runtime state for actor display name")?;
        Ok(state
            .actor(&self.content, actor_id)
            .map(|actor| display_actor_name(&state, actor)))
    }

    pub fn current_time_label(&self) -> Result<String, Box<dyn Error>> {
        let state = self
            .state
            .lock()
            .map_err(|_| "failed to lock runtime state for current time")?;
        Ok(state.current_time_label())
    }

    pub fn current_day_number(&self) -> Result<u32, Box<dyn Error>> {
        let state = self
            .state
            .lock()
            .map_err(|_| "failed to lock runtime state for current day")?;
        Ok(state.current_day_number())
    }

    pub fn current_room_id(&self) -> Result<String, Box<dyn Error>> {
        let state = self
            .state
            .lock()
            .map_err(|_| "failed to lock runtime state for room id")?;
        Ok(state.current_room_id.clone())
    }

    pub fn followed_actor_id(&self) -> Result<Option<String>, Box<dyn Error>> {
        let state = self
            .state
            .lock()
            .map_err(|_| "failed to lock runtime state for followed actor")?;
        Ok(state.relations.followed_actor_id.clone())
    }

    pub fn has_item_in_storage(
        &self,
        item_id: &str,
        storage: ItemStorageTarget,
    ) -> Result<bool, Box<dyn Error>> {
        let state = self
            .state
            .lock()
            .map_err(|_| "failed to lock runtime state for inventory")?;
        Ok(state.has_item_in_storage(item_id, storage, &state.current_room_id))
    }

    pub fn inventory_items(&self) -> Result<HashMap<String, u32>, Box<dyn Error>> {
        let state = self
            .state
            .lock()
            .map_err(|_| "failed to lock runtime state for inventory")?;
        Ok(state.inventory.player_inventory.clone())
    }

    pub fn current_room_item_count(&self, item_id: &str) -> Result<u32, Box<dyn Error>> {
        let state = self
            .state
            .lock()
            .map_err(|_| "failed to lock runtime state for room items")?;
        Ok(state.item_count_in_storage(
            item_id,
            ItemStorageTarget::CurrentRoom,
            &state.current_room_id,
        ))
    }

    pub fn feature_item_count(
        &self,
        room_id: &str,
        feature_id: &str,
        consumable_id: &str,
    ) -> Result<u32, Box<dyn Error>> {
        let state = self
            .state
            .lock()
            .map_err(|_| "failed to lock runtime state for consumable stock")?;
        Ok(state.feature_item_count(room_id, feature_id, consumable_id))
    }

    pub fn active_stage_ids(&self) -> Result<Vec<String>, Box<dyn Error>> {
        let state = self
            .state
            .lock()
            .map_err(|_| "failed to lock runtime state for stages")?;
        Ok(state.active_objective_stage_ids.clone())
    }

    pub fn action_is_available(&self, action: &ActionDefinition) -> Result<bool, Box<dyn Error>> {
        let state = self
            .state
            .lock()
            .map_err(|_| "failed to lock runtime state for action availability")?;
        Ok(super::super::turn_policies::action_is_available(
            self.content.as_ref(),
            &state,
            action,
            &state.current_room_id,
        ))
    }

    pub fn set_transcript(&self, lines: Vec<String>) -> Result<(), Box<dyn Error>> {
        let mut state = self
            .state
            .lock()
            .map_err(|_| "failed to lock runtime state for transcript")?;
        state.transcript = lines;
        Ok(())
    }

    pub fn push_transcript_line(&self, line: &str) -> Result<(), Box<dyn Error>> {
        let mut state = self
            .state
            .lock()
            .map_err(|_| "failed to lock runtime state for transcript")?;
        state.last_transcript_line = Some(line.to_string());
        if state.transcript.last().map(String::as_str) != Some(line) {
            state.transcript.push(line.to_string());
        }
        Ok(())
    }

    pub fn last_transcript_line(&self) -> Result<Option<String>, Box<dyn Error>> {
        let state = self
            .state
            .lock()
            .map_err(|_| "failed to lock runtime state for transcript")?;
        Ok(state.last_transcript_line.clone())
    }

    pub fn help_text(&self) -> String {
        let available_commands = player_command_help_text(self.content.as_ref());
        self.content.render_template(
            &self.content.opening.help_text,
            &[("available_commands", available_commands.as_str())],
        )
    }

    /// Visible exit labels of the current room (used for text highlighting).
    pub fn current_room_exit_labels(&self) -> Result<Vec<String>, Box<dyn Error>> {
        let state = self
            .state
            .lock()
            .map_err(|_| "failed to lock runtime state for exit labels")?;
        let Some(room) = self.content.room(&state.current_room_id) else {
            return Ok(Vec::new());
        };
        Ok(room
            .exits
            .iter()
            .filter(|exit| self.content.exit_is_open(&state, &room.id, exit))
            .map(|exit| exit.label.clone())
            .collect())
    }

    pub fn content(&self) -> &ContentPack {
        self.content.as_ref()
    }

    pub fn workflow(&self) -> &WorkflowDefinition {
        &self.workflow
    }

    pub fn consume_pending_projector_sequence(
        &self,
    ) -> Result<Option<OpeningMovieDefinition>, Box<dyn Error>> {
        let mut state = self
            .state
            .lock()
            .map_err(|_| "failed to lock runtime state for projector sequence")?;
        let Some(sequence_id) = state.pending_projector_sequence_id.take() else {
            return Ok(None);
        };
        let found = self
            .content
            .movies
            .iter()
            .find(|movie| movie.id == sequence_id)
            .cloned()
            .map(|mut movie| {
                for frame in &mut movie.frames {
                    if frame.text.is_empty()
                        && !frame.text_item.is_empty()
                        && let Some(item) = self.content.item(&frame.text_item)
                    {
                        frame.text = item.description.clone();
                    }
                }
                movie
            });
        Ok(found)
    }

    pub fn consume_pending_projector_narrative_lines(&self) -> Result<Vec<String>, Box<dyn Error>> {
        let mut state = self
            .state
            .lock()
            .map_err(|_| "failed to lock runtime state for projector narrative")?;
        Ok(std::mem::take(&mut state.pending_projector_narrative_lines))
    }

    pub fn consume_pending_paced_reveal(&self) -> Result<bool, Box<dyn Error>> {
        let mut state = self
            .state
            .lock()
            .map_err(|_| "failed to lock runtime state for paced reveal")?;
        Ok(std::mem::take(&mut state.pending_paced_reveal))
    }
}
