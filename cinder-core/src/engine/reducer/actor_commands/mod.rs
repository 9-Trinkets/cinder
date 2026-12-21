mod creation;

use crate::content::types::{
    ActionDefinition, CommandEffect, CommandInputMode, CommandTargetMode, ContentPack,
};
use crate::engine::events::WorldEvent;
use crate::engine::hooks::apply_world_hook_effects;
use crate::engine::item_creation::{
    ItemCreationRejection, plan_item_creation, render_item_creation_rejection,
};
use crate::engine::narrative::NarrativeLines;
use crate::engine::state::{ConversationMemoryKind, ConversationMemoryLine, WorldState};
use crate::engine::turn_policies::apply_command_objective_progress_effects;
use serde_json::json;

use self::creation::{finalize_created_item, resolved_created_item_id};
use super::actor_command_realization::apply_actor_command_realization_effects;
use super::beat_advance::advance_objective_for_signal;
use super::command_effects::apply_new_command_effects;
use super::movement::{ActorMoveTransitionContext, apply_actor_move_transition};
use super::tick::record_room_action_memory;

pub(in crate::engine::reducer) struct ActorCommandContext<'a> {
    pub(in crate::engine::reducer) actor_id: &'a str,
    pub(in crate::engine::reducer) actor_name: &'a str,
    pub(in crate::engine::reducer) room_id: &'a str,
    pub(in crate::engine::reducer) target_room_id: Option<&'a str>,
    pub(in crate::engine::reducer) target_actor_id: Option<&'a str>,
    pub(in crate::engine::reducer) target_actor_name: Option<&'a str>,
    pub(in crate::engine::reducer) context_label: Option<&'a str>,
    pub(in crate::engine::reducer) feature_id: Option<&'a str>,
    pub(in crate::engine::reducer) consumable_id: Option<&'a str>,
    pub(in crate::engine::reducer) freeform_text: Option<&'a str>,
}

pub(in crate::engine::reducer) fn handle_actor_command_used(
    state: &mut WorldState,
    content: &ContentPack,
    command_id: &str,
    command_context: &ActorCommandContext<'_>,
    outbox: &mut Vec<WorldEvent>,
) -> Option<NarrativeLines> {
    let mut lines = NarrativeLines::default();
    let previous_current_room_id = state.current_room_id.clone();
    let command = content.command(command_id)?;
    let plan = plan_item_creation(
        content,
        state,
        command,
        resolved_created_item_id(state, content, command, command_context),
        command_context.room_id,
        command_context.actor_id,
    );
    match &plan.rejection {
        None => {}
        Some(
            ItemCreationRejection::NoCraftableAvailable
            | ItemCreationRejection::TraceMarkExists { .. },
        ) => return None,
        Some(rejection) => {
            lines.narration(render_item_creation_rejection(
                content,
                rejection,
                command_context.actor_name,
            ));
            return Some(lines);
        }
    }
    let created_item_id = plan.resolved_id;
    let (item_label, feature_label) = resolve_actor_command_labels(content, command_context)?;
    if !apply_actor_command_realization_effects(state, content, command, command_context) {
        return None;
    }
    let command_text = render_actor_command_text(
        content,
        command,
        command_context,
        &item_label,
        &feature_label,
    )?;
    record_actor_command_memory(state, content, command, command_context, &command_text);
    apply_actor_command_effects(state, content, command, command_context);
    if !command.has_effect(CommandEffect::MoveActor)
        && state.current_room_id == command_context.room_id
    {
        lines.narration(command_text.clone());
    }
    apply_new_command_effects(state, content, command, command_context, &mut lines, outbox);
    apply_command_objective_progress_effects(state, command);
    apply_command_cooldown(state, content, command, command_context.room_id);
    if let Some(item_id) = created_item_id {
        finalize_created_item(
            state,
            content,
            command,
            &item_id,
            command_context,
            &mut lines,
        );
    }
    if command.has_effect(CommandEffect::MoveActor) {
        apply_move_actor_command(
            state,
            content,
            command,
            command_context,
            &previous_current_room_id,
            command_text,
            &mut lines,
        );
    }
    emit_actor_command_signals(state, content, command_id, command_context, &mut lines);
    Some(lines)
}

