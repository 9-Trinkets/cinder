//! Quest Designer specifications and deterministic commission construction.

use super::item_blueprints::GeneratedItemTemplate;
use super::materialize::humanize_label;
use super::materialize_items::equipment_template_slot;
use super::quests::{
    GatherSource, GeneratedQuest, QuestLorePayoff, QuestObjective, QuestReward, QuestSiteSpec,
    QuestStatus, bounty_trophy_label,
};
use super::quests_delivery::{build_delivery_objective, normalized_name};
use crate::content::types::{ContentPack, ItemKind};
use serde::{Deserialize, Deserializer, Serialize};

pub(super) fn deserialize_null_default<'de, D, T>(deserializer: D) -> Result<T, D::Error>
where
    T: Default + Deserialize<'de>,
    D: Deserializer<'de>,
{
    Ok(Option::<T>::deserialize(deserializer)?.unwrap_or_default())
}

/// Compact obligation describing one `Posted` or `Active` commission targeting
/// the floor currently being designed, passed to Design Desk Stages 1–3.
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

/// Compact summary of an already-existing quest so Stage 1 `LeadDesigner` and
/// Stage 4 `QuestDesigner` vary patrons, archetypes, and hooks across floors.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct QuestHistoryBrief {
    #[serde(default)]
    pub quest_id: String,
    pub title: String,
    pub patron_name: String,
    #[serde(default)]
    pub story: String,
    pub archetype: String,
    pub target_floor: u32,
    pub status: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub arc_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub arc_title: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub chain_step: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lore_statement: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub completion_outcome: Option<String>,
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

/// One lore/investigation site drafted by Stage 4 (`QuestDesigner`).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct QuestSiteDraft {
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub label: String,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub inspect_text: String,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub clue: String,
}

/// Story-focused JSON spec emitted by Stage 4 (`QuestDesigner`) for a new
/// commission targeting the floor.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct GeneratedCommissionSpec {
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub archetype: String,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub title: String,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub patron_name: String,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub story: String,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub target_label: String,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub target_description: String,
    #[serde(default)]
    pub memento_equipment: Option<GeneratedItemTemplate>,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub parcel_label: String,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub parcel_description: String,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub delivery_destination_actor_id: String,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub location_label: String,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub location_inspect: String,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub discovery_note: String,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub quarry_name: String,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub quarry_inspect: String,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub sites: Vec<QuestSiteDraft>,
    #[serde(
        default,
        alias = "sender_name",
        deserialize_with = "deserialize_null_default"
    )]
    pub recipient_name: String,
    #[serde(
        default,
        alias = "sender_role_hint",
        deserialize_with = "deserialize_null_default"
    )]
    pub recipient_role_hint: String,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub delivery_note: String,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub required_count: u32,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub lore_fact_id: String,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub lore_topics: Vec<String>,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub lore_statement: String,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub arc_id: String,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub arc_title: String,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub follows_quest_id: String,
}

pub use super::quests_fallback::{
    build_quest_history_digest, build_quest_obligations, fallback_commission_for_next_floor,
};

/// Converts a Stage 4 `GeneratedCommissionSpec` into a concrete `GeneratedQuest`
/// with engine-computed IDs, chain metadata, and floor-scaled rewards.
pub fn commission_from_spec(
    spec: &GeneratedCommissionSpec,
    target_floor: u32,
    content: &ContentPack,
) -> Option<GeneratedQuest> {
    commission_from_spec_with_history(spec, target_floor, content, &[])
}

