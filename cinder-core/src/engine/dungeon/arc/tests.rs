use super::{
    ActiveArc, ArcFinale, ArcPlanningRequest, ArcQuestType, WorldFactVisibility,
    continuity::ArcHistory,
};
use crate::engine::campaign::{CampaignLore, CampaignLoreKind};
use crate::engine::dungeon::item_blueprints::GeneratedItemTemplate;
use serde_json::json;

fn survey_draft() -> serde_json::Value {
    let phase = |action: &str, change: &str, next: &str| json!({"action":action,"change":change,"next":next});
    json!({
        "title": "The Survey",
        "central_question": "Who made the marks?",
        "lore_ids": ["old_city"],
        "story": {
            "shape": "hidden_chamber",
            "qi": phase("Study the marker", "Learn whose marks these were", "Trace the missing plate"),
            "cheng": phase("Recover the plate", "Restore the original survey", "Compare against the marks"),
            "zhuan": phase("Compare the marks", "Discover they aren't a route", "Look for the boundary"),
            "he": phase("Open the boundary arch", "Uncover the square", "Follow the road out of the square")
        },
        "beats": [
            {"quest_type":"investigate_site","title":"A Mark","site_label":"Marker","briefing":"The Guild needs to know who surveyed these tunnels.","objective":"Study it.","discovery":"The surveyor carried the Civic Seal."},
            {"quest_type":"retrieve_memento","title":"A Plate","item_name":"Plate","briefing":"The seal's outline suggests a matching plate is missing.","objective":"Find it.","discovery":"It aligns with the mark."},
            {"quest_type":"investigate_site","title":"The Boundary","site_label":"Boundary","briefing":"The plate shows where the marks stop.","objective":"Trace it.","discovery":"The marks indicate a boundary."}
        ],
        "finale": {
            "kind": "unlock_location",
            "threshold": {"quest_type":"unlock_location","title":"The Threshold","site_label":"Arch","briefing":"The only break in the drawn boundary is the arch.","objective":"Study it.","discovery":"It opens into the square."},
            "room_title":"Lost Square","room_description":"An empty square.",
            "anticipation":"The plate turns.","revelation":"A wall opens.",
            "artifact":{"name":"Civic Seal","description":"An engraved bronze seal.","template":"trade_good"}
        }
    })
}

#[test]
fn planner_draft_cannot_choose_the_threshold_quest_type() {
    let plan = ArcPlanningRequest::parse_plan(&survey_draft().to_string()).unwrap();
    assert_eq!(
        plan.beats
            .iter()
            .map(|beat| beat.quest_type)
            .collect::<Vec<_>>(),
        [
            ArcQuestType::InvestigateSite,
            ArcQuestType::RetrieveMemento,
            ArcQuestType::InvestigateSite,
            ArcQuestType::InvestigateSite
        ]
    );
    assert_eq!(plan.beats.last().unwrap().title, "The Threshold");
}

#[test]
fn warning_requires_a_written_message_and_a_delivery_beat() {
    let mut plan = ArcPlanningRequest::parse_plan(&survey_draft().to_string()).unwrap();
    let parse = |quest_type: &str, message: &str| {
        serde_json::from_value(json!({
            "quest_type": quest_type, "title": "Delay the Descent", "target": "A Resident",
            "objective": "Carry the dispatch.", "discovery": "There is a dry route.",
            "warning": {"label": "Flood Dispatch", "message": message}
        }))
        .unwrap()
    };
    plan.beats[0] = parse("investigate_site", "Water is rising.");
    assert!(
        plan.beats[0]
            .validate_warning()
            .unwrap_err()
            .contains("only valid for deliver_parcel")
    );
    plan.beats[0] = parse("deliver_parcel", "");
    assert!(
        plan.beats[0]
            .validate_warning()
            .unwrap_err()
            .contains("warning.message")
    );
}

