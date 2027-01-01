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
        let intro = &self.content.opening.intro_text;
        Ok(match self.campaign_opening()? {
            Some(opening) if !intro.is_empty() => format!("{opening}\n\n{intro}"),
            Some(opening) => opening,
            None => intro.clone(),
        })
    }

    fn campaign_opening(&self) -> Result<Option<String>, Box<dyn Error>> {
        let state = self
            .state
            .lock()
            .map_err(|_| "failed to lock runtime state for intro")?;
        Ok(state
            .generated_world
            .campaign
            .as_ref()
            .map(|charter| charter.opening.clone()))
    }

    pub fn current_intro_lines(
        &self,
    ) -> Result<Vec<crate::engine::narrative::NarrativeLine>, Box<dyn Error>> {
        use crate::engine::narrative::NarrativeLine;

        let mut lines = self
            .campaign_opening()?
            .into_iter()
            .map(NarrativeLine::narration)
            .collect::<Vec<_>>();
        if !self.content.opening.intro_lines.is_empty() {
            lines.extend(self.content.opening.intro_lines.iter().flat_map(|msg| {
                crate::engine::reducer::handlers::render_pack_message(
                    &self.content,
                    None,
                    msg,
                    msg.text().to_string(),
                )
            }));
        } else {
            lines.extend(
                self.content
                    .opening
                    .intro_text
                    .split("\n\n")
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .map(|p| NarrativeLine::narration(p.to_string())),
            );
        }
        Ok(lines)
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

    pub fn feature_item_count(
        &self,
        room_id: &str,
        feature_id: &str,
        item_id: &str,
    ) -> Result<u32, Box<dyn Error>> {
        let state = self
            .state
            .lock()
            .map_err(|_| "failed to lock runtime state for feature item count")?;
        Ok(state.feature_item_count(room_id, feature_id, item_id))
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
        if state.transcript.last().map(String::as_str) != Some(line) {
            state.transcript.push(line.to_string());
        }
        Ok(())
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

    pub fn consume_pending_projector_narrative_lines(
        &self,
    ) -> Result<Vec<crate::engine::narrative::NarrativeLine>, Box<dyn Error>> {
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

    /// Returns transition metadata when an uncharted dungeon floor awaits generation.
    pub fn pending_transition_info(
        &self,
    ) -> Result<Option<crate::engine::dungeon::PendingTransitionInfo>, Box<dyn Error>> {
        let state = self
            .state
            .lock()
            .map_err(|_| "failed to lock runtime state for pending transition")?;
        let Some(floor_number) = state.pending_floor_generation else {
            return Ok(None);
        };
        let dungeon = self.content.settings.dungeon.as_ref();
        let heading = dungeon
            .and_then(|d| d.transition_heading.as_deref())
            .map(|tpl| tpl.replace("{floor}", &floor_number.to_string()))
            .unwrap_or_else(|| format!("Descending to Floor {floor_number}..."));
        let subtitle = dungeon
            .and_then(|d| d.transition_subtitle.as_deref())
            .map(str::to_string)
            .unwrap_or_else(|| "Charting the uncharted depths ahead...".to_string());
        Ok(Some(crate::engine::dungeon::PendingTransitionInfo {
            floor_number,
            heading,
            subtitle,
        }))
    }
}
