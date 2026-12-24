//! Turn-time rules that decide which actions are on an actor's turn menu
//! and why unavailable actions are blocked.

mod availability;

pub use availability::{
    ActionStatus, CommandAvailabilityIssue, CommandItemState, action_is_available, action_status,
    command_availability_issue_for_actor_in_room,
};

pub(crate) use availability::{
    action_is_available_for_actor, command_availability_issue, command_unavailable_message,
    story_var_is_truthy,
};
