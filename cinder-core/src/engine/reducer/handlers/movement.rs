use crate::content::types::ContentPack;
use crate::engine::hook_ids;
use crate::engine::hooks::apply_narrating_world_hook_effects;
use crate::engine::narrative::NarrativeLines;
use crate::engine::reducer::beat_advance::advance_objective_for_signal;
use crate::engine::reducer::command_effects::{
    ActorMoveTransitionContext, apply_actor_move_transition,
};
use crate::engine::reducer::summaries::summarize_actor_names;
use crate::engine::reducer::tick::advance_house_progress_objectives;
use crate::engine::state::WorldState;
use serde_json::json;

use super::super::context::ReduceCtx;
use super::feedback::push_message;

pub(crate) fn handle_actor_relocated(ctx: &mut ReduceCtx<'_>, actor_id: &str, to_room_id: &str) {
    let state = &mut *ctx.state;
    let content = ctx.content;
    let lines = &mut *ctx.lines;
    state.mark_actor_room_visited(actor_id, to_room_id);
    state
        .actors
        .actor_room_overrides
        .insert(actor_id.to_string(), to_room_id.to_string());
    lines.extend_lines(advance_house_progress_objectives(state, content));
}

pub(crate) fn handle_actor_moved(
    ctx: &mut ReduceCtx<'_>,
    actor_id: &str,
    from_room_id: &str,
    to_room_id: &str,
) {
    let state = &mut *ctx.state;
    let content = ctx.content;
    let lines = &mut *ctx.lines;
    apply_actor_move_transition(
        state,
        content,
        ActorMoveTransitionContext {
            actor_id,
            actor_name: None,
            from_room_id,
            to_room_id,
            command_text: None,
        },
        lines,
    );
}

pub(crate) fn handle_player_moved(
    state: &mut WorldState,
    content: &ContentPack,
    to_room_id: &str,
    lines: &mut NarrativeLines,
) -> usize {
    let from_room_id = state.current_room_id.clone();
    lines.extend_lines(advance_objective_for_signal(
        state,
        content,
        &format!("room_left:{from_room_id}"),
    ));
    let room_entry_line_start = lines.0.len();
    let first_visit =
        !state.actor_has_visited_room(&content.settings.combat.player_actor_id, to_room_id);
    state.current_room_id = to_room_id.to_string();
    state.mark_actor_room_visited(&content.settings.combat.player_actor_id, to_room_id);
    lines.extend_lines(advance_objective_for_signal(
        state,
        content,
        &format!("room_entered:{to_room_id}"),
    ));
    sync_followers_to_room(state, content, &from_room_id, to_room_id, lines);
    apply_narrating_world_hook_effects(
        state,
        content,
        hook_ids::PLAYER_MOVED,
        json!({
            "from_room_id": from_room_id,
            "to_room_id": to_room_id,
            "first_visit": first_visit,
            "story_vars": state.story_vars.to_map(),
        }),
        lines,
    )
    .unwrap_or_else(|error| eprintln!("[cinder] hook warning (player.moved): {error}"));

    let from_board_id = content.board_id_for_room(&from_room_id);
    let to_board_id = content.board_id_for_room(to_room_id);
    if !to_board_id.is_empty() && from_board_id != to_board_id {
        apply_narrating_world_hook_effects(
            state,
            content,
            hook_ids::BOARD_ENTERED,
            json!({
                "from_room_id": from_room_id,
                "to_room_id": to_room_id,
                "from_board_id": from_board_id,
                "to_board_id": to_board_id,
                "first_visit": first_visit,
                "story_vars": state.story_vars.to_map(),
            }),
            lines,
        )
        .unwrap_or_else(|error| eprintln!("[cinder] hook warning (board.entered): {error}"));
    }
    room_entry_line_start
}

