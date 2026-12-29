use crate::content::types::{ActionDefinition, CommandEffect, ContentPack, PanelDataSource};
use crate::engine::state::{ActorStance, WorldState};

mod rules;

/// Why a specific item-related effect cannot run right now.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CommandItemState {
    /// The item the effect needs is not in the relevant storage.
    NoneHeld(String),
    /// `EquipItem` for an item that is already worn.
    AlreadyEquipped(String),
    /// `UnequipItem` for an item that is not currently worn.
    NotEquipped(String),
}

/// The single reason an action is unavailable, produced by the first failing
/// [`AvailabilityRule`]. Ordered from most fundamental to most situational so
/// the message points at the most useful blocker.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CommandAvailabilityIssue {
    MissingSkill,
    /// One of the action's `when` conditions does not hold.
    ConditionNotMet,
    /// A `when` `item:<id>` condition failed because the player lacks the item.
    MissingItem(String),
    /// A `when` `room:<id>` condition failed because the player is in another room.
    WrongRoom(String),
    /// The action is on cooldown for a number of turns.
    OnCooldown {
        remaining_turns: u32,
    },
    /// A command effect needs a specific item state that does not hold.
    ItemState(CommandItemState),
}

/// Everything an [`AvailabilityRule`] needs to decide whether an action may be
/// attempted. `room_id` is the room the check is evaluated in (the current room
/// for the player, the actor's own room for NPCs), which may differ from
/// `state.current_room_id`.
pub(crate) struct AvailabilityContext<'a> {
    pub(crate) content: &'a ContentPack,
    pub(crate) state: &'a WorldState,
    pub(crate) action: &'a ActionDefinition,
    pub(crate) actor_id: &'a str,
    pub(crate) room_id: &'a str,
}

