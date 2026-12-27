//! Test tier: integration
//!
//! Synthetic engine integration tests for narrative, menus, transformations,
//! actor interactions, beat completion messages, paced movies, and voice templates.

use cinder_core::content::types::{
    ActionDefinition, ActorDefinition, ActorPromptContext, ActorTransformation, AdvanceSignal,
    BeatDefinition, Condition, ContentPack, Interaction, ItemDefinition, ItemKind, MovieStyle,
    OpeningMenuDefinition, OpeningMenuOptionDefinition, OpeningMovieDefinition,
    OpeningMovieFrameDefinition, PackMessage, PanelDataSource, RoomDefinition, RoomExitDefinition,
    RoomFeatureDefinition, TransformationRename, TransformationTrigger, WorldEffect,
};
use cinder_core::engine::events::{TimestampedWorldEvent, WorldEvent};
use cinder_core::engine::narrative::{NarrativeLineKind, NarrativeLines};
use cinder_core::engine::reducer::apply_events;
use cinder_core::engine::reducer::transformations::maybe_apply_transformations;
use cinder_core::engine::runtime::CinderRuntime;
use cinder_core::engine::state::{WorldState, resolved_actor_prompt_context};
use cinder_core::engine::test_fixtures::{minimal_test_pack, rebuild_test_pack_indexes};
use std::collections::BTreeMap;

