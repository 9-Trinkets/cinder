use crate::content::types::{ActorDefinition, ContentPack};
use crate::engine::state::WorldState;

#[derive(Debug, Clone)]
pub(crate) struct SpeakCandidateContext<'a> {
    pub(crate) actor: &'a ActorDefinition,
    pub(crate) latest_message: Option<String>,
}

#[derive(Debug, Clone)]
pub(crate) struct ActorTurnInspectFeatureCandidate {
    pub(crate) feature_id: String,
    pub(crate) label: String,
}

#[derive(Debug, Clone)]
pub(crate) struct ActorTurnInspectActorCandidate {
    pub(crate) actor_id: String,
    pub(crate) actor_name: String,
}

pub(crate) fn actors_in_room_except<'a>(
    content: &'a ContentPack,
    state: &WorldState,
    room_id: &str,
    actor_id: &str,
) -> Vec<&'a ActorDefinition> {
    content
        .actors
        .iter()
        .filter(|other| other.id != actor_id && state.actor_is_in_room(content, &other.id, room_id))
        .collect()
}

pub(crate) fn reply_pending_from_candidate(
    state: &WorldState,
    actor_id: &str,
    candidate_id: &str,
) -> bool {
    state
        .pending_reply(candidate_id, actor_id)
        .is_some_and(|pending| {
            pending.speaker_id == candidate_id && pending.listener_id == actor_id
        })
}

pub(crate) fn recovery_context_label(
    content: &ContentPack,
    current_room_id: &str,
) -> Option<String> {
    let room = content.room(current_room_id)?;
    room.features
        .iter()
        .find(|feature| feature.allow_rest)
        .map(|feature| feature.label.clone())
        .or_else(|| {
            if room.allow_rest {
                Some(room.title.to_ascii_lowercase())
            } else {
                None
            }
        })
}

pub(crate) fn inspect_feature_candidates(
    content: &ContentPack,
    state: &WorldState,
    actor: &ActorDefinition,
    current_room_id: &str,
) -> Vec<ActorTurnInspectFeatureCandidate> {
    content
        .room(current_room_id)
        .map(|room| {
            room.features
                .iter()
                .filter(|feature| {
                    !state.actor_has_seen_feature(&actor.id, current_room_id, &feature.id)
                })
                .map(|feature| ActorTurnInspectFeatureCandidate {
                    feature_id: feature.id.clone(),
                    label: feature.label.clone(),
                })
                .collect()
        })
        .unwrap_or_default()
}

pub(crate) fn inspect_actor_candidates(
    state: &WorldState,
    actor: &ActorDefinition,
    speak_candidates: &[SpeakCandidateContext<'_>],
) -> Vec<ActorTurnInspectActorCandidate> {
    speak_candidates
        .iter()
        .filter(|candidate| !state.actor_has_studied_actor(&actor.id, &candidate.actor.id))
        .map(|candidate| ActorTurnInspectActorCandidate {
            actor_id: candidate.actor.id.clone(),
            actor_name: candidate.actor.name.clone(),
        })
        .collect()
}
