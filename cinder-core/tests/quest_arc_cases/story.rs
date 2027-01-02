use super::*;

pub(super) const RESCUE_SCENE: &str = "Neral returns the survey slate to their apprentice. Before you leave, they scratch a lantern mark beside the North Sluice so you can find the bypass.";
pub(super) const RESCUE_SPEECH: &str = "The Lower road was a spillway. When the flood bell rang I mistook it for a signal to cross, but it was the gate opening. The Civic Seal on the North Sluice marks a bypass the water never reaches.";
pub(super) const RESCUE_FACT: &str = "The floodgate bell signals release, and the Civic Seal at the North Sluice marks a dry bypass.";
pub(super) const RESCUE_BRIEFING: &str = "The flood cut off Neral's return. Their apprentice can read the survey, but only Neral saw where the lower road went.";
pub(super) const DELVER_APPEARANCE: &str = "Their rain-dark cloak is pinned with a bent copper brooch. Old flood heights are scratched into the brass buckle of their left boot.";
pub(super) const DELVER_BACKGROUND: &str = "Neral taught their apprentice to sound flood stairs with a weighted line after a partner drowned on an unmarked route.";
pub(super) const RECRUITMENT_LINE: &str =
    "I'll walk with you. If I stop to sound a stair, stop with me.";
pub(super) const WARNING_SCENE: &str =
    "Maren marks the west drain on your map as the place to investigate next.";

pub(super) fn assert_resolved_without_chamber(state: &WorldState) {
    let world = &state.generated_world;
    let snapshot = world
        .active_arc
        .as_ref()
        .unwrap()
        .inspection_snapshot(&world.quests);
    assert_eq!(serde_json::to_value(snapshot).unwrap()["resolved"], true);
    assert!(
        !world.floors[&4]
            .rooms
            .iter()
            .any(|room| room.id == "planned_arc_1_beat_4_chamber")
    );
}

pub(super) fn draft(rescue: bool, request: &ArcPlanningRequest) -> Result<ArcPlan, DraftError> {
    let phase = |action: &str, change: &str, next: &str| json!({"action":action,"change":change,"next":next});
    let title = if request.ordinal == 1 {
        "The Survey"
    } else {
        "The Next Survey"
    };
    let question = if request.ordinal == 1 {
        "Why is the survey unfinished?"
    } else {
        "What stopped the new expedition?"
    };
    let (shape, mut end, mut scene) = if rescue {
        assert!(request.can_revive_delvers);
        (
            "rescue",
            json!({
                "quest_type":"revive_delver","title":"A Missing Surveyor","target":"Neral",
                "briefing": RESCUE_BRIEFING, "objective":"Bring Neral back to the altar.","discovery": RESCUE_FACT,
                "rescue": {"appearance": DELVER_APPEARANCE, "background": DELVER_BACKGROUND, "persona":"Neral speaks plainly and measures hazards by familiar distances.", "profile_id":"delver_spellblade", "recruitment_line": RECRUITMENT_LINE, "revival_speech":RESCUE_SPEECH}
            }),
            RESCUE_SCENE,
        )
    } else {
        ("carry_the_warning", warning::beat(), WARNING_SCENE)
    };
    if request.ordinal > 1 {
        end["discovery"] = json!("The eastern ledges drain into a different channel.");
        scene = "Trace the eastern channel to see where the water goes.";
    }
    serde_json::from_value(json!({
        "title": title,
        "central_question": question,
        "lore_ids": [&request.available_primary_lore_ids[0]],
        "story": {
            "shape": shape,
            "qi": phase("Check the survey markers", "Establish a safe route", "Check where the route stops"),
            "cheng": phase("Survey the lower road", "Find an alternate route", "Test whether the diverted water reaches it"),
            "zhuan": phase("Inspect the drain", "Learn the road isn't safe after all", "Get the evidence back to the surface"),
            "he": phase("Return to the surface", "Resolve what happened on the route", "Investigate the source below")
        },
        "beats": [
            {"quest_type":"investigate_site","title":"A Mark","target":"Marker","objective":"Study it.","discovery":"The first path drains downhill."},
            {"quest_type":"investigate_site","title":"An Alternate Route","target":"Lower road","objective":"Survey it.","discovery":"An alternate route runs alongside."},
            {"quest_type":"investigate_site","title":"An Open Drain","target":"Drain","objective":"Inspect it.","discovery":"The missing surveyor was cut off by the flood."},
            end
        ],
        "finale": {"kind":"aftermath","scene":scene}
    })).map_err(|error| DraftError::InvalidResponse(error.to_string()))
}

pub(super) fn reach_finale(
    runtime: &mut CinderRuntime,
    dialogue: &Arc<dyn DialogueGenerator>,
) -> WorldState {
    for floor in 1..=3 {
        let mut state = runtime.export_state().unwrap();
        state.pending_floor_generation = Some(floor);
        *runtime =
            CinderRuntime::with_dialogue_generator(load_lyra_pack(), state, Arc::clone(dialogue))
                .unwrap();
        runtime.generate_pending_floor().unwrap();
        let mut state = runtime.export_state().unwrap();
        let feature_id = format!("quest_site_planned_arc_1_beat_{floor}_1");
        let (room, feature) = state.generated_world.floors[&floor]
            .rooms
            .iter()
            .find_map(|room| {
                room.features
                    .iter()
                    .find(|feature| feature.id == feature_id)
                    .map(|feature| (room, feature))
            })
            .unwrap();
        let command = format!("do {}:{}", feature.id, feature.interactions[0].id);
        state.current_room_id = room.id.clone();
        state.combat.invisible_until_minute = Some(state.clock.current_time_minutes + 10);
        *runtime =
            CinderRuntime::with_dialogue_generator(load_lyra_pack(), state, Arc::clone(dialogue))
                .unwrap();
        runtime.run_turn(&command).unwrap();
    }
    let mut state = runtime.export_state().unwrap();
    state.pending_floor_generation = Some(4);
    serde_json::from_value(serde_json::to_value(state).unwrap()).unwrap()
}