/// Moves every living follower into the player's room (used when the player
/// moves or descends, so the party stays together).
pub(crate) fn sync_followers_to_room(
    state: &mut WorldState,
    content: &ContentPack,
    from_room_id: &str,
    to_room_id: &str,
    lines: &mut NarrativeLines,
) {
    let follower_actor_ids: Vec<String> = state
        .relations
        .relationships
        .iter()
        .filter(|(_, relationship)| relationship.follows_player)
        .map(|(actor_id, _)| actor_id.clone())
        .collect();
    let mut moved_actor_names = Vec::new();
    for follower_id in follower_actor_ids {
        if follower_id == content.settings.combat.player_actor_id {
            continue;
        }
        // Offstage followers (e.g. a remote handler) are not physically drawn
        // into the player's room by party membership.
        if state.actor_is_offstage(content, &follower_id) {
            continue;
        }

        if state.actor_is_defeated(&follower_id, &content.settings.combat.health_stat_id) {
            continue;
        }
        if state.actor_is_imprisoned(content, &follower_id) {
            continue;
        }
        let follower_room = state.actor_current_room_id(content, &follower_id);
        let already_here = follower_room == to_room_id;
        if already_here {
            continue;
        }

        // Followers only accompany the player if they are physically present
        // in the departure room with the player. Disconnected followers left
        // behind on other rooms or other floors never magically follow.
        if follower_room != from_room_id {
            continue;
        }

        // For non-adjacent movement (teleportation, rather than physical room exits),
        // party members only travel with the player if departing from a permanent
        // teleportation platform (e.g. Floor 4 teleport platform or Floor 5 courtyard).
        // Single-use tokens and non-platform chalk teleports do not bring the party.
        let is_physical_exit = content
            .room(from_room_id)
            .map(|r| r.exits.iter().any(|e| e.room_id == to_room_id))
            .unwrap_or(false);

        if !is_physical_exit && !content.is_permanent_teleport_room(from_room_id) {
            continue;
        }

        state
            .actors
            .actor_room_overrides
            .insert(follower_id.clone(), to_room_id.to_string());
        moved_actor_names.push(
            state
                .actor_display_name(content, &follower_id)
                .unwrap_or(&follower_id)
                .to_string(),
        );
    }
    let count = moved_actor_names.len();
    let group_key = follower_group_message_key(content, count);
    if let Some(key) = group_key
        && let Some(actors) = summarize_actor_names(content, &moved_actor_names)
    {
        let count = count.to_string();
        push_message(
            lines,
            content,
            key,
            &[("actors", actors.as_str()), ("count", count.as_str())],
        );
        return;
    }
    for actor in moved_actor_names {
        push_message(
            lines,
            content,
            "follow.actor_follows",
            &[("actor", actor.as_str())],
        );
    }
}

