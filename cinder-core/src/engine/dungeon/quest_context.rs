use super::quests::{GatherSource, GeneratedQuest, QuestObjective, QuestStatus, quest_kind_str};
use super::quests_delivery::destination_label;
use super::quests_spec::{QuestHistoryBrief, QuestObligation};

pub fn build_quest_obligations(
    quests: &[GeneratedQuest],
    floor_number: u32,
) -> Vec<QuestObligation> {
    quests
        .iter()
        .filter(|q| {
            q.target_floor == floor_number
                && matches!(q.status, QuestStatus::Posted | QuestStatus::Active)
        })
        .map(obligation_from_quest)
        .collect()
}

fn obligation_from_quest(quest: &GeneratedQuest) -> QuestObligation {
    match &quest.objective {
        QuestObjective::GatherItems {
            item_label,
            required_count,
            source,
            ..
        } => {
            let (archetype, target_name, target_detail) = match source {
                GatherSource::Flora {
                    feature_label,
                    feature_inspect,
                } => (
                    "gather_flora".to_string(),
                    feature_label.clone(),
                    feature_inspect.clone(),
                ),
                GatherSource::MonsterDrop => (
                    "gather_monster_drop".to_string(),
                    item_label.clone(),
                    format!("Dropped by monsters on Floor {}.", quest.target_floor),
                ),
            };
            QuestObligation {
                quest_id: quest.id.clone(),
                title: quest.title.clone(),
                patron_name: quest.patron_name.clone(),
                archetype,
                story: quest.story.clone(),
                target_name,
                target_detail,
                count: *required_count,
            }
        }
        QuestObjective::RetrieveMemento {
            item_label,
            cache_label,
            cache_inspect,
            ..
        } => QuestObligation {
            quest_id: quest.id.clone(),
            title: quest.title.clone(),
            patron_name: quest.patron_name.clone(),
            archetype: "retrieve_memento".to_string(),
            story: quest.story.clone(),
            target_name: format!("{item_label} ({cache_label})"),
            target_detail: cache_inspect.clone(),
            count: 1,
        },
        QuestObjective::AvengeFoe {
            quarry_name,
            quarry_inspect,
            ..
        } => QuestObligation {
            quest_id: quest.id.clone(),
            title: quest.title.clone(),
            patron_name: quest.patron_name.clone(),
            archetype: "avenge_foe".to_string(),
            story: quest.story.clone(),
            target_name: quarry_name.clone(),
            target_detail: quarry_inspect.clone(),
            count: 1,
        },
        QuestObjective::InvestigateSite { sites, .. } => {
            let names = sites
                .iter()
                .map(|s| s.label.as_str())
                .collect::<Vec<_>>()
                .join(", ");
            QuestObligation {
                quest_id: quest.id.clone(),
                title: quest.title.clone(),
                patron_name: quest.patron_name.clone(),
                archetype: "investigate_site".to_string(),
                story: quest.story.clone(),
                target_name: names,
                target_detail: format!(
                    "Study {} lore sites on Floor {}.",
                    sites.len().max(1),
                    quest.target_floor
                ),
                count: sites.len().max(1) as u32,
            }
        }
        QuestObjective::DeliverParcel {
            parcel_label,
            recipient_name,
            recipient_role_hint,
            destination,
            ..
        } => QuestObligation {
            quest_id: quest.id.clone(),
            title: quest.title.clone(),
            patron_name: quest.patron_name.clone(),
            archetype: "deliver_parcel".to_string(),
            story: quest.story.clone(),
            target_name: recipient_name.clone(),
            target_detail: format!(
                "Sender of {parcel_label}: {recipient_name} ({recipient_role_hint}). Destination: {}.",
                destination_label(destination.as_ref())
            ),
            count: 1,
        },
        QuestObjective::ReviveDelver { actor_name, .. } => QuestObligation {
            quest_id: quest.id.clone(),
            title: quest.title.clone(),
            patron_name: quest.patron_name.clone(),
            archetype: "revive_delver".to_string(),
            story: quest.story.clone(),
            target_name: actor_name.clone(),
            target_detail: super::quests::quest_objective_summary(quest),
            count: 1,
        },
    }
}

pub fn build_quest_history_digest(quests: &[GeneratedQuest]) -> Vec<QuestHistoryBrief> {
    quests
        .iter()
        .map(|q| QuestHistoryBrief {
            quest_id: q.id.clone(),
            title: q.title.clone(),
            patron_name: q.patron_name.clone(),
            story: q.story.clone(),
            archetype: quest_kind_str(q).to_string(),
            target_floor: q.target_floor,
            status: q.status.as_str().to_string(),
            arc_id: q.arc_id.clone(),
            arc_title: q.arc_title.clone(),
            chain_step: q.chain_step,
            lore_statement: (q.status == QuestStatus::Completed)
                .then(|| q.lore.as_ref().map(|l| l.statement.clone()))
                .flatten(),
            completion_outcome: (q.status == QuestStatus::Completed).then(|| completion_outcome(q)),
        })
        .collect()
}

fn completion_outcome(quest: &GeneratedQuest) -> String {
    let floor = quest.target_floor;
    match &quest.objective {
        QuestObjective::GatherItems {
            item_label,
            required_count,
            ..
        } => {
            format!("The adventurer gathered {required_count} {item_label} on Floor {floor}.")
        }
        QuestObjective::RetrieveMemento { item_label, .. } => {
            format!(
                "The adventurer recovered {item_label} on Floor {floor}. It is no longer missing."
            )
        }
        QuestObjective::AvengeFoe {
            quarry_name,
            trophy_label,
            ..
        } => {
            format!(
                "The adventurer defeated {quarry_name} on Floor {floor} and claimed {trophy_label}."
            )
        }
        QuestObjective::InvestigateSite { sites, .. } => {
            let names = sites
                .iter()
                .map(|site| site.label.as_str())
                .collect::<Vec<_>>()
                .join(", ");
            format!("The adventurer investigated the sites on Floor {floor}: {names}.")
        }
        QuestObjective::DeliverParcel {
            parcel_label,
            recipient_name,
            destination,
            ..
        } => {
            format!(
                "The adventurer collected {parcel_label} from {recipient_name} on Floor {floor} and delivered it to {}.",
                destination_label(destination.as_ref())
            )
        }
        QuestObjective::ReviveDelver { actor_name, .. } => {
            format!(
                "The adventurer recovered {actor_name} from Floor {floor} and had them revived."
            )
        }
    }
}
