//! Deterministic offline fallback commission generator rotating across
//! diverse surface patrons and all 5 quest archetypes.

use super::quests::{GatherSource, GeneratedQuest, QuestObjective, QuestStatus, quest_kind_str};
use super::quests_delivery::destination_label;
use super::quests_spec::{
    GeneratedCommissionSpec, QuestHistoryBrief, QuestObligation, QuestSiteDraft,
};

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

/// Deterministic offline fallback commission targeting `floor_number + 1`,
/// rotating across diverse surface patrons and all 5 archetypes.
pub fn fallback_commission_for_next_floor(
    floor_number: u32,
    floor_title: &str,
    existing_quests: &[QuestHistoryBrief],
) -> Option<GeneratedCommissionSpec> {
    let target_floor = floor_number.saturating_add(1);
    if existing_quests
        .iter()
        .any(|q| q.target_floor == target_floor)
    {
        return None;
    }
    let spec = match target_floor % 5 {
        2 => GeneratedCommissionSpec {
            archetype: "retrieve_memento".to_string(),
            title: format!("The Silver Compass of Floor {target_floor}"),
            patron_name: "Archivist Halen".to_string(),
            story: format!(
                "Archivist Halen reviewed old survey logs matching {floor_title} and believes a vanished expedition's silver compass still lies one level deeper on Floor {target_floor}."
            ),
            target_label: "Tarnished Wayfinder Compass".to_string(),
            target_description: "A dented silver compass etched with a Guild scout's initials."
                .to_string(),
            location_label: "Weathered Scout's Satchel".to_string(),
            location_inspect: "A torn canvas satchel wedged beside the masonry.".to_string(),
            discovery_note:
                "Inside the folded flap rests a tarnished silver compass wrapped in oilcloth."
                    .to_string(),
            lore_fact_id: format!("compass_of_floor_{target_floor}"),
            lore_topics: vec![
                "Archivist Halen".to_string(),
                "Wayfinder Compass".to_string(),
            ],
            lore_statement: format!(
                "An earlier Guild expedition reached Floor {target_floor} before losing its silver wayfinder compass in the deep passages."
            ),
            ..Default::default()
        },
        3 => GeneratedCommissionSpec {
            archetype: "investigate_site".to_string(),
            title: format!("Echoes Carved on Floor {target_floor}"),
            patron_name: "Scribe Veyra".to_string(),
            story: format!(
                "Scribe Veyra believes the sigils seen in {floor_title} continue as twin survey tablets on Floor {target_floor}, and needs a delver to study both inscriptions."
            ),
            sites: vec![
                QuestSiteDraft {
                    label: "Cracked Boundary Stele".to_string(),
                    inspect_text: "A basalt pillar scored with deep vertical survey marks."
                        .to_string(),
                    clue: "The stele dates this stratum centuries before the surface city was walled."
                        .to_string(),
                },
                QuestSiteDraft {
                    label: "Sunken Waystone Plinth".to_string(),
                    inspect_text: "A half-buried ring of carved brass and pale stone.".to_string(),
                    clue: "Matching runes confirm the Labyrinth's floors were once linked by deliberate seals."
                        .to_string(),
                },
            ],
            lore_fact_id: format!("survey_tablets_floor_{target_floor}"),
            lore_topics: vec!["Scribe Veyra".to_string(), "Boundary Stele".to_string()],
            lore_statement: format!(
                "Ancient survey tablets on Floor {target_floor} prove the Labyrinth's strata were intentionally sealed centuries before the Guild was founded."
            ),
            arc_id: "shifting_seal_archive".to_string(),
            arc_title: "The Shifting Seal".to_string(),
            ..Default::default()
        },
        4 => {
            let prior_seal = existing_quests
                .iter()
                .rev()
                .find(|q| {
                    q.status == "completed" && q.arc_id.as_deref() == Some("shifting_seal_archive")
                })
                .map(|q| q.quest_id.clone())
                .unwrap_or_default();
            let continues_seal = !prior_seal.is_empty();
            GeneratedCommissionSpec {
                archetype: "deliver_parcel".to_string(),
                title: format!("Sealed Dispatch for Floor {target_floor}"),
                patron_name: if continues_seal {
                    "Scribe Veyra".to_string()
                } else {
                    "Quartermaster Corin".to_string()
                },
                story: if continues_seal {
                    format!(
                        "Following the seal inscriptions uncovered earlier, Scout Talia on Floor {target_floor} has a wax-sealed rubbing tube that needs to be picked up and carried back to the Guild Hall."
                    )
                } else {
                    format!(
                        "Scout Talia has been charting {floor_title} and needs a wax-sealed survey dispatch picked up on Floor {target_floor} and carried safely back to the Guild Hall."
                    )
                },
                parcel_label: "Wax-Sealed Survey Dispatch".to_string(),
                parcel_description: "A cushioned brass tube sealed with scout wax.".to_string(),
                recipient_name: "Scout Talia".to_string(),
                recipient_role_hint: format!("a Guild scout mapping Floor {target_floor}"),
                delivery_note:
                    "Scout Talia presses the wax-sealed brass tube into your hands with quiet relief."
                        .to_string(),
                lore_fact_id: format!("cipher_lens_floor_{target_floor}"),
                lore_topics: vec!["Scout Talia".to_string(), "cipher lens".to_string()],
                lore_statement: format!(
                    "Guild scouts use brass cipher lenses on Floor {target_floor} to read hidden seal markings and shifting passageways."
                ),
                arc_id: if continues_seal {
                    "shifting_seal_archive".to_string()
                } else {
                    String::new()
                },
                arc_title: if continues_seal {
                    "The Shifting Seal".to_string()
                } else {
                    String::new()
                },
                follows_quest_id: prior_seal,
                ..Default::default()
            }
        }
        0 => GeneratedCommissionSpec {
            archetype: "avenge_foe".to_string(),
            title: format!("Hunt the Stalker of Floor {target_floor}"),
            patron_name: "Retired Delver Garrick".to_string(),
            story: format!(
                "After hearing reports from {floor_title}, Garrick posted a vendetta against a scarred predator prowling Floor {target_floor} that crippled his old squad."
            ),
            target_label: "Scarred Stalker Crest".to_string(),
            target_description:
                "A notched, bone-hard crest claimed from the predator—unmistakable proof for the Guild Hall."
                    .to_string(),
            quarry_name: "Cinder-Scarred Stalker".to_string(),
            quarry_inspect: format!(
                "A towering, battle-scarred predator with jagged notches along its crest, prowling Floor {target_floor}."
            ),
            lore_fact_id: format!("stalker_of_floor_{target_floor}"),
            lore_topics: vec![
                "Garrick".to_string(),
                "Cinder-Scarred Stalker".to_string(),
            ],
            lore_statement: format!(
                "The Cinder-Scarred Stalker that ambushed Guild scouts on Floor {target_floor} was finally hunted down and proven slain."
            ),
            ..Default::default()
        },
        _ => GeneratedCommissionSpec {
            archetype: "gather_monster_drop".to_string(),
            title: format!("Alchemical Extracts from Floor {target_floor}"),
            patron_name: "Maren".to_string(),
            story: format!(
                "Maren needs volatile essences harvested from creatures roaming Floor {target_floor}."
            ),
            target_label: format!("Resonant Floor {target_floor} Gland"),
            target_description: format!(
                "A faintly humming reagent gland recovered from creatures dwelling on Floor {target_floor}."
            ),
            required_count: 2,
            lore_fact_id: format!("extracts_of_floor_{target_floor}"),
            lore_topics: vec!["Maren".to_string(), format!("Floor {target_floor}")],
            lore_statement: format!(
                "Creatures on Floor {target_floor} carry resonant alchemical glands prized for deep-delve wards."
            ),
            ..Default::default()
        },
    };
    Some(spec)
}