fn follower_group_message_key(content: &ContentPack, count: usize) -> Option<&'static str> {
    if count >= 4 && content.messages.contains_key("follow.large_party_follows") {
        Some("follow.large_party_follows")
    } else if count > 1 && content.messages.contains_key("follow.party_follows") {
        Some("follow.party_follows")
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::content::types::{PackMessage, PackMessageVoice};
    use crate::engine::narrative::NarrativeLineKind;
    use crate::engine::test_fixtures::{minimal_test_pack, rebuild_test_pack_indexes};

    #[test]
    fn player_movement_records_room_visits() {
        let mut content = minimal_test_pack();
        content.settings.combat.player_actor_id = "player".to_string();
        let mut state = WorldState::new(&content);
        let mut lines = NarrativeLines::default();

        assert!(state.actor_has_visited_room("player", "lounge"));

        handle_player_moved(&mut state, &content, "kitchen", &mut lines);

        assert!(state.actor_has_visited_room("player", "kitchen"));
    }

    #[test]
    fn offstage_follower_is_not_dragged_into_the_player_room() {
        let mut content = minimal_test_pack();
        content.settings.combat.player_actor_id = "player".to_string();
        let blair = content
            .actors
            .iter_mut()
            .find(|actor| actor.id == "blair")
            .unwrap();
        blair.room_id.clear();
        let mut state = WorldState::new(&content);
        let mut relationship = state.relationship("blair");
        relationship.follows_player = true;
        state.set_relationship("blair", relationship);
        let mut lines = NarrativeLines::default();

        handle_player_moved(&mut state, &content, "kitchen", &mut lines);

        assert!(!state.actors.actor_room_overrides.contains_key("blair"));
        assert_eq!(state.actor_room_id("blair", ""), "");
    }

    #[test]
    fn coordinated_party_movement_emits_one_authored_summary() {
        let mut content = minimal_test_pack();
        content.settings.combat.player_actor_id = "player".to_string();
        content.settings.combat.health_stat_id = "stamina".to_string();
        content.messages.insert(
            "follow.party_follows".to_string(),
            PackMessage::Voiced {
                voice: PackMessageVoice::System,
                text: "{actors} move with you.".to_string(),
                speaker: None,
                target: None,
            },
        );
        content.messages.insert(
            "follow.actor_follows".to_string(),
            PackMessage::Narration("{actor} moves with you.".to_string()),
        );
        let mut state = WorldState::new(&content);
        state.set_follows_player("blair", true);
        state.set_follows_player("casey", true);
        let mut lines = NarrativeLines::default();

        handle_player_moved(&mut state, &content, "kitchen", &mut lines);

        assert_eq!(
            lines
                .0
                .iter()
                .filter(|line| line.text.contains("move with you"))
                .map(|line| line.text.as_str())
                .collect::<Vec<_>>(),
            vec!["Blair and Casey move with you."]
        );
        assert_eq!(
            lines
                .0
                .iter()
                .find(|line| line.text == "Blair and Casey move with you.")
                .map(|line| line.kind),
            Some(NarrativeLineKind::System)
        );
        assert_eq!(state.actor_room_id("blair", "lounge"), "kitchen");
        assert_eq!(state.actor_room_id("casey", "lounge"), "kitchen");
    }

    #[test]
    fn four_or_more_followers_use_the_scalable_party_message() {
        let mut content = minimal_test_pack();
        content.settings.combat.player_actor_id = "player".to_string();
        content.settings.combat.health_stat_id = "stamina".to_string();
        let mut blair_two = content.actor("blair").unwrap().clone();
        blair_two.id = "blair-2".to_string();
        let mut casey_two = content.actor("casey").unwrap().clone();
        casey_two.id = "casey-2".to_string();
        content.actors.extend([blair_two, casey_two]);
        rebuild_test_pack_indexes(&mut content);
        content.messages.insert(
            "follow.party_follows".to_string(),
            PackMessage::Narration("{actors} move with you.".to_string()),
        );
        content.messages.insert(
            "follow.large_party_follows".to_string(),
            PackMessage::Narration("Your party follows close behind.".to_string()),
        );
        let mut state = WorldState::new(&content);
        for actor_id in ["blair", "blair-2", "casey", "casey-2"] {
            state.set_follows_player(actor_id, true);
        }
        let mut lines = NarrativeLines::default();

        handle_player_moved(&mut state, &content, "kitchen", &mut lines);

        assert_eq!(
            lines
                .0
                .iter()
                .filter(|line| line.text.contains("party"))
                .map(|line| line.text.as_str())
                .collect::<Vec<_>>(),
            vec!["Your party follows close behind."]
        );
    }

    #[test]
    fn player_moved_hook_renders_handler_voiced_line_on_descent() {
        use crate::content::types::{
            ChannelKind, ChannelPrivacy, MessagingChannel, PackMessage, PackMessageVoice,
        };
        use serde_json::json;

        let mut content = minimal_test_pack();
        content.settings.combat.player_actor_id = "player".to_string();
        content.settings.feedback_channel_id = "handler-comms".to_string();
        content.presentation.presentation_text.actor_speech = "{actor_name}: {text}".to_string();
        content.settings.channels = vec![MessagingChannel {
            id: "handler-comms".to_string(),
            kind: ChannelKind::Direct,
            privacy: ChannelPrivacy::Private,
            when: Vec::new(),
            participants: vec!["player".to_string(), "blair".to_string()],
            label: None,
        }];
        content
            .actors
            .iter_mut()
            .find(|actor| actor.id == "blair")
            .unwrap()
            .name = "Handler".to_string();
        content.messages.insert(
            "handler.descend.deep_wood".to_string(),
            PackMessage::Voiced {
                voice: PackMessageVoice::Handler,
                text: "Deeper. Of course it goes deeper.".to_string(),
                speaker: None,
                target: None,
            },
        );
        content.hooks.insert(
            "player.moved".to_string(),
            json!({
                "rule": "effect_table",
                "rule_config": {
                    "cases_path": "rules",
                    "next_on_match": "complete",
                    "next_on_default": "complete",
                    "default_payload_template": { "effects": [] }
                },
                "input_overlay": {
                    "rules": [
                        {
                            "conditions": [
                                { "path": "to_room_id", "operator": "equal", "value": "d1c1" },
                                { "path": "first_visit", "operator": "equal", "value": true }
                            ],
                            "payload_template": {
                                "kind": "narrate_message",
                                "key": "handler.descend.deep_wood"
                            }
                        }
                    ]
                }
            }),
        );
        let mut state = WorldState::new(&content);
        let mut lines = NarrativeLines::default();

        handle_player_moved(&mut state, &content, "d1c1", &mut lines);

        assert!(lines
            .0
            .iter()
            .any(|line| line.kind == NarrativeLineKind::Channel
                && line.text.contains("Deeper")));

        // Second visit to the same room should NOT trigger the hook
        let mut second_lines = NarrativeLines::default();
        handle_player_moved(&mut state, &content, "d1c1", &mut second_lines);
        assert!(!second_lines
            .0
            .iter()
            .any(|line| line.kind == NarrativeLineKind::Channel
                && line.text.contains("Deeper")));
    }

    #[test]
    fn packs_without_a_party_summary_keep_per_member_narration() {
        let mut content = minimal_test_pack();
        content.settings.combat.player_actor_id = "player".to_string();
        content.settings.combat.health_stat_id = "stamina".to_string();
        content.messages.insert(
            "follow.actor_follows".to_string(),
            PackMessage::Narration("{actor} moves with you.".to_string()),
        );
        let mut state = WorldState::new(&content);
        state.set_follows_player("blair", true);
        state.set_follows_player("casey", true);
        let mut lines = NarrativeLines::default();

        handle_player_moved(&mut state, &content, "kitchen", &mut lines);

        assert_eq!(
            lines
                .0
                .iter()
                .filter(|line| line.text.contains("moves with you"))
                .count(),
            2
        );
    }
}