/// One composable rule deciding whether an action is available. The first rule
/// that returns `Err` is the reported [`CommandAvailabilityIssue`]; when every
/// rule returns `Ok`, the action is available.
pub(crate) trait AvailabilityRule {
    fn check(&self, ctx: &AvailabilityContext<'_>) -> Result<(), CommandAvailabilityIssue>;
}

/// Runs the shared rule chain, returning the first unmet requirement (if any).
pub(crate) fn evaluate_availability(
    ctx: &AvailabilityContext<'_>,
) -> Result<(), CommandAvailabilityIssue> {
    for rule in rules::availability_rules() {
        rule.check(ctx)?;
    }
    Ok(())
}

pub(crate) fn command_availability_issue(
    content: &ContentPack,
    state: &WorldState,
    action: &ActionDefinition,
) -> Option<CommandAvailabilityIssue> {
    command_availability_issue_for_actor(
        content,
        state,
        action,
        &content.settings.combat.player_actor_id,
    )
}

pub(crate) fn command_availability_issue_for_actor(
    content: &ContentPack,
    state: &WorldState,
    action: &ActionDefinition,
    actor_id: &str,
) -> Option<CommandAvailabilityIssue> {
    command_availability_issue_for_actor_in_room(
        content,
        state,
        action,
        actor_id,
        &state.current_room_id,
    )
}

pub fn command_availability_issue_for_actor_in_room(
    content: &ContentPack,
    state: &WorldState,
    action: &ActionDefinition,
    actor_id: &str,
    room_id: &str,
) -> Option<CommandAvailabilityIssue> {
    evaluate_availability(&AvailabilityContext {
        content,
        state,
        action,
        actor_id,
        room_id,
    })
    .err()
}

pub(crate) use crate::engine::conditions::story_var_is_truthy;

pub(crate) fn command_unavailable_message(
    content: &ContentPack,
    action: &ActionDefinition,
    issue: &CommandAvailabilityIssue,
) -> String {
    let verb = action.command.to_ascii_lowercase();
    match issue {
        CommandAvailabilityIssue::MissingSkill | CommandAvailabilityIssue::ConditionNotMet => {
            content
                .render_message("error.command_not_now", &[("verb", verb.as_str())])
                .unwrap_or_default()
        }
        CommandAvailabilityIssue::MissingItem(item_id) => {
            let label = content.item_label(item_id);
            content
                .render_message("error.missing_item", &[("label", label)])
                .unwrap_or_default()
        }
        CommandAvailabilityIssue::WrongRoom(room_id) => {
            let needed = content
                .room(room_id)
                .map(|room| room.title.as_str())
                .unwrap_or("another room");
            let command_lower = action.command.to_lowercase();
            content
                .render_message(
                    "error.cannot_command_here",
                    &[("command", command_lower.as_str()), ("room", needed)],
                )
                .unwrap_or_default()
        }
        CommandAvailabilityIssue::OnCooldown { remaining_turns } => {
            let turns_str = remaining_turns.to_string();
            content
                .render_message(
                    "error.action_on_cooldown",
                    &[("turns", &turns_str), ("verb", verb.as_str())],
                )
                .unwrap_or_else(|| {
                    format!("That action is recharging. Ready in {remaining_turns} turn(s).")
                })
        }
        CommandAvailabilityIssue::ItemState(state) => {
            let item_label = |item_id: &str| {
                content
                    .item(item_id)
                    .map(|item| item.label.clone())
                    .unwrap_or_default()
            };
            match state {
                CommandItemState::NoneHeld(item_id) => content
                    .render_message(&format!("item.{item_id}.none_held"), &[])
                    .or_else(|| content.render_message("item.none_held", &[]))
                    .unwrap_or_default(),
                CommandItemState::AlreadyEquipped(item_id) => {
                    let label = item_label(item_id);
                    content
                        .render_message("equipment.already_equipped", &[("item", label.as_str())])
                        .unwrap_or_default()
                }
                CommandItemState::NotEquipped(item_id) => {
                    let label = item_label(item_id);
                    content
                        .render_message("equipment.not_equipped", &[("item", label.as_str())])
                        .unwrap_or_default()
                }
            }
        }
    }
}

/// The availability status of an action for the action bar / menus.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ActionStatus {
    /// Fully available.
    Available,
    /// Available in this context, but recharging on cooldown.
    Cooldown { remaining_turns: u32 },
    /// Unavailable (wrong room, no targets, unmet conditions, missing item).
    Unavailable,
}

pub fn action_status(
    content: &ContentPack,
    state: &WorldState,
    action: &ActionDefinition,
    context_room_id: &str,
) -> ActionStatus {
    if !action_has_available_target(content, state, action, context_room_id) {
        return ActionStatus::Unavailable;
    }
    match command_availability_issue_for_actor_in_room(
        content,
        state,
        action,
        &content.settings.combat.player_actor_id,
        context_room_id,
    ) {
        None => ActionStatus::Available,
        Some(CommandAvailabilityIssue::OnCooldown { remaining_turns }) => {
            ActionStatus::Cooldown { remaining_turns }
        }
        Some(_) => ActionStatus::Unavailable,
    }
}

pub fn action_is_available(
    content: &ContentPack,
    state: &WorldState,
    action: &ActionDefinition,
    context_room_id: &str,
) -> bool {
    evaluate_availability(&AvailabilityContext {
        content,
        state,
        action,
        actor_id: &content.settings.combat.player_actor_id,
        room_id: context_room_id,
    })
    .is_ok()
        && action_has_available_target(content, state, action, context_room_id)
}

