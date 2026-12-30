//! Quest Designer JSON specifications, multi-floor obligations, and offline
//! fallback commission generation.

use super::materialize::humanize_label;
use super::quests::{
    GatherSource, GeneratedQuest, QuestLorePayoff, QuestObjective, QuestReward, QuestStatus,
    quest_kind_str,
};
use crate::content::types::{ContentPack, ItemKind};
use serde::{Deserialize, Serialize};

/// Compact obligation describing one `Posted` or `Active` commission targeting
/// the floor currently being designed, passed to Design Desk Stages 2 and 3.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct QuestObligation {
    pub quest_id: String,
    pub title: String,
    pub patron_name: String,
    pub archetype: String,
    pub story: String,
    pub target_name: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub target_detail: String,
    #[serde(default)]
    pub count: u32,
}

/// Compact summary of an already-existing quest so Stage 4 `QuestDesigner`
/// varies patrons, archetypes, and hooks across floors.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct QuestHistoryBrief {
    pub title: String,
    pub patron_name: String,
    pub archetype: String,
    pub target_floor: u32,
    pub status: String,
}

/// Optional biome-matched flavor returned by Stage 2b (`EncounterDesigner`) for
/// an `AvengeFoe` quarry obligation on the current floor.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct GeneratedQuarryFlavor {
    pub quest_id: String,
    #[serde(default)]
    pub inspect_text: String,
    #[serde(default)]
    pub profile_id: String,
    #[serde(default)]
    pub weakness: String,
    #[serde(default)]
    pub resistance: Option<String>,
}

/// Story-focused JSON spec emitted by Stage 4 (`QuestDesigner`) for a new
/// commission targeting the next uncharted floor (`F + 1`).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct GeneratedCommissionSpec {
    pub archetype: String,
    pub title: String,
    pub patron_name: String,
    pub story: String,
    pub target_label: String,
    #[serde(default)]
    pub target_description: String,
    #[serde(default)]
    pub location_label: String,
    #[serde(default)]
    pub location_inspect: String,
    #[serde(default)]
    pub discovery_note: String,
    #[serde(default)]
    pub quarry_name: String,
    #[serde(default)]
    pub quarry_inspect: String,
    #[serde(default)]
    pub required_count: u32,
    #[serde(default)]
    pub lore_fact_id: String,
    #[serde(default)]
    pub lore_topics: Vec<String>,
    #[serde(default)]
    pub lore_statement: String,
}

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
    }
}

pub fn build_quest_history_digest(quests: &[GeneratedQuest]) -> Vec<QuestHistoryBrief> {
    quests
        .iter()
        .map(|q| QuestHistoryBrief {
            title: q.title.clone(),
            patron_name: q.patron_name.clone(),
            archetype: quest_kind_str(q).to_string(),
            target_floor: q.target_floor,
            status: q.status.as_str().to_string(),
        })
        .collect()
}

/// Converts a Stage 4 `GeneratedCommissionSpec` into a concrete `GeneratedQuest`
/// with engine-computed IDs and floor-scaled rewards.
pub fn commission_from_spec(
    spec: &GeneratedCommissionSpec,
    target_floor: u32,
    content: &ContentPack,
) -> Option<GeneratedQuest> {
    let title = spec.title.trim();
    let patron_name = spec.patron_name.trim();
    let story = spec.story.trim();
    if title.is_empty() || patron_name.is_empty() || story.is_empty() {
        return None;
    }
    let slug = slugify(title);
    if slug.is_empty() {
        return None;
    }
    let quest_id = format!("quest_f{target_floor}_{slug}");
    let objective = build_objective_from_spec(&quest_id, spec, target_floor)?;
    let reward = compute_floor_reward(target_floor, &objective, content);
    let lore = (!spec.lore_statement.trim().is_empty()).then(|| QuestLorePayoff {
        fact_id: if spec.lore_fact_id.trim().is_empty() {
            format!("lore_{quest_id}")
        } else {
            slugify(&spec.lore_fact_id)
        },
        topics: if spec.lore_topics.is_empty() {
            vec![patron_name.to_string(), title.to_string()]
        } else {
            spec.lore_topics.clone()
        },
        statement: spec.lore_statement.trim().to_string(),
    });

    Some(GeneratedQuest {
        id: quest_id,
        title: title.to_string(),
        patron_name: patron_name.to_string(),
        story: story.to_string(),
        target_floor: target_floor.max(1),
        status: QuestStatus::Posted,
        objective,
        reward,
        lore,
    })
}

