use crate::content::types::{
    ActionDefinition, ActionNpc, ActorDefinition, CommandTargetMode, ContentPack,
};
use crate::engine::dialogue::{
    ActorTurnAffordanceTarget, ActorTurnConsumeCandidate, ActorTurnSpeakCandidate,
    build_actor_turn_affordance_option,
};

use super::affordances::ActorAffordanceCandidate;
use super::context::ActorTurnInspectFeatureCandidate;

pub(crate) fn extend_with_scripted_npc_actions(
    content: &ContentPack,
    actor: &ActorDefinition,
    current_room_id: &str,
    speak_candidates: &[ActorTurnSpeakCandidate],
    consume_candidates: &[ActorTurnConsumeCandidate],
    inspect_feature_cands: &[ActorTurnInspectFeatureCandidate],
    affordance_candidates: &mut Vec<ActorAffordanceCandidate>,
) {
    if content.actions.is_empty() {
        return;
    }

    let ordered_actions = content
        .actions
        .iter()
        .filter(|a| a.command == "FOLLOW")
        .chain(content.actions.iter().filter(|a| a.command != "FOLLOW"));

    for action in ordered_actions {
        let Some(npc) = &action.npc else {
            continue;
        };
        if !is_scripted_action_eligible(action, npc, actor, current_room_id, affordance_candidates)
        {
            continue;
        }
        append_scripted_action_candidates(
            content,
            action,
            npc,
            speak_candidates,
            consume_candidates,
            inspect_feature_cands,
            affordance_candidates,
        );
    }
}

fn is_scripted_action_eligible(
    action: &ActionDefinition,
    npc: &ActionNpc,
    actor: &ActorDefinition,
    current_room_id: &str,
    existing: &[ActorAffordanceCandidate],
) -> bool {
    if let Some(scope) = &npc.actor_scope
        && !scope.iter().any(|id| id == &actor.id)
    {
        return false;
    }
    if !action.available.allowed_rooms.is_empty()
        && !action
            .available
            .allowed_rooms
            .iter()
            .any(|room| room == current_room_id)
    {
        return false;
    }
    !existing
        .iter()
        .any(|candidate| candidate.option.affordance_id == action.id)
}

fn append_scripted_action_candidates(
    content: &ContentPack,
    action: &ActionDefinition,
    npc: &ActionNpc,
    speak_candidates: &[ActorTurnSpeakCandidate],
    consume_candidates: &[ActorTurnConsumeCandidate],
    inspect_feature_cands: &[ActorTurnInspectFeatureCandidate],
    out: &mut Vec<ActorAffordanceCandidate>,
) {
    if action.command == "FOLLOW"
        && !matches!(
            action.target_mode,
            CommandTargetMode::Actor | CommandTargetMode::ActorOptional
        )
    {
        return;
    }

    match action.target_mode {
        CommandTargetMode::None => {
            out.push(build_candidate(
                content,
                action,
                npc,
                None,
                ActorTurnAffordanceTarget::Act,
            ));
        }
        CommandTargetMode::Actor | CommandTargetMode::ActorOptional => {
            let reply_verb =
                (!npc.prompt_reply_verb.is_empty()).then_some(npc.prompt_reply_verb.as_str());
            out.extend(speak_candidates.iter().map(|candidate| {
                build_candidate(
                    content,
                    action,
                    npc,
                    reply_verb,
                    ActorTurnAffordanceTarget::Hug {
                        actor_id: &candidate.actor_id,
                        actor_name: &candidate.actor_name,
                    },
                )
            }));
        }
        CommandTargetMode::Consumable => {
            out.extend(consume_candidates.iter().filter_map(|candidate| {
                if action
                    .consumable_kind
                    .is_some_and(|kind| kind != candidate.kind)
                {
                    return None;
                }
                Some(build_candidate(
                    content,
                    action,
                    npc,
                    None,
                    ActorTurnAffordanceTarget::Consume {
                        item_id: &candidate.item_id,
                        item_label: &candidate.item_label,
                        feature_label: &candidate.feature_label,
                        kind: candidate.kind,
                    },
                ))
            }));
        }
        CommandTargetMode::Feature => {
            out.extend(inspect_feature_cands.iter().map(|candidate| {
                build_candidate(
                    content,
                    action,
                    npc,
                    None,
                    ActorTurnAffordanceTarget::InspectFeature {
                        feature_id: &candidate.feature_id,
                        feature_label: &candidate.label,
                    },
                )
            }));
        }
        CommandTargetMode::Room | CommandTargetMode::ContextLabel => {}
    }
}

fn build_candidate(
    content: &ContentPack,
    action: &ActionDefinition,
    npc: &ActionNpc,
    reply_verb: Option<&str>,
    target: ActorTurnAffordanceTarget<'_>,
) -> ActorAffordanceCandidate {
    ActorAffordanceCandidate {
        order: action.ui.sort_order,
        visible_by_default: npc.visible_by_default,
        option: build_actor_turn_affordance_option(
            &content.system_text,
            &action.id,
            &action.group,
            &npc.prompt_verb,
            reply_verb,
            action,
            target,
        ),
    }
}