fn narrative_pack() -> ContentPack {
    let mut pack = minimal_test_pack();
    pack.settings.combat.player_actor_id = "player".to_string();
    pack.settings.combat.health_stat_id = "stamina".to_string();
    pack.settings.equipment_slots = ["ring".to_string()].into_iter().collect();
    pack.rooms = vec![
        RoomDefinition {
            id: "lounge".to_string(),
            title: "Lounge".to_string(),
            summary: "A quiet lounge.".to_string(),
            inspect_text: "A quiet lounge.".to_string(),
            features: vec![RoomFeatureDefinition {
                id: "lockbox".to_string(),
                label: "Lockbox".to_string(),
                interactions: vec![Interaction {
                    id: "unlock".to_string(),
                    label: "Unlock box".to_string(),
                    aliases: vec!["unlock box".to_string()],
                    when: vec![Condition::Carries("brass-key".to_string())],
                    effects: vec![
                        WorldEffect::ConsumeItem {
                            item_id: "brass-key".to_string(),
                        },
                        WorldEffect::SetStoryVar {
                            key: "box_open".to_string(),
                            value: "true".to_string(),
                            messages: Vec::new(),
                        },
                    ],
                    lines: vec![PackMessage::Narration(
                        "The lockbox clicks open.".to_string(),
                    )],
                    ..Default::default()
                }],
                ..Default::default()
            }],
            exits: vec![RoomExitDefinition {
                room_id: "kitchen".to_string(),
                label: "Kitchen".to_string(),
                aliases: vec!["kitchen".to_string()],
                menu_label: None,
                when: Vec::new(),
            }],
            ..Default::default()
        },
        RoomDefinition {
            id: "kitchen".to_string(),
            title: "Kitchen".to_string(),
            summary: "A bright kitchen.".to_string(),
            inspect_text: "A bright kitchen.".to_string(),
            exits: vec![RoomExitDefinition {
                room_id: "lounge".to_string(),
                label: "Lounge".to_string(),
                aliases: vec!["lounge".to_string()],
                menu_label: None,
                when: Vec::new(),
            }],
            ..Default::default()
        },
    ];
    pack.actors = vec![
        ActorDefinition {
            id: "player".to_string(),
            name: "Player".to_string(),
            room_id: "lounge".to_string(),
            initial_stats: BTreeMap::from([("stamina".to_string(), 20)]),
            ..Default::default()
        },
        ActorDefinition {
            id: "blair".to_string(),
            name: "Blair".to_string(),
            room_id: "lounge".to_string(),
            initial_stats: BTreeMap::from([("stamina".to_string(), 20)]),
            inspect_text: "Blair waits quietly.".to_string(),
            interactions: vec![Interaction {
                id: "ask_clue".to_string(),
                label: "Ask about clue".to_string(),
                aliases: vec!["ask clue".to_string()],
                lines: vec![PackMessage::Narration(
                    "Check behind the clock.".to_string(),
                )],
                repeatable: false,
                ..Default::default()
            }],
            transformations: vec![ActorTransformation {
                id: "awaken".to_string(),
                trigger: TransformationTrigger::StoryVar {
                    key: "wake_blair".to_string(),
                    value: "true".to_string(),
                },
                rename: Some(TransformationRename {
                    name: "Bram".to_string(),
                    inspect_text: Some("Bram stands taller now.".to_string()),
                    fragment: String::new(),
                    ..Default::default()
                }),
                ..Default::default()
            }],
            ..Default::default()
        },
        ActorDefinition {
            id: "casey".to_string(),
            name: "Casey".to_string(),
            room_id: "kitchen".to_string(),
            initial_stats: BTreeMap::from([("stamina".to_string(), 20)]),
            transformations: vec![ActorTransformation {
                id: "calm_shift".to_string(),
                trigger: TransformationTrigger::StoryVar {
                    key: "calm_casey".to_string(),
                    value: "true".to_string(),
                },
                rename: Some(TransformationRename {
                    prompt_context: Some(ActorPromptContext {
                        character_notes: vec!["Feels deeply relieved.".to_string()],
                        ..Default::default()
                    }),
                    ..Default::default()
                }),
                silent: true,
                ..Default::default()
            }],
            ..Default::default()
        },
    ];
    pack.items.extend([
        ItemDefinition {
            id: "brass-key".to_string(),
            label: "brass key".to_string(),
            kind: ItemKind::Key,
            ..Default::default()
        },
        ItemDefinition {
            id: "signet".to_string(),
            label: "signet ring".to_string(),
            kind: ItemKind::Trinket,
            equip_slots: vec!["ring".to_string()],
            ..Default::default()
        },
    ]);
    pack.actions.push(ActionDefinition {
        id: "hug".to_string(),
        command: "HUG".to_string(),
        phrases: vec!["hug".to_string()],
        player_enabled: true,
        event_text: "{actor_name} hugs {target_actor_name}.".to_string(),
        player_event_text: "You hug {target_actor_name}.".to_string(),
        target_player_event_text: "{actor_name} hugs you.".to_string(),
        ..Default::default()
    });
    pack.menus.push(OpeningMenuDefinition {
        id: "blair_choice".to_string(),
        actor_id: "blair".to_string(),
        requires_actor_present: true,
        selection_prompt: "Pick a drink:".to_string(),
        selection_var_key: "drink".to_string(),
        selection_confirmation: "Served {drink}.".to_string(),
        options: vec![OpeningMenuOptionDefinition {
            id: "tea".to_string(),
            title: "Tea".to_string(),
            menu_text: "1. Tea".to_string(),
            ..Default::default()
        }],
        ..Default::default()
    });
    pack.movies.push(OpeningMovieDefinition {
        id: "interlude".to_string(),
        style: MovieStyle::Card,
        frames: vec![OpeningMovieFrameDefinition {
            heading: "Later".to_string(),
            text: "Time passes.".to_string(),
            ..Default::default()
        }],
        ..Default::default()
    });
    pack.messages.extend([
        (
            "quest.closed".to_string(),
            PackMessage::Styled {
                kind: NarrativeLineKind::Channel,
                text: "Quest wrapped cleanly.".to_string(),
                speaker: Some("Handler".to_string()),
                target: None,
            },
        ),
        (
            "area.enter_two".to_string(),
            PackMessage::Styled {
                kind: NarrativeLineKind::Channel,
                text: "Fallback entering Area Two.".to_string(),
                speaker: Some("Handler".to_string()),
                target: None,
            },
        ),
    ]);
    rebuild_test_pack_indexes(&mut pack);
    pack
}

