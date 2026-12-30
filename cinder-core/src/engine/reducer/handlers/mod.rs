//! Event handlers for the reducer, grouped by domain.
//!
//! The reducer's `apply_events` dispatches each `WorldEvent` to a `handle_*`
//! function here. Handlers are split by responsibility so no single file
//! becomes a dumping ground:
//! * `combat` — hostile strikes and stat damage.
//! * `combat_reactions` — post-damage party reactions and narration.
//! * `speech` — dialogue memory and speech-triggered objectives.
//! * `observation` — inspecting rooms, features, and actors.
//! * `movement` — placement, relocation, and follower syncing.
//! * `menus` — menu session state and selection resolution.
//! * `items` — item acquisition, movement, and consumption.
//! * `lifecycle` — turn/time and act/session progression.
//! * `feedback` — direct player-facing output (narration, errors, help).
//! * `directives` — resolving externally-directed commands and content events.

mod combat;
mod combat_abilities;
mod combat_reactions;
mod delver_combat;
mod delver_combat_prose;
mod directives;
mod feedback;
mod item_usage;
mod items;
mod lifecycle;
mod menus;
mod movement;
mod observation;
mod party;
mod recycler;
mod shop;
mod speech;

pub(super) use combat::{handle_hostile_heal, handle_hostile_strike, handle_pair_stat_adjusted};
pub(super) use combat_abilities::{
    handle_hostile_stat_drain, handle_hostile_summon, handle_hostile_telegraph_strike,
};
pub(super) use delver_combat::{
    handle_autonomous_skill_cast, handle_autonomous_strike, handle_autonomous_use_item,
};
pub(super) use directives::handle_actor_command_used_event;
pub(super) use feedback::{
    handle_action_rejected, handle_authored_message, handle_help_shown, handle_narrative_line,
    handle_unknown_input,
};
pub(crate) use feedback::{
    handler_speaker_name, push_message, push_pack_message, push_rendered_key_text,
    render_pack_message, rendered_message_line, rendered_message_lines,
};
pub(crate) use item_usage::handle_player_used_item;
pub(super) use items::{
    handle_item_acquired, handle_item_consumed, handle_item_observed, handle_player_dropped_item,
    handle_player_took_all_items, handle_player_took_item, on_item_placed_in_room,
};
pub(super) use lifecycle::{handle_act_ended, handle_turn_started};
pub(super) use menus::{
    handle_menu_choice_made, handle_menu_opened, handle_menu_selection_toggled,
};
pub(super) use movement::{
    handle_actor_moved, handle_actor_relocated, handle_player_moved, sync_followers_to_room,
};
pub(super) use observation::{
    ActorObservationContext, handle_actor_observed, handle_actor_observed_actor,
    handle_actor_observed_feature, handle_actor_observed_room, handle_current_room_observed,
    handle_feature_observed, handle_interaction_used,
};
pub(crate) use party::handle_item_transferred;
pub(super) use party::{handle_party_order_assigned, handle_player_followed_actor};
pub(super) use shop::{handle_item_bought, handle_item_sold};
pub(super) use speech::handle_channel_message;