fn apply_command_cooldown(
    state: &mut WorldState,
    content: &ContentPack,
    command: &ActionDefinition,
    room_id: &str,
) {
    if command.available.cooldown_turns == 0 {
        return;
    }
    let mut cooldown = command.available.cooldown_turns;
    if !command.available.cooldown_reduction_when.is_empty() {
        let ctx = crate::engine::conditions::ConditionContext::new(content, state, room_id);
        if crate::engine::conditions::all_hold(&command.available.cooldown_reduction_when, &ctx) {
            let reduction = command.available.cooldown_reduction_turns.max(1);
            cooldown = cooldown.saturating_sub(reduction).max(1);
        }
    }
    state.set_action_cooldown(&command.id, cooldown);
}

fn apply_move_actor_command(
    state: &mut WorldState,
    content: &ContentPack,
    command: &ActionDefinition,
    command_context: &ActorCommandContext<'_>,
    previous_current_room_id: &str,
    command_text: String,
    lines: &mut NarrativeLines,
) {
    let fixed_destination =
        (!command.destination_room_id.is_empty()).then(|| command.destination_room_id.clone());
    if let Some(to_room_id) =
        fixed_destination.or_else(|| command_context.target_room_id.map(str::to_string))
    {
        apply_actor_move_transition(
            state,
            content,
            ActorMoveTransitionContext {
                actor_id: command_context.actor_id,
                actor_name: Some(command_context.actor_name),
                from_room_id: command_context.room_id,
                to_room_id: &to_room_id,
                command_text: Some(&command_text),
            },
            lines,
        );
    } else if previous_current_room_id == command_context.room_id
        || state.relations.followed_actor_id.as_deref() == Some(command_context.actor_id)
    {
        lines.narration(command_text);
    }
}

fn emit_actor_command_signals(
    state: &mut WorldState,
    content: &ContentPack,
    command_id: &str,
    command_context: &ActorCommandContext<'_>,
    lines: &mut NarrativeLines,
) {
    if let Some(feature_id) = command_context.feature_id {
        lines.extend_lines(advance_objective_for_signal(
            state,
            content,
            &format!(
                "feature_observed:{}:{}",
                command_context.room_id, feature_id
            ),
        ));
        lines.extend_lines(advance_objective_for_signal(
            state,
            content,
            &format!("feature_observed:{feature_id}"),
        ));
    }
    lines.extend_lines(advance_objective_for_signal(
        state,
        content,
        &format!("actor_command:{}:{}", command_context.actor_id, command_id),
    ));
    lines.extend_lines(advance_objective_for_signal(
        state,
        content,
        &format!("actor_command:{command_id}"),
    ));
    lines.extend_lines(advance_objective_for_signal(state, content, "command_used"));
}

pub(in crate::engine::reducer) fn apply_actor_command_effects(
    state: &mut WorldState,
    content: &ContentPack,
    command: &ActionDefinition,
    context: &ActorCommandContext<'_>,
) {
    if command.hook_id.is_empty() {
        return;
    }
    let mut input = json!({ "actor_id": context.actor_id, "room_id": context.room_id });
    for (key, value) in [
        ("target_actor_id", context.target_actor_id),
        ("context_label", context.context_label),
        ("feature_id", context.feature_id),
        ("consumable_id", context.consumable_id),
    ] {
        if let Some(value) = value {
            input[key] = json!(value);
        }
    }
    if command.target_mode == CommandTargetMode::Consumable
        && let (Some(feature_id), Some(consumable_id)) = (context.feature_id, context.consumable_id)
        && let Some(consumable) =
            content.room_consumable(context.room_id, feature_id, consumable_id)
    {
        input["hunger_recovery"] = json!(consumable.consumable.hunger_recovery);
        input["stamina_recovery"] = json!(consumable.consumable.stamina_recovery);
    }
    apply_world_hook_effects(state, content, &command.hook_id, input)
        .unwrap_or_else(|error| eprintln!("[cinder] hook warning (command): {error}"));
}

