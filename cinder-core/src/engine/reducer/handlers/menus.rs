use crate::content::types::ContentPack;
use crate::engine::hooks::apply_world_hook_effects;
use crate::engine::narrative::NarrativeLines;
use crate::engine::reducer::beat_advance::advance_objective_for_signal;
use crate::engine::reducer::context::ReduceCtx;
use crate::engine::reducer::observation::render_story_text;
use crate::engine::state::{WorldState, render_dynamic_story_text};
use serde_json::json;
pub(crate) fn handle_menu_opened(
    state: &mut WorldState,
    content: &ContentPack,
    menu_id: &str,
    lines: &mut NarrativeLines,
) {
    state.active_menu_id = Some(menu_id.to_string());
    state.pending_menu_selections.clear();
    if let Some(menu) = content.menu(menu_id) {
        lines.extend_narration(
            menu.opening_narrative_lines
                .iter()
                .map(|line| render_story_text(line, state)),
        );
    }
    lines.extend_lines(advance_objective_for_signal(
        state,
        content,
        &format!("menu_opened:{menu_id}"),
    ));
}

pub(crate) fn handle_menu_choice_made(
    ctx: &mut ReduceCtx<'_>,
    menu_id: &str,
    option_id: &str,
    title: &str,
) {
    let state = &mut *ctx.state;
    let content = ctx.content;
    let lines = &mut *ctx.lines;
    state.active_menu_id = None;
    if let Some(menu) = content.menu(menu_id) {
        if menu.max_selections > 0 && option_id == "done" {
            apply_multi_select_menu_choice(state, menu, lines);
        } else {
            apply_single_menu_choice(state, menu, option_id, title, lines);
        }
        state.pending_menu_selections.clear();
        if option_id != "done" {
            let option_lines = menu_choice_narration(content, state, menu, option_id, title);
            lines.extend_narration(option_lines);
        }
    }
    apply_world_hook_effects(
        state,
        content,
        &format!("menu.{menu_id}.selected"),
        json!({
            "menu_id": menu_id,
            "option_id": option_id,
            "title": title,
        }),
    )
    .unwrap_or_else(|error| eprintln!("[cinder] hook warning (menu.selected): {error}"));
    lines.extend_lines(advance_objective_for_signal(
        state,
        content,
        &format!("menu_selected:{menu_id}"),
    ));
}

fn apply_multi_select_menu_choice(
    state: &mut WorldState,
    menu: &crate::content::types::OpeningMenuDefinition,
    lines: &mut NarrativeLines,
) {
    let selected_ids: Vec<String> = state.pending_menu_selections.clone();
    let selected_titles =
        collect_selected_option_field(menu, &selected_ids, |opt| Some(opt.title.clone()));
    let joined_titles = selected_titles.join(", ");
    let joined_ids = selected_ids.join(", ");
    state
        .story_vars
        .set_unchecked("selection_title", &joined_titles);
    set_indexed_story_vars(state, &menu.multi_selection_var_keys, &selected_titles);
    if !menu.multi_selection_room_var_keys.is_empty() {
        let selected_rooms = collect_selected_option_field(menu, &selected_ids, |opt| {
            (!opt.room_id.is_empty()).then(|| opt.room_id.clone())
        });
        set_indexed_story_vars(state, &menu.multi_selection_room_var_keys, &selected_rooms);
    }
    if !menu.multi_selection_host_var_keys.is_empty() {
        let selected_hosts = collect_selected_option_field(menu, &selected_ids, |opt| {
            (!opt.host_actor_id.is_empty()).then(|| opt.host_actor_id.clone())
        });
        set_indexed_story_vars(state, &menu.multi_selection_host_var_keys, &selected_hosts);
    }
    if menu.multi_selection_var_keys.is_empty() && !menu.selection_var_key.is_empty() {
        state
            .story_vars
            .set_unchecked(&menu.selection_var_key, &joined_titles);
    }
    if !menu.selection_id_var_key.is_empty() {
        state
            .story_vars
            .set_unchecked(&menu.selection_id_var_key, &joined_ids);
    }
    lines.narration(render_story_text(&menu.selection_confirmation, state));
}

fn apply_single_menu_choice(
    state: &mut WorldState,
    menu: &crate::content::types::OpeningMenuDefinition,
    option_id: &str,
    title: &str,
    lines: &mut NarrativeLines,
) {
    state.story_vars.set_unchecked("selection_title", title);
    if !menu.selection_var_key.is_empty() {
        state
            .story_vars
            .set_unchecked(&menu.selection_var_key, title);
    }
    if !menu.selection_id_var_key.is_empty() {
        state
            .story_vars
            .set_unchecked(&menu.selection_id_var_key, option_id);
    }
    lines.narration(render_story_text(&menu.selection_confirmation, state));
}

fn collect_selected_option_field(
    menu: &crate::content::types::OpeningMenuDefinition,
    selected_ids: &[String],
    extract: impl Fn(&crate::content::types::OpeningMenuOptionDefinition) -> Option<String>,
) -> Vec<String> {
    selected_ids
        .iter()
        .filter_map(|id| {
            menu.options
                .iter()
                .find(|opt| opt.id == *id)
                .and_then(&extract)
        })
        .collect()
}

fn set_indexed_story_vars(state: &mut WorldState, var_keys: &[String], values: &[String]) {
    for (i, var_key) in var_keys.iter().enumerate() {
        let value = values.get(i).map(String::as_str).unwrap_or("");
        state.story_vars.set_unchecked(var_key, value);
    }
}

pub(crate) fn handle_menu_selection_toggled(
    ctx: &mut ReduceCtx<'_>,
    menu_id: &str,
    option_id: &str,
    selected: bool,
) {
    let state = &mut *ctx.state;
    let content = ctx.content;
    if let Some(menu) = content.menu(menu_id) {
        let max = menu.max_selections;
        if selected {
            if max > 0 && state.pending_menu_selections.len() >= max {
                return;
            }
            if !state
                .pending_menu_selections
                .contains(&option_id.to_string())
            {
                state.pending_menu_selections.push(option_id.to_string());
            }
        } else {
            state.pending_menu_selections.retain(|id| id != option_id);
        }
    }
}

/// The menu-level and option-level narration played when `option_id` is chosen,
/// with `{selection_title}` and the menu's selection variable filled in.
fn menu_choice_narration(
    content: &ContentPack,
    state: &WorldState,
    menu: &crate::content::types::OpeningMenuDefinition,
    option_id: &str,
    title: &str,
) -> Vec<String> {
    let option_lines = menu
        .options
        .iter()
        .chain(
            state
                .generated_menu_options
                .get(&menu.id)
                .map(|options| options.iter())
                .into_iter()
                .flatten(),
        )
        .find(|option| option.id == option_id)
        .map(|option| option.narrative_lines.as_slice())
        .unwrap_or_default();
    menu.narrative_lines
        .iter()
        .chain(option_lines.iter())
        .map(|line| {
            render_dynamic_story_text(
                &content.render_template(
                    line,
                    &[
                        ("selection_title", title),
                        (menu.selection_var_key.as_str(), title),
                    ],
                ),
                state,
            )
        })
        .collect()
}
