use crate::content::types::{
    ActionDefinition, ActorDefinition, CommandEffect, CommandInputMode, CommandOutcomeMode,
    CommandTargetMode, ContentPack,
};
use crate::engine::dialogue::{ActorTurnActionDecision, DialogueGenerator};
use crate::engine::events::{WorldEvent, render_actor_action_text};
use crate::engine::state::WorldState;
use crate::engine::turn_policies::{
    command_availability_issue_for_actor_in_room, command_unavailable_message,
};

use super::builder::ActorTurnRealizationContext;
use super::dialogue::{actor_action_dialogue, actor_room_speak_dialogue, actor_to_actor_dialogue};
use super::movement::planned_move_target_room_id;
use super::targeting::{
    resolve_command_consumable_fields, resolve_inspect_actor_name, resolve_target_actor_name,
    validate_command_target_contract, validate_observe_feature_command,
};
use std::error::Error;

pub fn realize_actor_turn_action(
    content: &ContentPack,
    dialogue: &dyn DialogueGenerator,
    state: &WorldState,
    actor: &ActorDefinition,
    action: &ActorTurnActionDecision,
    realization_context: &ActorTurnRealizationContext,
    emit_trace: &mut dyn FnMut(&str, &str, serde_json::Value) -> Result<(), String>,
) -> Result<Vec<WorldEvent>, Box<dyn Error>> {
    match action.clone() {
        ActorTurnActionDecision::Move => {
            realize_planned_move_action(actor, realization_context, "move".to_string(), None)
        }
        ActorTurnActionDecision::MoveTo { room_id } => realize_planned_move_action(
            actor,
            realization_context,
            "move".to_string(),
            Some(room_id),
        ),
        ActorTurnActionDecision::Command {
            command_id,
            target_room_id,
            target_actor_id,
            feature_id,
            consumable_id,
            context_label,
            freeform_text,
        } => realize_command_action(
            content,
            dialogue,
            state,
            actor,
            CommandDecisionFields {
                command_id,
                target_room_id,
                target_actor_id,
                feature_id,
                consumable_id,
                context_label,
                freeform_text,
            },
            realization_context,
            emit_trace,
        ),
        ActorTurnActionDecision::Look
        | ActorTurnActionDecision::Help
        | ActorTurnActionDecision::Quit => Err(Box::new(std::io::Error::other(
            "actor turn decider returned a player-only action",
        ))),
    }
}

struct CommandDecisionFields {
    command_id: String,
    target_room_id: Option<String>,
    target_actor_id: Option<String>,
    feature_id: Option<String>,
    consumable_id: Option<String>,
    context_label: Option<String>,
    freeform_text: Option<String>,
}

fn realize_planned_move_action(
    actor: &ActorDefinition,
    realization_context: &ActorTurnRealizationContext,
    command_id: String,
    explicit_room_id: Option<String>,
) -> Result<Vec<WorldEvent>, Box<dyn Error>> {
    if realization_context.hide_move {
        return Err(Box::new(std::io::Error::other(
            "actor turn decider chose MOVE while hidden exploration actions are unavailable",
        )));
    }
    let target_room_id = match explicit_room_id {
        Some(room_id) => {
            let matches_move = realization_context.move_events.iter().any(|event| {
                matches!(
                    event,
                    WorldEvent::ActorMoved { to_room_id, .. } if to_room_id == &room_id
                )
            });
            if !matches_move {
                return Err(Box::new(std::io::Error::other(format!(
                    "actor turn decider chose move target '{room_id}' but movement planner returned a different destination"
                ))));
            }
            room_id
        }
        None => planned_move_target_room_id(&realization_context.move_events)
            .map(str::to_string)
            .ok_or_else(|| {
                Box::new(std::io::Error::other(
                    "actor turn decider chose MOVE but movement planner returned no destination",
                )) as Box<dyn Error>
            })?,
    };
    Ok(vec![WorldEvent::ActorCommandUsed {
        actor_id: actor.id.clone(),
        actor_name: actor.name.clone(),
        room_id: realization_context.current_room_id.to_string(),
        command_id,
        target_room_id: Some(target_room_id),
        target_actor_id: None,
        target_actor_name: None,
        context_label: None,
        feature_id: None,
        consumable_id: None,
        freeform_text: None,
    }])
}

