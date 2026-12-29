pub(crate) mod action_bar;
pub(crate) mod equipment;
pub(crate) mod highlights;
pub(crate) mod interaction;
pub(crate) mod items;
pub(crate) mod movement;
pub(crate) mod options;
pub(crate) mod overflow;
pub(crate) mod runtime;
pub(crate) mod shared;
pub(crate) mod shop;
pub(crate) mod skills;
pub(crate) mod targets;

pub(crate) use super::PanelOptionData;

#[cfg(test)]
pub(super) use action_bar::build_action_bar_and_take;
pub(super) use action_bar::{
    build_action_bar_items, build_drop_panel_options, build_use_panel_options,
};
pub(super) use equipment::build_equipment_panel_options;
pub(super) use highlights::{
    CurrentRoomHighlightInput, build_current_room_highlight_labels,
    build_transcript_highlight_labels,
};
pub(super) use options::build_panel_options;
pub(super) use overflow::build_overflow_actions;
pub(super) use runtime::{
    build_active_menu, build_look_options, build_talk_options, item_group_heading, menu_action,
};
pub(super) use shared::{
    contextual_panel_config_data, item_group, item_group_order, msg, msg_fmt, title_case,
};

#[cfg(test)]
mod action_bar_tests;
#[cfg(test)]
mod take_and_trace_tests;
#[cfg(test)]
mod use_panel_tests;
