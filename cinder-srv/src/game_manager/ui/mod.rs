mod action_helpers;
mod minimap;
mod panels;
mod sidebar;
pub mod types;

#[cfg(test)]
mod interaction_panel_tests;
#[cfg(test)]
mod skills_items_tests;
#[cfg(test)]
pub(crate) mod test_pack;
#[cfg(test)]
mod ui_tests;

pub use types::*;

use self::action_helpers::{
    append_stage_menu_overflow_actions, droppable_inventory_items, menu_option_data,
    usable_inventory_items,
};

use cinder_core::content::loader;
use cinder_core::content::types::{ActionSurface, ContentPack, PanelDataSource};
use cinder_core::engine::runtime::CinderRuntime;
use cinder_core::engine::state::{GamePhase, WorldState};

use self::minimap::build_minimap;
pub(crate) use self::panels::shared::msg;
use self::panels::{
    CurrentRoomHighlightInput, build_action_bar_items, build_active_menu,
    build_current_room_highlight_labels, build_drop_panel_options, build_equipment_panel_options,
    build_look_options, build_overflow_actions, build_panel_options, build_talk_options,
    build_transcript_highlight_labels, build_use_panel_options, menu_action,
};
use self::sidebar::{
    build_current_room_items, build_equipped_items, build_inventory, build_party_members,
    build_player_skills, build_player_status,
};

/// The borrowed runtime, content pack, and exported state shared by the panel
/// builders, so each builder does not re-thread the same three references.
pub(crate) struct UiContext<'a> {
    pub runtime: &'a CinderRuntime,
    pub content: &'a ContentPack,
    pub state: &'a WorldState,
}