fn build_objective_from_spec(
    quest_id: &str,
    spec: &GeneratedCommissionSpec,
    target_floor: u32,
) -> Option<QuestObjective> {
    let item_label = humanize_label(&spec.target_label, "Labyrinth Relic");
    let item_desc = non_empty(
        &spec.target_description,
        &format!("Evidence sought on Floor {target_floor}."),
    );
    let archetype = spec.archetype.trim().to_ascii_lowercase();
    match archetype.as_str() {
        "retrieve_memento" | "memento" => Some(QuestObjective::RetrieveMemento {
            item_id: format!("item_{quest_id}"),
            item_label: item_label.clone(),
            item_description: item_desc,
            cache_label: humanize_label(&spec.location_label, "Fallen Delver's Pack"),
            cache_inspect: non_empty(
                &spec.location_inspect,
                "A weathered leather pack wedged beside the cold stone, half-buried in dust.",
            ),
            discovery_note: spec.discovery_note.trim().to_string(),
        }),
        "avenge_foe" | "vendetta" => {
            let quarry_name = humanize_label(&spec.quarry_name, "Labyrinth Predator");
            let quarry_inspect = non_empty(
                &spec.quarry_inspect,
                &format!("A scarred, ferocious {quarry_name} stalking Floor {target_floor}."),
            );
            Some(QuestObjective::AvengeFoe {
                quarry_actor_id: format!("quest_quarry_{quest_id}"),
                quarry_name,
                quarry_inspect,
                trophy_item_id: format!("trophy_{quest_id}"),
                trophy_label: item_label,
                trophy_description: item_desc,
            })
        }
        "gather_monster_drop" => Some(QuestObjective::GatherItems {
            item_id: format!("item_{quest_id}"),
            item_label,
            item_description: item_desc,
            required_count: spec.required_count.clamp(2, 3),
            source: GatherSource::MonsterDrop,
        }),
        "gather_flora" | "gathering" => Some(QuestObjective::GatherItems {
            item_id: format!("item_{quest_id}"),
            item_label: item_label.clone(),
            item_description: item_desc.clone(),
            required_count: spec.required_count.clamp(2, 3),
            source: GatherSource::Flora {
                feature_label: humanize_label(&spec.location_label, &item_label),
                feature_inspect: non_empty(&spec.location_inspect, &item_desc),
            },
        }),
        _ => None,
    }
}

fn compute_floor_reward(
    target_floor: u32,
    objective: &QuestObjective,
    content: &ContentPack,
) -> QuestReward {
    let f = target_floor.max(1) as i32;
    let bonus = match objective {
        QuestObjective::AvengeFoe { .. } => 20,
        QuestObjective::RetrieveMemento { .. } => 10,
        QuestObjective::GatherItems { .. } => 0,
    };
    let gold = 35 + f * 20 + bonus;
    let xp = 25 + target_floor.max(1) * 18 + (bonus as u32);
    let reward_item_id = pick_supply_reward_item(content, target_floor);
    QuestReward {
        gold,
        xp,
        reward_item_id,
    }
}

fn pick_supply_reward_item(content: &ContentPack, target_floor: u32) -> Option<String> {
    let potions: Vec<&str> = content
        .items
        .iter()
        .filter(|item| item.kind == ItemKind::Potion && !item.tags.iter().any(|t| t == "generated"))
        .map(|item| item.id.as_str())
        .collect();
    if potions.is_empty() {
        return None;
    }
    Some(potions[(target_floor as usize) % potions.len()].to_string())
}

