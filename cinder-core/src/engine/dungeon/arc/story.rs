use super::validation::validate_text;
use super::{ArcBeat, ArcFinale, ArcPlanningRequest, ArcQuestType};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub(super) enum StoryShape {
    Rescue,
    CarryTheWarning,
    HiddenChamber,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub(super) struct StoryOutline {
    shape: StoryShape,
    qi: Phase,
    cheng: Phase,
    zhuan: Phase,
    he: Phase,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
struct Phase {
    action: String,
    change: String,
    next: String,
}

impl StoryOutline {
    pub(super) fn validate(&self, beats: &[ArcBeat], finale: &ArcFinale) -> Result<(), String> {
        if beats.len() != 4 {
            return Err("provide one quest for each phase: qi, cheng, zhuan, he".into());
        }
        for (name, phase) in [
            ("qi", &self.qi),
            ("cheng", &self.cheng),
            ("zhuan", &self.zhuan),
            ("he", &self.he),
        ] {
            for (field, text) in [
                ("action", &phase.action),
                ("change", &phase.change),
                ("next", &phase.next),
            ] {
                validate_text(field, text, 350)
                    .map_err(|error| format!("story.{name}: {error}"))?;
            }
        }
        let last = &beats[3];
        if beats[..3]
            .iter()
            .any(|beat| beat.quest_type == ArcQuestType::ReviveDelver || beat.warning.is_some())
        {
            return Err("revive_delver and a written warning are reserved for their story's final phase, he".into());
        }
        match (self.shape, finale) {
            (StoryShape::HiddenChamber, ArcFinale::UnlockLocation { .. })
                if last.warning.is_none() => Ok(()),
            (StoryShape::Rescue, ArcFinale::Aftermath { .. })
                if last.quest_type == ArcQuestType::ReviveDelver => Ok(()),
            (StoryShape::CarryTheWarning, ArcFinale::Aftermath { .. })
                if last.quest_type == ArcQuestType::DeliverParcel && last.warning.is_some() => Ok(()),
            (StoryShape::Rescue, _) => Err("rescue must end with revive_delver and an aftermath, not a chamber".into()),
            (StoryShape::CarryTheWarning, _) => Err("carry_the_warning must end with a written deliver_parcel warning and an aftermath, not a chamber".into()),
            (StoryShape::HiddenChamber, _) => Err("hidden_chamber requires an unlock_location finale".into()),
        }
    }
}

impl ArcPlanningRequest {
    pub(crate) fn prompt(&self) -> String {
        let rescue = if self.can_revive_delvers {
            "rescue: First help people affected by the absence of one named delver. Show why that person mattered. The turn reveals what kept that same person from returning and establishes why revival is needed. Trace this through evidence the player can actually examine or recover; do not have a living prisoner or a freed delver speak before revival. End with exactly one revive_delver quest: recover and revive that same person. Their first words should answer something the opening made personal. Do not require recruitment or move other characters in narration.\n"
        } else {
            ""
        };
        let warning = if self.surface_residents.is_empty() {
            ""
        } else {
            "carry_the_warning: First make a local improvement that genuinely helps. Let that success shape later preparations. The turn shows why relying on that solution deeper down would be dangerous. End by delivering written evidence to someone who can use it. Their response points toward what can be done next below; do not claim they already prevented the danger. Final quest: deliver_parcel with a warning object (label: physical dispatch name, message: the warning itself).\n"
        };
        format!(
            "Plan one complete arc before any of its floors exist. Pick the story shape that best fits the dungeon lore. \
             First outline four phases (Qi-Cheng-Zhuan-He), then choose one complete, playable quest per phase:\n\
             qi (establish): solve a local problem that gives the player a personal reason to get involved in something larger.\n\
             cheng (develop): act on what the player currently understands and accomplish something useful; that success creates a responsibility, opportunity, or complication.\n\
             zhuan (turn): an outcome changes the player's goal, not just their destination. It should make sense in hindsight because of what the player did earlier.\n\
             he (bring it together): pay off what the opening made the player care about. Leave one specific, actionable reason to go deeper, not a final ending or a world-changing reward.\n\
             Each quest must change the situation and create the next quest. Don't just collect a sequence of clues or rely on rivalry or faction conflict. Before returning the plan, revise it if quests can swap places, the turn does not change the goal, or the ending does not pay off the opening.\n\
             Available story shapes:\n\
             {rescue}{warning}\
             hidden_chamber: The player acts on a mistaken understanding of the dungeon; the turn changes what they seek and the hidden chamber pays off that change. Foreshadow its claimable artifact by exact name in an earlier discovery. Use a listed artifact template; keep the reward local and reveal its significance on entry.\n\
             Put an ID from available_primary_lore_ids first in lore_ids (1-4 unique IDs total). Other citations are context. If the source is a recent resolution, take it as settled and explore a new consequence. Don't retell resolved stories. Localize prose. Leave exact floors, rooms and routes to floor generation. Use only supported actions; don't promise unmodeled events.\n\
             Return one JSON object with title, central_question, lore_ids, story, beats, finale. \
             story has shape and four keys qi, cheng, zhuan, he; each phase has action (what the player does), change (what changes as a result), and next (why that change leads to the next quest, or the deeper hook for he).\n\
             Each beat has quest_type, title, objective (a plain instruction for what the player can actually do), and discovery (a durable fact that action establishes). Use the named fields for that quest type below; do not use a generic target. Write the phase's action and change to match what the quest actually does:\n\
             investigate_site: site_label names a physical site, object, or trace the player can Study, not a person or creature. Study reveals evidence; it cannot free, heal, or move anyone or change the site.\n\
             retrieve_memento: item_name names the physical item the player recovers. Recovery does not perform a ritual, change enemy behavior, or hand the item to someone else.\n\
             avenge_foe: quarry_name names the hostile creature the player defeats. Completion claims its trophy; it does not clear a whole floor or make a route permanently safe.\n\
             gather_flora: plant_name names the plant the player harvests. Harvesting supplies it; it does not brew, administer, or cure anything.\n\
             deliver_parcel: recipient_name names the exact listed surface resident who receives the item, not the sender or a place. The floor designer supplies the dungeon sender. Handoff confirms receipt, not that the warning already changed events. Only the final Carry the Warning beat includes warning: {{\"label\":\"...\",\"message\":\"...\"}}.\n\
             revive_delver (final Rescue beat only): delver_name is a new person's short name, not a description, room, organization, or destination. appearance describes the living delver visually. persona describes how they speak and why they delve, without restating the reveal. profile_id is an exact ID from rescue_profiles. revival_speech is one or two first-person sentences the delver speaks on waking, conveying discovery without a speaker label or quotes. The player takes that person's body to the surface altar and has them revived. This is not an escort or jailbreak. The aftermath follows the spoken reveal and should not retell it.\n\
             For rescue or carry_the_warning, put all four quests in beats. finale is {{\"kind\":\"aftermath\",\"scene\":\"short aftermath after Continue expressing the specific deeper lead from story.he.next\"}}. No threshold, chamber, or artifact.\n\
             For hidden_chamber, put the first three quests in beats. finale is {{\"kind\":\"unlock_location\",\"threshold\":{{\"title\":\"...\",\"objective\":\"...\",\"site_label\":\"physical threshold to study\",\"discovery\":\"...\"}},\"room_title\":\"...\",\"room_description\":\"...\",\"anticipation\":\"what the player experiences before entering\",\"revelation\":\"what entering reveals\",\"artifact\":{{\"name\":\"...\",\"description\":\"...\",\"template\":\"listed artifact template\"}}}}. The engine assigns the threshold's investigation type.\n\
             All text fields must be nonblank. Titles, subject names and labels, room_title, artifact.name and warning.label: up to 100 chars. Room_description, revelation and scene: up to 500. Other prose: up to 350.\n{}",
            serde_json::to_string(self).expect("arc planning context is serializable")
        )
    }
}