/// Whether a target-selection action currently has at least one eligible
/// target. This is the generic "hide when there are no targets" rule: an
/// action whose panel selects a target (actors in the room, or craftable
/// items) is hidden while its target list is empty. Informational panels
/// (`features`/look, `exits`/move) are never hidden here.
fn action_has_available_target(
    content: &ContentPack,
    state: &WorldState,
    action: &ActionDefinition,
    room_id: &str,
) -> bool {
    let Some(panel_config) = &action.ui.panel_config else {
        return true;
    };
    match panel_config.data_source {
        PanelDataSource::ActorsInRoom => {
            has_available_room_actor_target(content, state, action, room_id)
        }
        PanelDataSource::CraftableItems => {
            has_available_craftable_target(content, state, action, room_id)
        }
        PanelDataSource::Exits
        | PanelDataSource::MovementOptions
        | PanelDataSource::Features
        | PanelDataSource::FollowActors => true,
        PanelDataSource::ActorInteractions
        | PanelDataSource::InteractionTargets
        | PanelDataSource::FeatureInteractions
        | PanelDataSource::MovementInteractions => has_available_interaction_panel(
            content,
            state,
            action,
            room_id,
            &panel_config.data_source,
        ),
        PanelDataSource::Skills | PanelDataSource::ItemActions => has_available_collection_panel(
            content,
            state,
            action,
            room_id,
            &panel_config.data_source,
        ),
        PanelDataSource::TeleportAnchors => {
            state.chalk_anchors.iter().any(|id| id != room_id)
                || content.teleports.permanent_anchors.iter().any(|anchor| {
                    anchor.room_id != room_id && content.teleport_anchor_is_armed(state, anchor)
                })
        }
        PanelDataSource::LooseRoomItems => {
            state
                .loose_room_items(room_id)
                .iter()
                .any(|(item_id, _)| content.item(item_id).is_none_or(|item| item.is_takeable()))
                || !state.takeable_feature_items(content, room_id).is_empty()
        }
        PanelDataSource::InventoryItems => state
            .inventory
            .player_inventory
            .iter()
            .any(|(_, count)| *count > 0),
        PanelDataSource::RangedTargets => has_available_ranged_target(content, state, room_id),
        PanelDataSource::CastableSkills => has_available_castable_skill(content, state, room_id),
        PanelDataSource::Shop => {
            crate::engine::shop::room_merchant(content, state, room_id).is_some()
        }
    }
}

fn has_available_actor_interaction(content: &ContentPack, state: &WorldState) -> bool {
    crate::engine::interactions::room_interactions(content, state)
        .iter()
        .any(|offered| offered.is_actor())
}

fn has_available_interaction_panel(
    content: &ContentPack,
    state: &WorldState,
    action: &ActionDefinition,
    room_id: &str,
    data_source: &PanelDataSource,
) -> bool {
    match data_source {
        PanelDataSource::ActorInteractions => has_available_actor_interaction(content, state),
        PanelDataSource::FeatureInteractions => {
            crate::engine::interactions::room_interactions(content, state)
                .iter()
                .any(|offered| !offered.is_actor() && !offered.interaction.moves_player())
        }
        PanelDataSource::MovementInteractions => {
            crate::engine::interactions::room_interactions(content, state)
                .iter()
                .any(|offered| !offered.is_actor() && offered.interaction.moves_player())
        }
        PanelDataSource::InteractionTargets => {
            has_available_interaction_target(content, state, action, room_id)
        }
        _ => false,
    }
}

fn has_available_collection_panel(
    content: &ContentPack,
    state: &WorldState,
    action: &ActionDefinition,
    room_id: &str,
    data_source: &PanelDataSource,
) -> bool {
    match data_source {
        PanelDataSource::Skills => has_available_skill_action(content, state, action, room_id),
        PanelDataSource::ItemActions => {
            state
                .inventory
                .player_inventory
                .values()
                .any(|count| *count > 0)
                || !state.inventory.equipment.is_empty()
        }
        _ => false,
    }
}

fn has_available_interaction_target(
    content: &ContentPack,
    state: &WorldState,
    action: &ActionDefinition,
    room_id: &str,
) -> bool {
    has_available_room_actor_target(content, state, action, room_id)
        || crate::engine::interactions::room_interactions(content, state)
            .iter()
            .any(|offered| !offered.is_actor() && !offered.interaction.moves_player())
        || (content.player_can_take_items()
            && (state
                .loose_room_items(room_id)
                .iter()
                .any(|(item_id, _)| content.item(item_id).is_none_or(|item| item.is_takeable()))
                || !state.takeable_feature_items(content, room_id).is_empty()))
}

