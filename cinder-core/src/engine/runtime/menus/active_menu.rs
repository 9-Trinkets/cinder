use super::super::{ActiveMenuInfo, CinderRuntime, PanelOption};
use crate::content::types::{ContentPack, OpeningMenuDefinition, OpeningMenuOptionDefinition};
use crate::engine::menus::{menu_is_available, render_menu_prompt};
use std::error::Error;

impl CinderRuntime {
    fn menu_available_here(&self, menu: &OpeningMenuDefinition) -> Result<bool, Box<dyn Error>> {
        let state = self
            .state
            .lock()
            .map_err(|_| "failed to lock runtime state for menu availability")?;
        Ok(menu_is_available(self.content.as_ref(), menu, &state))
    }

    pub fn current_active_menu_info(&self) -> Result<Option<ActiveMenuInfo>, Box<dyn Error>> {
        let (menu_id, max_selections, min_selections, selected_ids) = {
            let state = self
                .state
                .lock()
                .map_err(|_| "failed to lock runtime state for active menu")?;
            let menu = state
                .active_menu_id
                .as_ref()
                .and_then(|id| self.content.menu(id));
            (
                state.active_menu_id.clone(),
                menu.map(|m| m.max_selections).unwrap_or(0),
                menu.map(|m| m.min_selections).unwrap_or(0),
                state.pending_menu_selections.clone(),
            )
        };
        let Some(ref menu_id) = menu_id else {
            return Ok(None);
        };
        let Some(menu) = self.content.menu(menu_id) else {
            return Ok(None);
        };
        if !self.menu_available_here(menu)? {
            return Ok(None);
        }
        let prompt = {
            let state = self
                .state
                .lock()
                .map_err(|_| "failed to lock runtime state for active menu prompt")?;
            render_menu_prompt(self.content.as_ref(), menu, &state)
        };
        Ok(Some(ActiveMenuInfo {
            prompt,
            options: menu.options.clone(),
            max_selections,
            min_selections,
            selected_ids,
        }))
    }

    pub fn relocalize_story_vars(&self) -> Result<(), Box<dyn Error>> {
        let mut state = self
            .state
            .lock()
            .map_err(|_| "failed to lock runtime state for story-var relocalization")?;
        for menu in &self.content.menus {
            if menu.selection_var_key.is_empty() || menu.selection_id_var_key.is_empty() {
                continue;
            }
            let Some(selected_id) = state
                .story_vars
                .get(&menu.selection_id_var_key)
                .map(|s| s.to_string())
            else {
                continue;
            };
            let Some(option_title) = menu
                .options
                .iter()
                .find(|option| option.id == selected_id)
                .map(|option| option.title.clone())
            else {
                continue;
            };
            state
                .story_vars
                .set_unchecked(&menu.selection_var_key, &option_title);
            state
                .story_vars
                .set_unchecked("selection_title", &option_title);
        }
        Ok(())
    }

    pub fn menu_choice_options(&self) -> Result<Option<Vec<PanelOption>>, Box<dyn Error>> {
        let menu_id = {
            let state = self
                .state
                .lock()
                .map_err(|_| "failed to lock runtime state for menu")?;
            state.active_menu_id.clone()
        };
        let Some(ref menu_id) = menu_id else {
            return Ok(None);
        };
        let Some(menu) = self.content.menu(menu_id) else {
            return Ok(None);
        };
        if !self.menu_available_here(menu)? {
            return Ok(None);
        }
        Ok(Some(render_menu_choice_options(
            self.content.as_ref(),
            menu,
            &menu.options,
        )))
    }
}

fn render_menu_choice_options(
    content: &ContentPack,
    menu: &OpeningMenuDefinition,
    options: &[OpeningMenuOptionDefinition],
) -> Vec<PanelOption> {
    let mut result: Vec<PanelOption> = options
        .iter()
        .enumerate()
        .map(|(index, option)| PanelOption {
            id: option.id.clone(),
            title: option.title.clone(),
            command: (index + 1).to_string(),
            menu_text: option.menu_text.clone(),
            group: None,
        })
        .collect();
    if menu.max_selections > 0 {
        result.push(PanelOption {
            id: "done".to_string(),
            title: content
                .render_message("ui.menu_done", &[])
                .unwrap_or_default(),
            command: "done".to_string(),
            menu_text: content
                .render_message("ui.menu_confirm_selection", &[])
                .unwrap_or_default(),
            group: None,
        });
    }
    result
}