fn planning_request() -> ArcPlanningRequest {
    let lore = ["old_city", "floodplain"].map(|id| CampaignLore {
        id: id.into(),
        kind: CampaignLoreKind::Dungeon,
        statement: "A buried place.".into(),
        topics: vec![],
        visibility: WorldFactVisibility::Public,
    });
    let history = ArcHistory::default();
    ArcPlanningRequest {
        ordinal: 1,
        locale: "en".into(),
        available_primary_lore_ids: history.primary_sources(&lore),
        artifact_templates: vec![GeneratedItemTemplate::TradeGood],
        can_revive_delvers: false,
        rescue_profiles: vec!["scout".into()],
        lore: lore.into(),
        cast: vec![],
        surface_residents: vec![],
        facts: vec![],
        recent_deeds: vec![],
        recent_arcs: vec![],
        history,
    }
}

#[test]
fn a_new_plan_requires_a_supported_and_foreshadowed_artifact() {
    let request = planning_request();
    let mut draft = survey_draft();
    draft["finale"]["artifact"]["template"] = json!("healing_tonic");
    let accept = |draft: &serde_json::Value| {
        request.accept(ArcPlanningRequest::parse_plan(&draft.to_string()).unwrap())
    };
    assert!(
        accept(&draft)
            .unwrap_err()
            .contains("listed artifact template")
    );
    draft["finale"]["artifact"]["template"] = json!("trade_good");
    draft["finale"]["artifact"]["name"] = json!("Unmentioned Relic");
    assert!(accept(&draft).unwrap_err().contains("earlier beat"));
    draft["finale"].as_object_mut().unwrap().remove("artifact");
    assert!(ArcPlanningRequest::parse_plan(&draft.to_string()).is_err());
}

#[test]
fn rescue_requires_four_phases_and_a_playable_revival_finale() {
    let mut request = planning_request();
    let mut draft = survey_draft();
    draft["story"]["shape"] = json!("rescue");
    let parse =
        |draft: &serde_json::Value| ArcPlanningRequest::parse_plan(&draft.to_string()).unwrap();
    assert!(
        request
            .accept(parse(&draft))
            .unwrap_err()
            .contains("not a chamber")
    );
    draft["finale"] =
        json!({"kind":"aftermath","scene":"Trace the route the rescued delver found."});
    draft["beats"].as_array_mut().unwrap().push(json!({
        "quest_type":"revive_delver", "title":"Bring Them Home", "delver_name":"Neral",
        "briefing":"The marks lead to a fallen surveyor.", "objective":"Revive Neral.",
        "discovery":"The Plate records a service passage beneath the floodgate.",
        "appearance":"A traveler in a patched blue cloak.", "persona":"Blunt; surveys routes for others.", "profile_id":"scout",
        "background":"Neral surveys routes so their apprentice never has to risk the old flood stair.",
        "recruitment_line":"Lead on. I know which stairs to trust.",
        "revival_speech":"The Plate shows a service passage under the floodgate. I drowned trying the main stair before I saw it."
    }));
    assert!(
        request
            .accept(parse(&draft))
            .unwrap_err()
            .contains("surface reviver")
    );
    request.can_revive_delvers = true;
    assert!(request.accept(parse(&draft)).is_ok());
    let account = draft["beats"][3]["revival_speech"].clone();
    draft["beats"][3]["revival_speech"] = json!("The shadow is a fragment of what stirs deeper.");
    assert!(
        request
            .accept(parse(&draft))
            .unwrap_err()
            .contains("earlier quest's exact subject name")
    );
    draft["beats"][3]["revival_speech"] = account;
    draft["beats"][3]["profile_id"] = json!("invented_profile");
    assert!(
        request
            .accept(parse(&draft))
            .unwrap_err()
            .contains("rescue_profiles")
    );
    draft["beats"][3]["profile_id"] = json!("scout");
    draft["beats"][3]
        .as_object_mut()
        .unwrap()
        .remove("delver_name");
    draft["beats"][3]["target"] = json!("Neral");
    let error = ArcPlanningRequest::parse_plan(&draft.to_string()).unwrap_err();
    assert!(
        error.contains("beats[3]") && error.contains("missing field `delver_name`"),
        "{error}"
    );
    draft["beats"][3]["delver_name"] = json!("Neral");
    draft["story"]["zhuan"]["next"] = json!("");
    assert!(
        request
            .accept(parse(&draft))
            .unwrap_err()
            .contains("story.zhuan: next")
    );
    draft["story"].as_object_mut().unwrap().remove("zhuan");
    let error = ArcPlanningRequest::parse_plan(&draft.to_string()).unwrap_err();
    assert!(
        error.contains("story") && error.contains("missing field `zhuan`"),
        "{error}"
    );
}