/// Converts a Stage 4 `GeneratedCommissionSpec` into a concrete `GeneratedQuest`,
/// resolving optional `follows_quest_id` / `arc_id` continuity against existing quests.
pub fn commission_from_spec_with_history(
    spec: &GeneratedCommissionSpec,
    target_floor: u32,
    content: &ContentPack,
    existing_quests: &[GeneratedQuest],
) -> Option<GeneratedQuest> {
    let title = spec.title.trim();
    let patron_name = {
        let trimmed = spec.patron_name.trim();
        if trimmed.is_empty() {
            "The Guild"
        } else {
            trimmed
        }
    };
    let story = spec.story.trim();
    if title.is_empty() || story.is_empty() {
        return None;
    }
    let raw_slug = slugify(title);
    let slug = if raw_slug.is_empty() {
        format!("commission_{}", existing_quests.len() + 1)
    } else {
        raw_slug
    };
    let quest_id = format!("quest_f{target_floor}_{slug}");
    let objective = build_objective_from_spec(&quest_id, spec, target_floor, content)?;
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
    let (arc_id, arc_title, follows_quest_id, chain_step) =
        resolve_chain_metadata(spec, existing_quests);
    if repeats_recovered_memento(
        &objective,
        existing_quests,
        follows_quest_id.as_deref(),
        arc_id.as_deref(),
    ) {
        return None;
    }

    Some(GeneratedQuest {
        id: quest_id,
        title: title.to_string(),
        patron_name: patron_name.to_string(),
        patron_actor_id: None,
        story: story.to_string(),
        target_floor: target_floor.max(1),
        status: QuestStatus::Posted,
        objective,
        reward,
        lore,
        arc_id,
        arc_title,
        follows_quest_id,
        chain_step,
    })
}

fn repeats_recovered_memento(
    objective: &QuestObjective,
    quests: &[GeneratedQuest],
    parent: Option<&str>,
    arc: Option<&str>,
) -> bool {
    let QuestObjective::RetrieveMemento { item_label, .. } = objective else {
        return false;
    };
    let label = normalized_name(item_label);
    quests.iter().any(|quest| {
        quest.status == QuestStatus::Completed
            && (parent == Some(quest.id.as_str()) || arc.is_some_and(|arc| quest.arc_id.as_deref() == Some(arc)))
            && matches!(&quest.objective, QuestObjective::RetrieveMemento { item_label, .. } if label == normalized_name(item_label))
    })
}

fn resolve_chain_metadata(
    spec: &GeneratedCommissionSpec,
    existing_quests: &[GeneratedQuest],
) -> (Option<String>, Option<String>, Option<String>, Option<u32>) {
    let raw_follows = spec.follows_quest_id.trim();
    let followed = (!raw_follows.is_empty())
        .then(|| {
            existing_quests
                .iter()
                .find(|q| q.id == raw_follows && q.status == QuestStatus::Completed)
        })
        .flatten();
    // If the model tried to follow an uncompleted or nonexistent quest, treat
    // this commission as standalone instead of stamping a mismatched Part 2.
    if !raw_follows.is_empty() && followed.is_none() {
        return (None, None, None, None);
    }
    let raw_arc_title = spec.arc_title.trim();
    let raw_arc_id = spec.arc_id.trim();

    let arc_title = if let Some(prev) = followed {
        prev.arc_title
            .clone()
            .or_else(|| (!raw_arc_title.is_empty()).then(|| raw_arc_title.to_string()))
            .or_else(|| Some(prev.title.clone()))
    } else if !raw_arc_title.is_empty() {
        Some(raw_arc_title.to_string())
    } else {
        None
    };
    let arc_id = if let Some(prev) = followed {
        prev.arc_id
            .clone()
            .or_else(|| (!raw_arc_id.is_empty()).then(|| slugify(raw_arc_id)))
            .or_else(|| arc_title.as_deref().map(slugify))
    } else if !raw_arc_id.is_empty() {
        Some(slugify(raw_arc_id))
    } else {
        arc_title.as_deref().map(slugify)
    }
    .filter(|id| !id.is_empty());

    let follows_quest_id = followed.map(|q| q.id.clone());
    let chain_step = if let Some(prev) = followed {
        Some(prev.chain_step.unwrap_or(1).saturating_add(1))
    } else if let Some(aid) = arc_id.as_deref() {
        let prior_completed_in_arc = existing_quests
            .iter()
            .filter(|q| q.status == QuestStatus::Completed && q.arc_id.as_deref() == Some(aid))
            .map(|q| q.chain_step.unwrap_or(1))
            .max()
            .unwrap_or(0);
        Some(prior_completed_in_arc.saturating_add(1))
    } else {
        None
    };

    (arc_id, arc_title, follows_quest_id, chain_step)
}

