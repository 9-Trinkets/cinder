use crate::content::types::{ActorDefinition, ContentPack};
use crate::engine::state::{WorldState, display_actor_name};

#[derive(Debug)]
pub(crate) struct ResolvedActorReferenceInput {
    pub actor_id: String,
    pub actor_name: String,
    pub player_message: Option<String>,
    pub actor_in_room: bool,
}

pub(crate) fn resolve_actor_reference_input(
    content: &ContentPack,
    state: &WorldState,
    current_room_id: &str,
    remainder: &str,
) -> Option<ResolvedActorReferenceInput> {
    match_actor_reference(
        state,
        state.onstage_actors(content).filter(|actor| {
            !content.is_player_actor(&actor.id)
                && !state.actor_is_defeated(&actor.id, &content.settings.combat.health_stat_id)
                && state.actor_is_in_room(content, &actor.id, current_room_id)
        }),
        remainder,
    )
    .map(|(actor, player_message)| ResolvedActorReferenceInput {
        actor_id: actor.id.clone(),
        actor_name: display_actor_name(state, actor),
        player_message,
        actor_in_room: true,
    })
    .or_else(|| {
        match_actor_reference(
            state,
            state.onstage_actors(content).filter(|actor| {
                !content.is_player_actor(&actor.id)
                    && !state.actor_is_defeated(&actor.id, &content.settings.combat.health_stat_id)
            }),
            remainder,
        )
        .map(|(actor, player_message)| ResolvedActorReferenceInput {
            actor_id: actor.id.clone(),
            actor_name: display_actor_name(state, actor),
            player_message,
            actor_in_room: state.actor_is_in_room(content, &actor.id, current_room_id),
        })
    })
    .or_else(|| {
        match_actor_reference(
            state,
            state.actors(content).filter(|actor| {
                !content.is_player_actor(&actor.id)
                    && !state.actor_is_defeated(&actor.id, &content.settings.combat.health_stat_id)
            }),
            remainder,
        )
        .map(|(actor, player_message)| ResolvedActorReferenceInput {
            actor_id: actor.id.clone(),
            actor_name: display_actor_name(state, actor),
            player_message,
            actor_in_room: state.actor_is_in_room(content, &actor.id, current_room_id),
        })
    })
}

pub(crate) fn unknown_target_token(remainder: &str) -> String {
    remainder
        .split_whitespace()
        .next()
        .unwrap_or(remainder)
        .trim()
        .to_string()
}

fn match_actor_reference<'a>(
    state: &WorldState,
    actors: impl IntoIterator<Item = &'a ActorDefinition>,
    remainder: &str,
) -> Option<(&'a ActorDefinition, Option<String>)> {
    let trimmed = remainder.trim();
    let lower = trimmed.to_ascii_lowercase();
    let mut best: Option<(&'a ActorDefinition, usize, Option<String>)> = None;
    for actor in actors {
        for reference in actor_references(state, actor) {
            let Some((reference_len, player_message)) =
                match_single_reference(trimmed, &lower, &reference)
            else {
                continue;
            };
            if best
                .as_ref()
                .is_none_or(|(_, best_len, _)| reference_len > *best_len)
            {
                best = Some((actor, reference_len, player_message));
            }
        }
    }
    best.map(|(actor, _, player_message)| (actor, player_message))
}

fn match_single_reference(
    trimmed: &str,
    lower: &str,
    reference: &str,
) -> Option<(usize, Option<String>)> {
    let reference_lower = reference.to_ascii_lowercase();
    if lower == reference_lower {
        return Some((reference.len(), None));
    }
    let rest = lower.strip_prefix(&reference_lower)?;
    let is_boundary = rest.starts_with(' ')
        || (!rest.is_empty()
            && reference_lower
                .chars()
                .next_back()
                .is_some_and(|c| !c.is_ascii()));
    if !is_boundary {
        return None;
    }
    let player_message = extract_trailing_speech(&trimmed[reference.len()..]);
    Some((reference.len(), player_message))
}

fn extract_trailing_speech(raw_tail: &str) -> Option<String> {
    let mut tail = raw_tail.trim();
    if let Some(after) = tail.strip_prefix(['說', '講', ':', '：', ',', '，']) {
        tail = after.trim();
    }
    (!tail.is_empty()).then(|| tail.to_string())
}

fn actor_references(state: &WorldState, actor: &ActorDefinition) -> Vec<String> {
    let mut refs = vec![
        actor.name.clone(),
        actor.id.clone(),
        display_actor_name(state, actor),
    ];
    refs.extend(actor.aliases.iter().cloned());
    refs
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn matches_wide_character_actor_reference_without_space() {
        let pack = crate::engine::test_fixtures::minimal_test_pack();
        let state = WorldState::new(&pack);
        let mom = ActorDefinition {
            id: "mom".to_string(),
            name: "媽媽".to_string(),
            aliases: vec!["媽".to_string()],
            ..Default::default()
        };
        let actors = vec![mom];

        let (matched, message) =
            match_actor_reference(&state, &actors, "媽媽我想看電影").expect("matches actor");
        assert_eq!(matched.id, "mom");
        assert_eq!(message.as_deref(), Some("我想看電影"));

        let (matched, message) = match_actor_reference(&state, &actors, "媽媽說我想看電影")
            .expect("matches actor with 說");
        assert_eq!(matched.id, "mom");
        assert_eq!(message.as_deref(), Some("我想看電影"));
    }
}
