use super::*;
use cinder_core::content::types::PanelDataSource;

const MESSAGE: &str = "The lower road drains into the west steps after rainfall.";
const CLUE: &str = "Maren recognizes the Civic Seal that marks the dry route.";

pub(super) fn beat() -> serde_json::Value {
    json!({
        "quest_type": "deliver_parcel",
        "title": "Keep Off the West Steps",
        "target": "Maren",
        "objective": "Carry the warning about the west steps to Maren.",
        "discovery": CLUE,
        "warning": {"label": "Rain Watch Dispatch", "message": MESSAGE},
    })
}

pub(super) fn supply_sender(floor: &mut GeneratedFloorSpec) {
    floor.npc.name = "Rovan".into();
    floor.planned_commission = Some(GeneratedCommissionSpec {
        recipient_name: "Rovan".into(),
        parcel_label: "Wrong Parcel".into(),
        parcel_description: "Something else entirely.".into(),
        delivery_destination_actor_id: "elda".into(),
        delivery_note: "Everyone has already escaped.".into(),
        ..Default::default()
    });
}

#[test]
fn a_planned_warning_keeps_its_message_and_advances_only_at_the_named_recipient() {
    let dialogue: Arc<dyn DialogueGenerator> = Arc::new(ArcDialogue {
        warning: true,
        ..Default::default()
    });
    let load = |state| {
        CinderRuntime::with_dialogue_generator(load_lyra_pack(), state, Arc::clone(&dialogue))
            .unwrap()
    };
    let mut start =
        CinderRuntime::new_game_with_dialogue_generator(load_lyra_pack(), Arc::clone(&dialogue), 1)
            .unwrap();
    let state = story::reach_finale(&mut start, &dialogue);
    let mut relocalized = load_lyra_pack();
    relocalized
        .actors
        .iter_mut()
        .find(|actor| actor.id == "maren")
        .unwrap()
        .name = "Provisioner Maren".into();
    let mut runtime =
        CinderRuntime::with_dialogue_generator(relocalized, state, Arc::clone(&dialogue)).unwrap();
    runtime.generate_pending_floor().unwrap();

    let mut state = runtime.export_state().unwrap();
    let quest = &state.generated_world.quests[3];
    let quest_id = quest.id.clone();
    let QuestObjective::DeliverParcel {
        parcel_item_id,
        recipient_actor_id: Some(sender_id),
        recipient_name,
        ..
    } = &quest.objective
    else {
        panic!("expected a warning bound to a dungeon sender");
    };
    assert_eq!(recipient_name, "Rovan");
    let parcel = runtime.content().item(parcel_item_id).unwrap();
    assert_eq!(parcel.label, "Rain Watch Dispatch");
    assert_eq!(parcel.description, MESSAGE);
    let item_id = parcel.id.clone();
    let collect = format!("do {sender_id}:collect_quest_{quest_id}");
    state.current_room_id = state
        .actor_current_room_id(runtime.content(), sender_id)
        .to_string();
    state.combat.invisible_until_minute = Some(state.clock.current_time_minutes + 10);
    runtime = load(state);
    let pickup = runtime.run_turn(&collect).unwrap();
    assert!(
        !pickup
            .lines
            .iter()
            .any(|line| line.text.contains("already escaped"))
    );

    let mut state = runtime.export_state().unwrap();
    assert!(state.has_item(&item_id));
    assert_eq!(state.generated_world.quests[3].status, QuestStatus::Active);
    assert!(
        !state
            .generated_world
            .chronicle
            .facts
            .iter()
            .any(|fact| fact.statement == CLUE)
    );
    state.current_room_id = runtime.content().actor("elda").unwrap().room_id.clone();
    runtime = load(state);
    assert!(
        !runtime
            .panel_options(&PanelDataSource::ActorInteractions)
            .unwrap()
            .iter()
            .any(|option| option.id.contains(&quest_id))
    );

    let mut state = runtime.export_state().unwrap();
    state.current_room_id = runtime.content().actor("maren").unwrap().room_id.clone();
    runtime = load(state);
    let delivered = runtime
        .run_turn(&format!("do maren:deliver_quest_{quest_id}"))
        .unwrap();
    let handoff = delivered
        .lines
        .iter()
        .position(|line| line.text.contains("hand over the Rain Watch Dispatch"))
        .unwrap();
    let clue = delivered
        .lines
        .iter()
        .position(|line| line.text == CLUE)
        .unwrap();
    assert!(handoff < clue);
    assert!(
        delivered
            .lines
            .iter()
            .skip(clue + 1)
            .any(|line| line.text == story::WARNING_SCENE)
    );
    assert!(runtime.consume_pending_paced_reveal().unwrap());
    let state = runtime.export_state().unwrap();
    assert!(!state.has_item(&item_id));
    assert!(
        state.generated_world.chronicle.personal_memories["maren"]
            .iter()
            .any(|memory| memory.contains(MESSAGE) && memory.contains(CLUE))
    );
    assert_eq!(
        state.generated_world.quests[3].status,
        QuestStatus::Completed
    );
    story::assert_resolved_without_chamber(&state);
}