fn realize_command_action(
    content: &ContentPack,
    dialogue: &dyn DialogueGenerator,
    state: &WorldState,
    actor: &ActorDefinition,
    fields: CommandDecisionFields,
    realization_context: &ActorTurnRealizationContext,
    emit_trace: &mut dyn FnMut(&str, &str, serde_json::Value) -> Result<(), String>,
) -> Result<Vec<WorldEvent>, Box<dyn Error>> {
    let command = content.command(&fields.command_id).ok_or_else(|| {
        Box::new(std::io::Error::other(format!(
            "missing command '{}'",
            fields.command_id
        ))) as Box<dyn Error>
    })?;
    if let Some(issue) = command_availability_issue_for_actor_in_room(
        content,
        state,
        command,
        &actor.id,
        &realization_context.current_room_id,
    ) {
        return Err(Box::new(std::io::Error::other(
            command_unavailable_message(content, command, &issue),
        )));
    }
    if command.outcome_mode == CommandOutcomeMode::Dialogue {
        return realize_dialogue_command(
            content,
            dialogue,
            state,
            actor,
            fields.target_actor_id.as_deref(),
            realization_context,
            emit_trace,
        );
    }
    let freeform_text = resolve_freeform_text(
        content,
        dialogue,
        state,
        actor,
        command,
        fields.freeform_text,
        realization_context,
        emit_trace,
    )?;
    validate_command_target_contract(
        command,
        fields.target_room_id.as_deref(),
        fields.target_actor_id.as_deref(),
        fields.context_label.as_deref(),
        fields.feature_id.as_deref(),
        fields.consumable_id.as_deref(),
    )?;
    if command.has_effect(CommandEffect::MoveActor) {
        let Some(target_room_id) = fields.target_room_id else {
            return Err(Box::new(std::io::Error::other(
                "move command missing target room",
            )));
        };
        return realize_planned_move_action(
            actor,
            realization_context,
            fields.command_id,
            Some(target_room_id),
        );
    }
    let target_actor_name = resolve_command_target_actor_name(
        command,
        realization_context,
        fields.target_actor_id.as_deref(),
    )?;
    if command.target_mode == CommandTargetMode::Feature {
        validate_observe_feature_command(realization_context, fields.feature_id.as_deref())?;
    }
    let (feature_id, consumable_id) = if command.target_mode == CommandTargetMode::Consumable {
        resolve_command_consumable_fields(
            content,
            &realization_context.current_room_id,
            fields.feature_id,
            fields.consumable_id,
        )?
    } else {
        (fields.feature_id, fields.consumable_id)
    };
    Ok(vec![WorldEvent::ActorCommandUsed {
        actor_id: actor.id.clone(),
        actor_name: actor.name.clone(),
        room_id: realization_context.current_room_id.to_string(),
        command_id: fields.command_id,
        target_room_id: fields.target_room_id,
        target_actor_id: fields.target_actor_id,
        target_actor_name,
        context_label: fields.context_label,
        feature_id,
        consumable_id,
        freeform_text,
    }])
}

fn realize_dialogue_command(
    content: &ContentPack,
    dialogue: &dyn DialogueGenerator,
    state: &WorldState,
    actor: &ActorDefinition,
    target_actor_id: Option<&str>,
    realization_context: &ActorTurnRealizationContext,
    emit_trace: &mut dyn FnMut(&str, &str, serde_json::Value) -> Result<(), String>,
) -> Result<Vec<WorldEvent>, Box<dyn Error>> {
    match target_actor_id {
        Some(target_actor_id) => actor_to_actor_dialogue(
            content,
            dialogue,
            state,
            actor,
            &realization_context.current_room_id,
            emit_trace,
            realization_context
                .talk_targets
                .iter()
                .find(|candidate| candidate.actor_id == target_actor_id)
                .ok_or_else(|| format!("missing talk candidate '{target_actor_id}'"))?,
        ),
        None => actor_room_speak_dialogue(
            content,
            dialogue,
            state,
            actor,
            &realization_context.current_room_id,
            emit_trace,
        ),
    }
}

#[allow(clippy::too_many_arguments)]
fn resolve_freeform_text(
    content: &ContentPack,
    dialogue: &dyn DialogueGenerator,
    state: &WorldState,
    actor: &ActorDefinition,
    command: &ActionDefinition,
    freeform_text: Option<String>,
    realization_context: &ActorTurnRealizationContext,
    emit_trace: &mut dyn FnMut(&str, &str, serde_json::Value) -> Result<(), String>,
) -> Result<Option<String>, Box<dyn Error>> {
    let Some(text) = freeform_text else {
        return Ok(None);
    };
    if command.input_mode != CommandInputMode::FreeformText {
        return Err(Box::new(std::io::Error::other(format!(
            "actor turn decider returned freeform text for non-freeform command '{}'",
            command.id
        ))));
    }
    let generated_text = if text.trim().is_empty() {
        actor_action_dialogue(
            content,
            dialogue,
            state,
            actor,
            &realization_context.current_room_id,
            emit_trace,
        )
        .unwrap_or(text)
    } else {
        text
    };
    let _ = render_actor_action_text(&actor.name, &generated_text)
        .map_err(|error| -> Box<dyn Error> { Box::new(std::io::Error::other(error)) })?;
    Ok(Some(generated_text))
}

fn resolve_command_target_actor_name(
    command: &ActionDefinition,
    realization_context: &ActorTurnRealizationContext,
    target_actor_id: Option<&str>,
) -> Result<Option<String>, Box<dyn Error>> {
    match command.target_mode {
        CommandTargetMode::Actor if command.has_effect(CommandEffect::ObserveActor) => {
            if realization_context.hide_inspect_actor {
                return Err(Box::new(std::io::Error::other(
                    "actor turn decider chose INSPECT ACTOR while hidden exploration actions are unavailable",
                )));
            }
            resolve_inspect_actor_name(realization_context, target_actor_id)
        }
        CommandTargetMode::Actor | CommandTargetMode::ActorOptional => {
            resolve_target_actor_name(realization_context, target_actor_id)
        }
        _ => Ok(None),
    }
}