pub(in crate::engine::reducer) fn record_actor_command_memory(
    state: &mut WorldState,
    content: &ContentPack,
    command: &ActionDefinition,
    context: &ActorCommandContext<'_>,
    text: &str,
) {
    if command.has_effect(CommandEffect::RememberWithTargetActor) {
        let Some(target_actor_id) = context.target_actor_id else {
            return;
        };
        state.push_conversation_line(
            context.actor_id,
            target_actor_id,
            ConversationMemoryLine {
                turn_number: state.clock.turn_number,
                event_sequence: 0,
                speaker_id: context.actor_id.to_string(),
                speaker_name: context.actor_name.to_string(),
                kind: ConversationMemoryKind::Action,
                target_label: context.target_actor_name.map(str::to_string),
                text: text.to_string(),
            },
        );
        if state
            .pending_reply(context.actor_id, target_actor_id)
            .is_some_and(|pending| {
                pending.speaker_id == target_actor_id && pending.listener_id == context.actor_id
            })
        {
            state.clear_pending_reply(context.actor_id, target_actor_id);
        }
    }
    if command.has_effect(CommandEffect::RememberInRoom) {
        record_room_action_memory(
            state,
            content,
            context.actor_id,
            context.actor_name,
            context.room_id,
            text,
        );
    }
}

pub(in crate::engine::reducer) fn resolve_actor_command_labels(
    content: &ContentPack,
    context: &ActorCommandContext<'_>,
) -> Option<(String, String)> {
    if let (Some(feature_id), Some(consumable_id)) = (context.feature_id, context.consumable_id)
        && let Some(consumable) =
            content.room_consumable(context.room_id, feature_id, consumable_id)
    {
        return Some((
            consumable.consumable.label.to_string(),
            consumable.feature.label.clone(),
        ));
    }
    Some((
        String::new(),
        context
            .feature_id
            .and_then(|feature_id| content.feature(context.room_id, feature_id))
            .map(|feature| feature.label.clone())
            .unwrap_or_default(),
    ))
}

pub(in crate::engine::reducer) fn render_actor_command_text(
    content: &ContentPack,
    command: &ActionDefinition,
    context: &ActorCommandContext<'_>,
    item_label: &str,
    feature_label: &str,
) -> Option<String> {
    match command.input_mode {
        CommandInputMode::FreeformText => context.freeform_text.and_then(|text| {
            crate::engine::events::render_actor_action_text(context.actor_name, text).ok()
        }),
        _ if command.event_text.is_empty()
            && command.player_event_text.is_empty()
            && command.target_player_event_text.is_empty() =>
        {
            None
        }
        _ => {
            let template = if content.is_player_actor(context.actor_id)
                && !command.player_event_text.is_empty()
            {
                &command.player_event_text
            } else if context
                .target_actor_id
                .is_some_and(|id| content.is_player_actor(id))
                && !command.target_player_event_text.is_empty()
            {
                &command.target_player_event_text
            } else {
                &command.event_text
            };
            if template.is_empty() {
                return None;
            }
            Some(
                content.render_template(
                    template,
                    &[
                        ("actor_name", context.actor_name),
                        ("target_actor_name", context.target_actor_name.unwrap_or("")),
                        ("context_label", context.context_label.unwrap_or("")),
                        ("feature_label", feature_label),
                        ("item_label", item_label),
                        (
                            "target_room_title",
                            context
                                .target_room_id
                                .and_then(|room_id| content.room(room_id))
                                .map(|room| room.title.as_str())
                                .unwrap_or(""),
                        ),
                    ],
                ),
            )
        }
    }
}
