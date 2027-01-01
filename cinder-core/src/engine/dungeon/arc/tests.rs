use super::{ArcPlanningRequest, ArcQuestType};
use serde_json::json;

#[test]
fn planner_draft_cannot_choose_the_threshold_quest_type() {
    let raw = json!({
        "title": "The Survey",
        "lore_ids": ["old_city"],
        "beats": [
            {"quest_type":"investigate_site","title":"A Mark","target":"Marker","objective":"Study it.","discovery":"It names a surveyor."},
            {"quest_type":"retrieve_memento","title":"A Plate","target":"Plate","objective":"Find it.","discovery":"It aligns with the mark."}
        ],
        "finale": {
            "threshold": {"quest_type":"unlock_location","title":"The Threshold","target":"Arch","objective":"Study it.","discovery":"It opens into the square."},
            "room_title":"Lost Square","room_description":"An empty square.",
            "anticipation":"The plate turns.","revelation":"A wall opens."
        }
    });
    let plan = ArcPlanningRequest::parse_plan(&raw.to_string()).unwrap();
    assert_eq!(
        plan.beats
            .iter()
            .map(|beat| beat.quest_type)
            .collect::<Vec<_>>(),
        [
            ArcQuestType::InvestigateSite,
            ArcQuestType::RetrieveMemento,
            ArcQuestType::InvestigateSite
        ]
    );
    assert_eq!(plan.beats.last().unwrap().title, "The Threshold");
}