fn build_objective_from_spec(
    quest_id: &str,
    spec: &GeneratedCommissionSpec,
    target_floor: u32,
    content: &ContentPack,
) -> Option<QuestObjective> {
    let item_label = humanize_label(&spec.target_label, "Labyrinth Relic");
    let item_desc = non_empty(
        &spec.target_description,
        &format!("Evidence sought on Floor {target_floor}."),
    );
    match spec.archetype.trim().to_ascii_lowercase().as_str() {
        "retrieve_memento" | "memento" => Some(QuestObjective::RetrieveMemento {
            item_id: format!("item_{quest_id}"),
            item_label,
            item_description: item_desc,
            cache_label: humanize_label(&spec.location_label, "Fallen Delver's Pack"),
            cache_inspect: non_empty(
                &spec.location_inspect,
                "A weathered leather pack wedged beside the cold stone, half-buried in dust.",
            ),
            discovery_note: spec.discovery_note.trim().to_string(),
            equipment_template: spec.memento_equipment.filter(|template| {
                equipment_template_slot(*template)
                    .is_some_and(|slot| content.settings.equipment_slots.contains(slot))
            }),
        }),
        "avenge_foe" | "vendetta" => {
            let quarry_name = humanize_label(&spec.quarry_name, "Labyrinth Predator");
            let quarry_inspect = non_empty(
                &spec.quarry_inspect,
                &format!("A scarred, ferocious {quarry_name} stalking Floor {target_floor}."),
            );
            Some(QuestObjective::AvengeFoe {
                quarry_actor_id: format!("quest_quarry_{quest_id}"),
                trophy_label: bounty_trophy_label(&quarry_name, &spec.target_label),
                quarry_name,
                quarry_inspect,
                trophy_item_id: format!("trophy_{quest_id}"),
                trophy_description: item_desc,
            })
        }
        "investigate_site" | "investigation" => {
            Some(build_investigation_objective(quest_id, spec, target_floor))
        }
        "deliver_parcel" | "delivery" => {
            build_delivery_objective(quest_id, spec, target_floor, content)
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

fn build_investigation_objective(
    quest_id: &str,
    spec: &GeneratedCommissionSpec,
    target_floor: u32,
) -> QuestObjective {
    let mut sites: Vec<QuestSiteSpec> = spec
        .sites
        .iter()
        .take(3)
        .enumerate()
        .filter(|(_, draft)| !draft.label.trim().is_empty())
        .map(|(idx, draft)| QuestSiteSpec {
            id: format!("quest_site_{quest_id}_{}", idx + 1),
            label: humanize_label(&draft.label, "Carved Marker"),
            inspect_text: non_empty(
                &draft.inspect_text,
                "Weathered carvings etched deep into the chamber stonework.",
            ),
            clue: non_empty(
                &draft.clue,
                &format!("You trace the faded Floor {target_floor} markings into your notes."),
            ),
        })
        .collect();
    if sites.is_empty() {
        let base = humanize_label(&spec.location_label, "Ancient Waystone Inscription");
        sites.push(QuestSiteSpec {
            id: format!("quest_site_{quest_id}_1"),
            label: format!("Northern {base}"),
            inspect_text: non_empty(
                &spec.location_inspect,
                "Weathered glyphs cut into the damp stone.",
            ),
            clue: non_empty(
                &spec.discovery_note,
                &format!("The markings record an older name for Floor {target_floor}."),
            ),
        });
        sites.push(QuestSiteSpec {
            id: format!("quest_site_{quest_id}_2"),
            label: format!("Southern {base}"),
            inspect_text: "A second cluster of matching runes half-hidden by mineral crust."
                .to_string(),
            clue: format!(
                "Comparing the two Floor {target_floor} inscriptions completes the cipher."
            ),
        });
    }
    QuestObjective::InvestigateSite {
        sites,
        studied_site_ids: Vec::new(),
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
        QuestObjective::RetrieveMemento { .. } | QuestObjective::InvestigateSite { .. } => 10,
        QuestObjective::DeliverParcel { .. } | QuestObjective::GatherItems { .. } => 0,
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