/// Deterministic offline fallback commission targeting `floor_number + 1`,
/// rotating through Memento, AvengeFoe, and Gathering archetypes.
pub fn fallback_commission_for_next_floor(
    floor_number: u32,
    floor_title: &str,
    npc_name: &str,
    existing_quests: &[QuestHistoryBrief],
) -> Option<GeneratedCommissionSpec> {
    let target_floor = floor_number.saturating_add(1);
    if existing_quests
        .iter()
        .any(|q| q.target_floor == target_floor)
    {
        return None;
    }
    let patron = if npc_name.trim().is_empty() {
        "Guild Chronicler Orla".to_string()
    } else {
        npc_name.trim().to_string()
    };
    let spec = match target_floor % 3 {
        2 => GeneratedCommissionSpec {
            archetype: "retrieve_memento".to_string(),
            title: format!("The Silver Compass of Floor {target_floor}"),
            patron_name: patron.clone(),
            story: format!(
                "{patron} learned from scouts returning through {floor_title} that an old comrade's compass was left behind one level deeper on Floor {target_floor}."
            ),
            target_label: "Tarnished Wayfinder Compass".to_string(),
            target_description:
                "A dented silver compass etched with a Guild scout's initials. Its needle still trembles toward the surface."
                    .to_string(),
            location_label: "Weathered Scout's Satchel".to_string(),
            location_inspect:
                "A torn canvas satchel wedged beside the masonry, its brass clasp dulled by subterranean damp."
                    .to_string(),
            discovery_note:
                "Inside the folded flap rests a tarnished silver compass wrapped carefully in oilcloth."
                    .to_string(),
            lore_fact_id: format!("compass_of_floor_{target_floor}"),
            lore_topics: vec![patron, "Wayfinder Compass".to_string()],
            lore_statement: format!(
                "An earlier Guild expedition reached Floor {target_floor} before losing its silver wayfinder compass in the deep passages."
            ),
            ..Default::default()
        },
        0 => GeneratedCommissionSpec {
            archetype: "avenge_foe".to_string(),
            title: format!("Hunt the Stalker of Floor {target_floor}"),
            patron_name: patron.clone(),
            story: format!(
                "After hearing reports from {floor_title}, {patron} posted a vendetta against a scarred predator prowling Floor {target_floor} that ambushed a retreating Guild scout."
            ),
            target_label: "Scarred Stalker Crest".to_string(),
            target_description:
                "A notched, bone-hard crest claimed from the predator that haunted Floor 3—unmistakable proof for the Guild Hall."
                    .to_string(),
            quarry_name: format!("Cinder-Scarred Stalker"),
            quarry_inspect: format!(
                "A towering, battle-scarred predator with jagged notches along its crest, prowling Floor {target_floor} for lone delvers."
            ),
            lore_fact_id: format!("stalker_of_floor_{target_floor}"),
            lore_topics: vec![patron, "Cinder-Scarred Stalker".to_string()],
            lore_statement: format!(
                "The Cinder-Scarred Stalker that ambushed Guild scouts on Floor {target_floor} was finally hunted down and proven slain."
            ),
            ..Default::default()
        },
        _ => GeneratedCommissionSpec {
            archetype: "gather_monster_drop".to_string(),
            title: format!("Alchemical Extracts from Floor {target_floor}"),
            patron_name: patron.clone(),
            story: format!(
                "Inspired by strange residue noted in {floor_title}, {patron} commissioned a fresh set of volatile essences harvested from the beasts of Floor {target_floor}."
            ),
            target_label: format!("Resonant Floor {target_floor} Gland"),
            target_description: format!(
                "A faintly humming reagent gland recovered from creatures dwelling on Floor {target_floor}."
            ),
            required_count: 2,
            lore_fact_id: format!("extracts_of_floor_{target_floor}"),
            lore_topics: vec![patron, format!("Floor {target_floor}")],
            lore_statement: format!(
                "Creatures on Floor {target_floor} carry resonant alchemical glands sought by surface brewers for deep-delve wards."
            ),
            ..Default::default()
        },
    };
    Some(spec)
}

fn non_empty(value: &str, fallback: &str) -> String {
    let trimmed = value.trim();
    if trimmed.is_empty() {
        fallback.to_string()
    } else {
        trimmed.to_string()
    }
}

fn slugify(raw: &str) -> String {
    let mut out = String::new();
    let mut prev_underscore = false;
    for ch in raw.trim().to_ascii_lowercase().chars() {
        if ch.is_ascii_alphanumeric() {
            out.push(ch);
            prev_underscore = false;
        } else if !prev_underscore && !out.is_empty() {
            out.push('_');
            prev_underscore = true;
        }
        if out.len() >= 32 {
            break;
        }
    }
    out.trim_matches('_').to_string()
}
