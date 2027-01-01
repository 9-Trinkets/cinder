use crate::content::types::{ActorCapability, ActorDefinition, ContentPack, SkillDefinition};
use crate::engine::dungeon::quests::{GeneratedQuest, quest_kind_str};

use super::choices::ChoiceOption;

pub fn skill(skill: &SkillDefinition) -> ChoiceOption<'_> {
    ChoiceOption {
        kind: "skill",
        instance_id: &skill.id,
        group_id: &skill.id,
        label: &skill.label,
    }
}

pub fn quest(quest: &GeneratedQuest) -> ChoiceOption<'_> {
    let category = quest_kind_str(quest);
    ChoiceOption {
        kind: "quest",
        instance_id: &quest.id,
        group_id: category,
        label: category,
    }
}

pub fn recruit<'a>(content: &'a ContentPack, actor: &'a ActorDefinition) -> ChoiceOption<'a> {
    let job = actor
        .profiles
        .iter()
        .filter_map(|id| content.actor_profile(id))
        .find_map(|profile| {
            profile
                .job_label
                .as_deref()
                .filter(|label| !label.trim().is_empty())
                .map(|label| (profile.id.as_str(), label))
        })
        .or_else(|| {
            actor
                .profiles
                .iter()
                .filter_map(|id| content.actor_profile(id))
                .find(|profile| {
                    profile
                        .capabilities
                        .contains(&ActorCapability::DungeonDelver)
                })
                .map(|profile| (profile.id.as_str(), profile.id.as_str()))
        });
    let (group_id, label) = job.unwrap_or(("unclassified", "unclassified"));
    ChoiceOption {
        kind: "recruitment",
        instance_id: &actor.id,
        group_id,
        label,
    }
}