pub(super) fn build_ui_snapshot(
    runtime: &CinderRuntime,
    pack_id: &str,
    _transcript_lines: &[String],
) -> Result<UiSnapshot, String> {
    let time_label = runtime
        .current_time_label()
        .map_err(|error| error.to_string())?;
    let day_number = runtime
        .current_day_number()
        .map_err(|error| error.to_string())?;
    let objectives: Vec<ObjectiveItem> = runtime
        .current_objective_summaries()
        .map_err(|error| error.to_string())?
        .into_iter()
        .map(|item| ObjectiveItem {
            stage_id: item.stage_id,
            summary: item.summary,
            message: item.message,
            quest_id: item.quest_id,
            quest_title: item.quest_title,
            quest_kind: item.quest_kind,
        })
        .collect();
    let quests = runtime
        .quest_summaries()
        .map_err(|error| error.to_string())?
        .into_iter()
        .map(|quest| QuestItem {
            quest_id: quest.quest_id,
            title: quest.title,
            kind: quest.kind,
            status: quest.status,
            summary: quest.summary,
            message: quest.message,
            patron: quest.patron,
            target_floor: quest.target_floor,
            progress: quest.progress,
            reward_summary: quest.reward_summary,
            ready_to_turn_in: quest.ready_to_turn_in,
            lore: quest.lore,
            arc_title: quest.arc_title,
            chain_step: quest.chain_step,
        })
        .collect();
    let (secrets_found, secrets_total) = runtime
        .current_secret_progress()
        .map_err(|error| error.to_string())?;
    let objective_message = objectives
        .iter()
        .find(|o| o.quest_kind.as_deref() == Some("main"))
        .or_else(|| objectives.first())
        .map(|objective| {
            if !objective.message.is_empty() {
                objective.message.clone()
            } else {
                objective.summary.clone()
            }
        })
        .unwrap_or_default();
    let locales = loader::available_locales(&loader::pack_dir(pack_id))
        .map_err(|error| error.to_string())?
        .into_iter()
        .map(|locale| LocaleItem {
            code: locale.code,
            label: locale.label,
        })
        .collect();
    let content = runtime.content();

    let current_room_id = runtime
        .current_room_id()
        .map_err(|error| error.to_string())?;
    let current_room_name = content
        .room(&current_room_id)
        .map(|room| room.title.clone())
        .unwrap_or(current_room_id.clone());
    let current_room_floor = content.room_floor(&current_room_id).map(str::to_string);
    let followed_actor_name = runtime
        .followed_actor_id()
        .map_err(|error| error.to_string())?
        .and_then(|id| runtime.actor_display_name(&id).ok().flatten());

    let state = runtime.export_state().map_err(|e| e.to_string())?;
    let party = build_party_members(runtime, &state, content);

    let (mut action_bar_actions, take_panel_options, give_panel_options) =
        build_action_bar_items(content, &state, &party);
    let use_panel_options = build_use_panel_options(content, &state);
    let panels = PanelOptionGroups {
        take: take_panel_options,
        use_item: use_panel_options.clone(),
        give: give_panel_options,
        drop: build_drop_panel_options(content, &state),
        equipment: build_equipment_panel_options(content, &state),
    };
    let look_options = build_look_options(runtime)?;
    let talk_options = build_talk_options(runtime)?;
    let active_menu = build_active_menu(runtime)?;
    let exit_labels = runtime
        .current_room_exit_labels()
        .map_err(|e| e.to_string())?;
    let current_room_items = build_current_room_items(content, &state, &current_room_id);
    let interactable_labels = build_current_room_highlight_labels(
        content,
        &state,
        &CurrentRoomHighlightInput {
            look_options: &look_options,
            exit_labels: &exit_labels,
            current_room_items: &current_room_items,
        },
    );
    let transcript_highlight_labels = build_transcript_highlight_labels(content, &state);

    // An open menu is answered from the action bar like any other action.
    let menu_panel = active_menu.as_ref().map(|menu| menu_action(content, menu));
    if let Some((action, _)) = &menu_panel {
        action_bar_actions.push(action.clone());
    }

    let bar_ids: Vec<&str> = action_bar_actions
        .iter()
        .map(|action| action.id.as_str())
        .collect();
    let ctx = UiContext {
        runtime,
        content,
        state: &state,
    };
    let overflow_actions = build_overflow_actions(&ctx, &bar_ids, &panels, &party)?;
    let mut panel_options = build_panel_options(&ctx, panels)?;
    panel_options.extend(sidebar::build_party_order_panels(content, &state, &party));
    if let Some((_, options)) = menu_panel {
        panel_options.insert("menu".to_string(), options);
    }

    // If a feature-interaction action on the bar has exactly one option in the
    // current room, specialize its button label to that option's title (e.g.
    // "Enjoy snack with Dad"). When it isn't a list-layout picker, also attach
    // `direct_command` so clicking executes in a single step.
    for action in &mut action_bar_actions {
        let is_feature_interaction = action
            .panel_config
            .as_ref()
            .is_some_and(|cfg| cfg.data_source == PanelDataSource::FeatureInteractions);
        let is_list_layout = action
            .panel_config
            .as_ref()
            .and_then(|cfg| cfg.layout.as_deref())
            == Some("list");
        let panel_key = action.panel.as_deref().unwrap_or(&action.id);
        if is_feature_interaction
            && let Some(options) = panel_options.get(panel_key)
            && options.len() == 1
        {
            action.label = options[0].title.clone();
            if !is_list_layout && !options[0].disabled {
                action.direct_command = options[0].command.clone();
            }
        }
    }

    let sidebar_actions: Vec<String> = content
        .actions
        .iter()
        .filter(|a| a.player_enabled && a.ui.has_surface(ActionSurface::Sidebar))
        .map(|a| a.id.clone())
        .collect();

    let sidebar_sections = content.visible_sidebar_sections(&state);
    let show_map = sidebar_sections.iter().any(|id| id == "map");
    let show_quests = sidebar_sections.iter().any(|id| id == "quests");
    let show_relationships = sidebar_sections.iter().any(|id| id == "relationships");

    let (objectives, quests, objective_message) = if show_quests {
        (objectives, quests, objective_message)
    } else {
        (Vec::new(), Vec::new(), String::new())
    };

    Ok(UiSnapshot {
        pack_id: pack_id.to_string(),
        turn_number: state.clock.turn_number,
        title: content.opening.title.clone(),
        time_label,
        npc_tick_interval_ms: content.settings.npc_tick_interval_ms,
        day_number,
        current_room_name,
        current_room_floor,
        followed_actor_name,
        help_text: runtime.help_text(),
        about_body: content.ui_text.about_body.clone(),
        current_locale: content.locale.clone(),
        locale_options: locales,
        objectives,
        quests,
        objective_message,
        secrets_found,
        secrets_total,
        rooms: menu_option_data(
            runtime
                .panel_options(&PanelDataSource::Exits)
                .map_err(|error| error.to_string())?,
        ),
        follow_options: menu_option_data(
            runtime
                .follow_actor_options()
                .map_err(|error| error.to_string())?,
        ),
        show_player_input: content.settings.show_player_input,
        show_clock: content.settings.show_clock,
        action_bar_actions,
        overflow_actions,
        sidebar_actions,
        look_options,
        interactable_labels,
        transcript_highlight_labels,
        talk_options,
        panel_options,
        active_menu,
        ui_text: content.ui_text.clone(),
        game_over: state.phase != GamePhase::Active,
        party,
        player: build_player_status(&state, content),
        skills: build_player_skills(&state, content),
        minimap: if show_map {
            build_minimap(&state, content, &current_room_id)
        } else {
            None
        },
        sidebar_sections,
        current_room_items,
        equipped_items: build_equipped_items(&state, content),
        inventory: build_inventory(runtime, &state, content, &use_panel_options),
        relationship_pairs: if show_relationships {
            runtime.relationship_pairs().unwrap_or_default()
        } else {
            Vec::new()
        },
        theme: content.settings.theme.clone(),
        pending_transition: runtime
            .pending_transition_info()
            .map_err(|error| error.to_string())?,
    })
}