fn has_available_skill_action(
    content: &ContentPack,
    state: &WorldState,
    aggregate: &ActionDefinition,
    room_id: &str,
) -> bool {
    content.actions.iter().any(|action| {
        action.id != aggregate.id
            && action.player_enabled
            && (!action.skill_id.is_empty()
                || action.has_effect(crate::content::types::CommandEffect::CastSkill))
            && action_is_available(content, state, action, room_id)
    })
}

fn has_available_castable_skill(content: &ContentPack, state: &WorldState, room_id: &str) -> bool {
    let player_id = &content.settings.combat.player_actor_id;
    let mut has_offensive = false;
    for skill in &content.skills.skills {
        if !skill.is_castable() || !state.actor_has_skill(player_id, &skill.id) {
            continue;
        }
        if skill.cast_is_self_target() {
            return true;
        }
        has_offensive = true;
    }
    if !has_offensive {
        return false;
    }
    let health_stat = &content.settings.combat.health_stat_id;
    state.actors(content).any(|actor| {
        !content.is_player_actor(&actor.id)
            && actor.attackable
            && state.actor_is_in_room(content, &actor.id, room_id)
            && !state.actor_is_defeated(&actor.id, health_stat)
            && !state.actor_is_offstage(content, &actor.id)
            && state.stance(&actor.id) != ActorStance::Allied
            && !state.follows_player(&actor.id)
    })
}

fn has_available_room_actor_target(
    content: &ContentPack,
    state: &WorldState,
    action: &ActionDefinition,
    room_id: &str,
) -> bool {
    let is_attack = action.has_effect(CommandEffect::AttackTarget);
    state.actors(content).any(|actor| {
        if content.is_player_actor(&actor.id)
            || !state.actor_is_in_room(content, &actor.id, room_id)
            || state.actor_is_defeated(&actor.id, &content.settings.combat.health_stat_id)
            || state.actor_is_offstage(content, &actor.id)
        {
            return false;
        }
        if is_attack {
            let relationship = state.relationship(&actor.id);
            // Attack only targets attackable actors and never party members (allies or followers).
            actor.attackable
                && relationship.stance != ActorStance::Allied
                && !relationship.follows_player
        } else {
            true
        }
    })
}

fn has_available_craftable_target(
    content: &ContentPack,
    state: &WorldState,
    action: &ActionDefinition,
    room_id: &str,
) -> bool {
    action.item_creation.as_ref().is_some_and(|item_creation| {
        item_creation.craftable_items.iter().any(|item_id| {
            let unlocked = crate::engine::item_creation::craftable_unlocked(
                content,
                state,
                item_creation,
                item_id,
                room_id,
            );
            let already_traced = content.item(item_id).is_some_and(|item| item.trace_mark)
                && state.has_item_in_storage(
                    item_id,
                    crate::content::types::ItemStorageTarget::CurrentRoom,
                    room_id,
                );
            unlocked && !already_traced
        })
    })
}

fn has_available_ranged_target(content: &ContentPack, state: &WorldState, room_id: &str) -> bool {
    let current_map = content.map_for_room(room_id);
    state.actors(content).any(|actor| {
        if content.is_player_actor(&actor.id)
            || state.stance(&actor.id) != ActorStance::Hostile
            || state.actor_is_defeated(&actor.id, &content.settings.combat.health_stat_id)
            || state.actor_is_offstage(content, &actor.id)
        {
            return false;
        }
        if let Some(map) = current_map {
            let target_room_id = state.actor_room_id(&actor.id, &actor.room_id);
            if !map.rooms.iter().any(|r| r.room_id == target_room_id) {
                return false;
            }
        }
        true
    })
}