#[test]
fn actor_transformation_renames_omits_empty_fragment_and_shifts_prompt_silently() {
    let pack = narrative_pack();
    let mut state = WorldState::new(&pack);
    state.story_vars.set_unchecked("wake_blair", "true");

    let mut lines = NarrativeLines::default();
    assert!(maybe_apply_transformations(
        &mut state, &pack, "blair", &mut lines
    ));
    assert_eq!(
        state.actor_display_name(&pack, "blair").as_deref(),
        Some("Bram")
    );
    assert!(state.is_actor_awakened("blair"));
    for line in &lines.0 {
        assert_ne!(line.text.trim(), "\"\"");
        assert!(!line.text.trim().is_empty());
    }

    // Silent name-less prompt-only transformation updates prompt context without emitting lines.
    state.story_vars.set_unchecked("calm_casey", "true");
    let mut silent_lines = NarrativeLines::default();
    assert!(maybe_apply_transformations(
        &mut state,
        &pack,
        "casey",
        &mut silent_lines
    ));
    assert!(silent_lines.0.is_empty());
    let casey = pack.actor("casey").unwrap();
    let prompt = resolved_actor_prompt_context(&pack, &state, casey);
    assert!(
        prompt
            .character_notes
            .iter()
            .any(|n| n.contains("deeply relieved"))
    );
}

#[test]
fn room_scoped_menu_hides_away_from_actor_and_resumes_on_return() {
    let pack = narrative_pack();
    let mut state = WorldState::new(&pack);
    state.active_menu_id = Some("blair_choice".to_string());
    let runtime = CinderRuntime::from_state(pack, state, false).unwrap();

    assert!(runtime.current_active_menu_info().unwrap().is_some());
    assert_eq!(runtime.menu_choice_options().unwrap().unwrap().len(), 1);

    // Leaving Blair's room hides the menu and ignores numeric selection.
    runtime.run_turn("go kitchen").unwrap();
    assert!(runtime.current_active_menu_info().unwrap().is_none());
    assert!(runtime.menu_choice_options().unwrap().is_none());
    runtime.run_turn("1").unwrap();
    assert_eq!(
        runtime.export_state().unwrap().story_vars.get("drink"),
        None
    );

    // Returning to lounge restores the menu and accepts choice 1.
    runtime.run_turn("go lounge").unwrap();
    assert!(runtime.current_active_menu_info().unwrap().is_some());
    let chosen = runtime.run_turn("1").unwrap();
    assert!(chosen.text().contains("Served Tea"), "{}", chosen.text());
    assert_eq!(
        runtime.export_state().unwrap().story_vars.get("drink"),
        Some("Tea")
    );
}

#[test]
fn actor_interaction_panel_and_one_time_consumption() {
    let pack = narrative_pack();
    let runtime = CinderRuntime::new(pack, false).unwrap();

    let opts = runtime
        .panel_options(&PanelDataSource::ActorInteractions)
        .unwrap();
    assert_eq!(opts.len(), 1);
    assert_eq!(opts[0].id, "blair:ask_clue");

    let out = runtime.run_turn("do blair:ask_clue").unwrap();
    assert!(out.text().contains("behind the clock"), "{}", out.text());

    let after = runtime
        .panel_options(&PanelDataSource::ActorInteractions)
        .unwrap();
    assert!(after.is_empty(), "one-time interaction must be consumed");
}

