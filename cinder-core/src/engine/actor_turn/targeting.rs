use super::builder::ActorTurnRealizationContext;
use crate::content::types::{ActionDefinition, CommandTargetMode};
use std::error::Error;

pub(crate) fn resolve_target_actor_name(
    realization_context: &ActorTurnRealizationContext,
    target_actor_id: Option<&str>,
) -> Result<Option<String>, Box<dyn Error>> {
    let Some(target_actor_id) = target_actor_id else {
        return Ok(None);
    };
    realization_context
        .talk_targets
        .iter()
        .chain(realization_context.inspect_actor_targets.iter())
        .find(|candidate| candidate.actor_id == target_actor_id)
        .map(|candidate| Some(candidate.actor_name.clone()))
        .ok_or_else(|| {
            Box::new(std::io::Error::other(format!(
                "missing command target '{target_actor_id}'"
            ))) as Box<dyn Error>
        })
}

pub(crate) fn validate_command_target_contract(
    action: &ActionDefinition,
    target_room_id: Option<&str>,
    target_actor_id: Option<&str>,
    context_label: Option<&str>,
    feature_id: Option<&str>,
) -> Result<(), Box<dyn Error>> {
    match action.target_mode {
        CommandTargetMode::None => {
            let has_target = [target_room_id, target_actor_id, feature_id]
                .iter()
                .any(Option::is_some);
            if has_target {
                return Err(Box::new(std::io::Error::other(format!(
                    "command '{}' does not accept runtime targets",
                    action.id
                ))));
            }
            Ok(())
        }
        CommandTargetMode::Room => require_target(target_room_id.is_some(), &action.id, "room"),
        CommandTargetMode::Actor => require_target(target_actor_id.is_some(), &action.id, "actor"),
        CommandTargetMode::ActorOptional => Ok(()),
        CommandTargetMode::Feature => require_target(feature_id.is_some(), &action.id, "feature"),
        CommandTargetMode::ContextLabel => require_target(
            context_label.is_some_and(|label| !label.trim().is_empty()),
            &action.id,
            "context label",
        ),
    }
}

fn require_target(present: bool, action_id: &str, kind: &str) -> Result<(), Box<dyn Error>> {
    if present {
        Ok(())
    } else {
        Err(Box::new(std::io::Error::other(format!(
            "command '{action_id}' missing {kind} target"
        ))))
    }
}

pub(crate) fn resolve_inspect_actor_name(
    realization_context: &ActorTurnRealizationContext,
    target_actor_id: Option<&str>,
) -> Result<Option<String>, Box<dyn Error>> {
    let Some(target_actor_id) = target_actor_id else {
        return Ok(None);
    };
    realization_context
        .inspect_actor_targets
        .iter()
        .find(|candidate| candidate.actor_id == target_actor_id)
        .map(|candidate| Some(candidate.actor_name.clone()))
        .ok_or_else(|| {
            Box::new(std::io::Error::other(format!(
                "missing inspect candidate '{target_actor_id}'"
            ))) as Box<dyn Error>
        })
}

pub(crate) fn validate_observe_feature_command(
    realization_context: &ActorTurnRealizationContext,
    feature_id: Option<&str>,
) -> Result<(), Box<dyn Error>> {
    if realization_context.hide_inspect_feature {
        return Err(Box::new(std::io::Error::other(
            "actor turn decider chose INSPECT FEATURE while hidden exploration actions are unavailable",
        )));
    }
    let Some(feature_id) = feature_id else {
        return Err(Box::new(std::io::Error::other(
            "inspect-feature command missing feature target",
        )));
    };
    if realization_context
        .inspect_feature_ids
        .iter()
        .any(|candidate| candidate == feature_id)
    {
        return Ok(());
    }

    Err(Box::new(std::io::Error::other(format!(
        "missing feature '{feature_id}' in room '{}'",
        realization_context.current_room_id
    ))))
}
