pub mod actor_tick;
pub mod actor_turn;
pub mod behavior;
pub mod campaign;
mod combat_cooldowns;
pub mod combat_prose;
mod combat_targets;
pub mod commands;
pub mod conditions;
pub mod conversation_memory;
pub mod delver_actions;
pub mod dialogue;
pub mod dialogue_grounding;
pub mod dungeon;
pub(crate) mod effects;
pub mod events;
pub mod gameplay_events;
pub mod generation;
pub mod hook_ids;
pub mod hooks;
pub mod hostile_actions;
pub mod interactions;
pub mod item_creation;
pub mod menus;
pub mod messaging;
mod naming;
pub mod narrative;
pub mod neuron;
pub(crate) mod orders;
mod party_policy;
mod party_scope;
pub mod reducer;
pub mod roles;
pub mod runtime;
pub mod scripted;
pub mod shop;
pub mod skills;
pub mod state;
pub mod turn_policies;
pub mod turn_runner;
pub mod waves;
pub mod workflows;

/// Shared synthetic content packs for tests and integrations (e.g. the
/// `tests/` suite). Deliberately public so integration tests can build the
/// canonical minimal pack without duplicating fixture code.
pub mod test_fixtures;