#[test]
fn beat_completion_message_one_shot_and_paced_movie_reveal() {
    let mut pack = narrative_pack();
    pack.beats.initial_stage_ids = vec!["step_1".to_string()];
    pack.beats.stages = vec![
        BeatDefinition {
            id: "step_1".to_string(),
            quest_id: Some("q1".to_string()),
            advance_signals: vec![AdvanceSignal::Conditional {
                signal: "story_vars_changed".to_string(),
                conditions: vec![Condition::StoryVar("go_step2".to_string())],
                next_stage_ids: None,
            }],
            next_stage_ids: vec!["step_2".to_string()],
            ..Default::default()
        },
        BeatDefinition {
            id: "step_2".to_string(),
            quest_id: Some("q1".to_string()),
            movie_id: "interlude".to_string(),
            paced: true,
            completion_message: Some("quest.closed".to_string()),
            advance_signals: vec![AdvanceSignal::Conditional {
                signal: "story_vars_changed".to_string(),
                conditions: vec![Condition::StoryVar("done".to_string())],
                next_stage_ids: None,
            }],
            ..Default::default()
        },
    ];
    rebuild_test_pack_indexes(&mut pack);

    let mut state = WorldState::new(&pack);
    let step1_out = apply_events(
        &mut state,
        &pack,
        &[TimestampedWorldEvent::now(WorldEvent::StoryVarSet {
            key: "go_step2".to_string(),
            value: "true".to_string(),
        })],
    );
    assert!(
        !step1_out
            .lines
            .0
            .iter()
            .any(|l| l.kind == NarrativeLineKind::Channel)
    );
    assert!(state.pending_paced_reveal);
    let runtime = CinderRuntime::from_state(pack.clone(), state, false).unwrap();
    let movie = runtime
        .consume_pending_projector_sequence()
        .unwrap()
        .expect("movie queued");
    assert_eq!(movie.id, "interlude");
    assert!(runtime.consume_pending_paced_reveal().unwrap());

    // Terminal stage emits completion_message once.
    let mut state = runtime.export_state().unwrap();
    let done_event = TimestampedWorldEvent::now(WorldEvent::StoryVarSet {
        key: "done".to_string(),
        value: "true".to_string(),
    });
    let first = apply_events(&mut state, &pack, std::slice::from_ref(&done_event));
    assert!(
        first
            .lines
            .0
            .iter()
            .any(|l| l.kind == NarrativeLineKind::Channel && l.text.contains("Quest wrapped"))
    );
    let second = apply_events(&mut state, &pack, &[done_event]);
    assert!(
        !second
            .lines
            .0
            .iter()
            .any(|l| l.text.contains("Quest wrapped"))
    );
}

#[test]
fn three_way_voice_templates_key_room_scope_and_carries_equipped() {
    let pack = narrative_pack();

    let run_hug = |actor_id: &str, actor_name: &str, target_id: &str, target_name: &str| {
        let mut state = WorldState::new(&pack);
        let out = apply_events(
            &mut state,
            &pack,
            &[TimestampedWorldEvent::now(WorldEvent::ActorCommandUsed {
                actor_id: actor_id.to_string(),
                actor_name: actor_name.to_string(),
                room_id: "lounge".to_string(),
                command_id: "hug".to_string(),
                target_room_id: None,
                target_actor_id: Some(target_id.to_string()),
                target_actor_name: Some(target_name.to_string()),
                context_label: None,
                feature_id: None,
                freeform_text: None,
            })],
        );
        out.lines.0[0].text.clone()
    };
    assert_eq!(
        run_hug("player", "Player", "blair", "Blair"),
        "You hug Blair."
    );
    assert_eq!(
        run_hug("blair", "Blair", "player", "Player"),
        "Blair hugs you."
    );
    assert_eq!(
        run_hug("blair", "Blair", "casey", "Casey"),
        "Blair hugs Casey."
    );

    // Condition::Carries matches equipped items as well as carried inventory items.
    let mut state = WorldState::new(&pack);
    state
        .inventory
        .equipment
        .insert("ring".to_string(), "signet".to_string());
    let ctx = cinder_core::engine::conditions::ConditionContext::new(&pack, &state, "lounge");
    assert!(cinder_core::engine::conditions::holds(
        &Condition::Carries("signet".to_string()),
        &ctx
    ));

    // Room-scoped key rejects wrong room.
    let mut state = WorldState::new(&pack);
    state.current_room_id = "kitchen".to_string();
    state.add_item("brass-key");
    let runtime = CinderRuntime::from_state(pack, state, false).unwrap();
    let wrong = runtime.run_turn("unlock box").unwrap();
    assert!(!wrong.text().contains("clicks open"), "{}", wrong.text());
}