fn resolve(arc: &mut ActiveArc) {
    arc.resolved = true;
    arc.quest_ids = (1..=arc.plan.beats.len())
        .map(|step| format!("{}_beat_{step}", arc.id()))
        .collect();
}

#[test]
fn old_save_rotates_then_continues_from_new_discoveries_after_lore_runs_out() {
    let mut request = planning_request();
    let plan = ArcPlanningRequest::parse_plan(&survey_draft().to_string()).unwrap();
    let mut original = request.accept(plan.clone()).unwrap();
    resolve(&mut original);
    let mut saved = serde_json::to_value(original).unwrap();
    saved["plan"]
        .as_object_mut()
        .unwrap()
        .remove("central_question");
    saved["plan"].as_object_mut().unwrap().remove("story");
    let mut resolved: ActiveArc = serde_json::from_value(saved).unwrap();

    for ordinal in 2..=9 {
        request.ordinal = ordinal;
        request.focus_on_successor(&resolved);
        let expected = if ordinal == 2 {
            "floodplain".into()
        } else {
            format!("planned_arc_{}_beat_4_discovery", ordinal - 1)
        };
        assert_eq!(request.available_primary_lore_ids, [expected.clone()]);
        let mut next = plan.clone();
        next.title = format!("Arc {ordinal}");
        next.central_question = format!("What happened at marker {ordinal}?");
        next.lore_ids = vec![expected, "old_city".into()];
        next.beats.last_mut().unwrap().discovery = format!("Marker {ordinal} is a gauge.");
        let ArcFinale::UnlockLocation {
            room_title,
            revelation,
            ..
        } = &mut next.finale
        else {
            unreachable!()
        };
        *room_title = format!("Chamber {ordinal}");
        *revelation = format!("The gauge reveals the depth of chamber {ordinal}.");
        let mut arc = request.accept(next).unwrap();
        resolve(&mut arc);
        resolved = serde_json::from_value(serde_json::to_value(arc).unwrap()).unwrap();
    }
}

#[test]
fn changing_the_title_and_source_does_not_allow_a_repeated_mystery_or_payoff() {
    let mut request = planning_request();
    let mut plan = ArcPlanningRequest::parse_plan(&survey_draft().to_string()).unwrap();
    let mut original = request.accept(plan.clone()).unwrap();
    resolve(&mut original);
    request.focus_on_successor(&original);
    plan.title = "A Different Survey".into();
    plan.lore_ids = vec!["floodplain".into()];
    plan.central_question = "WHO made the marks!".into();
    assert_eq!(
        request.accept(plan.clone()).unwrap_err(),
        "central_question repeats a resolved mystery"
    );
    plan.central_question = "Where did the water go?".into();
    assert_eq!(
        request.accept(plan.clone()).unwrap_err(),
        "finale.room_title repeats a location already uncovered"
    );
    let ArcFinale::UnlockLocation { room_title, .. } = &mut plan.finale else {
        unreachable!()
    };
    *room_title = "The Foundry".into();
    assert_eq!(
        request.accept(plan).unwrap_err(),
        "finale repeats a discovery already revealed"
    );
}
