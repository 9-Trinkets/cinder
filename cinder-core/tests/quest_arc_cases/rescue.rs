use super::*;

#[test]
fn a_rescue_beat_advances_only_after_the_named_delver_is_revived() {
    let dialogue: Arc<dyn DialogueGenerator> = Arc::new(ArcDialogue {
        rescue: true,
        ..Default::default()
    });
    let load = |state| {
        CinderRuntime::with_dialogue_generator(load_lyra_pack(), state, Arc::clone(&dialogue))
            .unwrap()
    };
    let mut runtime =
        CinderRuntime::new_game_with_dialogue_generator(load_lyra_pack(), Arc::clone(&dialogue), 1)
            .unwrap();
    let descend = |runtime: &mut CinderRuntime, floor| {
        let mut state = runtime.export_state().unwrap();
        state.pending_floor_generation = Some(floor);
        *runtime = load(state);
        runtime.generate_pending_floor().unwrap();
    };
    runtime = load(story::reach_finale(&mut runtime, &dialogue));
    let arrival = runtime.generate_pending_floor().unwrap();
    assert!(
        arrival
            .lines
            .iter()
            .any(|line| line.text.contains(story::RESCUE_BRIEFING))
    );
    assert!(
        runtime
            .quest_summaries()
            .unwrap()
            .iter()
            .any(|quest| quest.message == story::RESCUE_BRIEFING)
    );
    let mut state = runtime.export_state().unwrap();
    let QuestObjective::ReviveDelver {
        actor_id,
        actor_name,
        ..
    } = &state.generated_world.quests[3].objective
    else {
        panic!("expected a targeted revival");
    };
    assert_eq!(actor_name, "Neral");
    let target = actor_id.clone();
    let corpse = format!("corpse_{target}");
    assert!(state.actor_is_defeated(&target, "hp"));
    state.current_room_id = state.generated_world.fallen_delvers[&corpse]
        .death_room_id
        .clone();
    state.combat.invisible_until_minute = Some(state.clock.current_time_minutes + 10);
    state
        .generated_world
        .delver_revival_counts
        .insert("another_delver".into(), 1);
    runtime = load(state);
    runtime.run_turn(&format!("take {corpse}")).unwrap();
    descend(&mut runtime, 5);

    let mut carried: WorldState =
        serde_json::from_value(serde_json::to_value(runtime.export_state().unwrap()).unwrap())
            .unwrap();
    assert!(carried.has_item(&corpse));
    assert_eq!(carried.generated_world.quests.len(), 4);
    assert_eq!(
        carried.generated_world.quests[3].status,
        QuestStatus::Active
    );
    let clue = story::RESCUE_FACT;
    assert!(
        !carried
            .generated_world
            .chronicle
            .facts
            .iter()
            .any(|fact| fact.statement == clue)
    );
    carried.current_room_id = "revival_altar".into();
    runtime = load(carried);
    let revival = runtime
        .run_turn(&format!("do seraphine:revive_{target}"))
        .unwrap();
    let speech = revival
        .lines
        .iter()
        .position(|line| {
            line.kind == cinder_core::engine::narrative::NarrativeLineKind::Speech
                && line.speaker.as_deref() == Some("Neral")
                && line.text == story::RESCUE_SPEECH
        })
        .unwrap();
    assert!(!revival.lines.iter().any(|line| line.text == clue));
    assert!(
        revival
            .lines
            .iter()
            .skip(speech + 1)
            .any(|line| line.text == story::RESCUE_SCENE)
    );
    assert!(runtime.consume_pending_paced_reveal().unwrap());
    let saved = runtime.export_state().unwrap();
    assert!(
        saved
            .generated_world
            .chronicle
            .facts
            .iter()
            .any(|fact| fact.statement == story::RESCUE_FACT)
    );
    assert_eq!(
        saved.generated_world.quests[3].status,
        QuestStatus::Completed
    );
    assert!(!saved.has_item(&corpse));
    assert!(saved.actor_stat(&target, "hp") > 1);
    assert_eq!(
        saved.actor_current_room_id(runtime.content(), &target),
        "revival_altar"
    );

    story::assert_resolved_without_chamber(&saved);
    let actor = runtime.content().actor(&target).unwrap();
    assert_eq!(actor.inspect_text, story::DELVER_APPEARANCE);
    assert!(
        actor
            .prompt_context
            .character_notes
            .iter()
            .any(|note| note == story::DELVER_BACKGROUND)
    );
    assert!(!actor.skills.is_empty());
    let recruitment = runtime
        .run_turn(&format!("do {target}:recruit_to_party"))
        .unwrap();
    assert!(
        recruitment
            .lines
            .iter()
            .any(|line| line.text == story::RECRUITMENT_LINE)
    );
    assert!(runtime.export_state().unwrap().follows_player(&target));
    descend(&mut runtime, 6);
    let later = runtime.export_state().unwrap();
    assert_eq!(later.generated_world.quests[4].id, "planned_arc_2_beat_1");
    assert!(!later.generated_world.fallen_delvers.contains_key(&corpse));
}
