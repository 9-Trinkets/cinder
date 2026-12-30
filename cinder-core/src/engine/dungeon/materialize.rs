use super::materialize_actors::{FloorActorItemIds, build_floor_actors};
use super::materialize_items::build_floor_items;
use super::materialize_rooms::build_floor_rooms;
use super::materialize_tactics::apply_tactical_plan;
use super::skeleton::{FloorRoomRole, FloorSkeleton};
use super::spec::GeneratedFloorSpec;
use super::tactics::{floor_threat_budget, resolve_tactical_plan};
use super::telemetry::PlayerTacticalProfile;
use super::types::GeneratedFloor;
use crate::content::types::{Condition, ContentPack, MapDefinition, MapRoomDefinition};

pub(super) struct FloorIds {
    pub(super) floor_number: u32,
    pub(super) key_item_id: String,
    pub(super) treasure_item_id: String,
    pub(super) relic_item_id: String,
    pub(super) guardian_actor_id: String,
    pub(super) player_actor_id: String,
    pub(super) health_stat_id: String,
    pub(super) has_mp: bool,
}

/// Materializes a deterministic `FloorSkeleton` + AI GM `GeneratedFloorSpec`
/// into a native `GeneratedFloor` with balanced floor-scaled stats and loot.
pub fn materialize_floor(
    skeleton: &FloorSkeleton,
    spec: &GeneratedFloorSpec,
    content: &ContentPack,
) -> GeneratedFloor {
    let budget = floor_threat_budget(skeleton.floor_number, None);
    materialize_floor_with_context(skeleton, spec, content, None, budget)
}

/// Materializes a floor using adaptive player tactical telemetry and threat
/// budget constraints so the AI GM's composed tactical doctrine compiles into
/// native Cinder parties, movement orders, hazards, waves, hooks, and boss phases.
pub fn materialize_floor_with_context(
    skeleton: &FloorSkeleton,
    spec: &GeneratedFloorSpec,
    content: &ContentPack,
    profile: Option<&PlayerTacticalProfile>,
    budget_cap: u32,
) -> GeneratedFloor {
    let f = skeleton.floor_number;
    let ids = FloorIds {
        floor_number: f,
        key_item_id: format!("floor_{f}_vault_key"),
        treasure_item_id: format!("floor_{f}_vault_treasure"),
        relic_item_id: format!("floor_{f}_guardian_relic"),
        guardian_actor_id: format!("floor_{f}_guardian"),
        player_actor_id: content.settings.combat.player_actor_id.clone(),
        health_stat_id: content.settings.combat.health_stat_id.clone(),
        has_mp: content.stats.actor.contains_key("mp"),
    };

    let plan = resolve_tactical_plan(f, spec.tactical_plan.as_ref(), profile, budget_cap);
    let unlocked_damage_kinds: &[String] = profile
        .map(|p| p.unlocked_damage_kinds.as_slice())
        .unwrap_or(&[]);

    let materialized_items = build_floor_items(&ids, spec, content);
    let mut items = materialized_items.items;
    let mut hooks = materialized_items.hooks;
    let (mut actors, respawnable_actor_ids) = build_floor_actors(
        skeleton,
        spec,
        &ids,
        &plan,
        unlocked_damage_kinds,
        FloorActorItemIds {
            monster_drops: &materialized_items.monster_drop_ids,
            merchant_stock: &materialized_items.merchant_stock_ids,
            choice_rewards: &materialized_items.choice_reward_ids,
        },
        content,
    );
    let (mut rooms, spring_feature_keys) = build_floor_rooms(skeleton, spec, &ids);
    let tactics = apply_tactical_plan(
        skeleton,
        spec,
        &ids,
        &plan,
        unlocked_damage_kinds,
        content,
        &mut actors,
        &mut rooms,
    );
    actors.extend(tactics.extra_actors);
    items.extend(tactics.extra_items);
    hooks.extend(tactics.hooks);
    for actor in &actors {
        if actor.has_capability(crate::content::types::ActorCapability::Recoverable) {
            let corpse = super::recovery::corpse_item_definition_for_actor(actor);
            if !items.iter().any(|existing| existing.id == corpse.id) {
                items.push(corpse);
            }
        }
    }
    let map = build_floor_map(skeleton, spec, &ids.guardian_actor_id);

    let entrance_room_id = skeleton
        .room_by_role(FloorRoomRole::Entrance)
        .map(|r| r.room_id.clone())
        .unwrap_or_else(|| format!("floor_{f}_entrance"));
    let guardian_room_id = skeleton
        .room_by_role(FloorRoomRole::Guardian)
        .map(|r| r.room_id.clone())
        .unwrap_or_else(|| format!("floor_{f}_guardian"));

    GeneratedFloor {
        floor_number: f,
        title: spec.title.trim().to_string(),
        biome: spec.biome.trim().to_string(),
        summary: spec.summary.trim().to_string(),
        entrance_room_id,
        guardian_room_id,
        guardian_actor_id: Some(ids.guardian_actor_id),
        respawnable_actor_ids,
        spring_feature_keys,
        map,
        rooms,
        actors,
        items,
        doctrine_name: plan.doctrine_name.clone(),
        tactical_motifs: plan.motif_strings(),
        parties: tactics.parties,
        movement_actors: tactics.movement_actors,
        waves: tactics.waves,
        hooks,
    }
}

fn build_floor_map(
    skeleton: &FloorSkeleton,
    spec: &GeneratedFloorSpec,
    guardian_actor_id: &str,
) -> MapDefinition {
    let f = skeleton.floor_number;
    MapDefinition {
        id: format!("floor_{f}"),
        label: format!("Floor {f} — {}", spec.title.trim()),
        floor: Some(format!("F{f}")),
        fog: true,
        reveal_when: vec![Condition::Any(vec![
            Condition::Defeated(guardian_actor_id.to_string()),
            Condition::StoryVar(format!("floor_{f}_map_revealed")),
        ])],
        rooms: skeleton
            .rooms
            .iter()
            .map(|r| MapRoomDefinition {
                room_id: r.room_id.clone(),
                x: f64::from(r.x),
                y: f64::from(r.y),
                has_stairs: Some(matches!(
                    r.role,
                    FloorRoomRole::Entrance | FloorRoomRole::Guardian
                )),
            })
            .collect(),
    }
}

pub(super) fn normalize_element(raw: &str) -> &'static str {
    match raw.trim().to_ascii_lowercase().as_str() {
        "fire" | "flame" => "fire",
        "ice" | "frost" | "cold" => "ice",
        "arcane" | "magic" | "light" | "star" => "arcane",
        _ => "physical",
    }
}

pub(super) fn non_empty(value: &str, fallback: &str) -> String {
    let trimmed = value.trim();
    if trimmed.is_empty() {
        fallback.to_string()
    } else {
        trimmed.to_string()
    }
}

/// Normalizes LLM-generated display labels so accidental `snake_case` ids like
/// `"glacial_mammoth_tooth"` render as `"Glacial Mammoth Tooth"`, while leaving
/// already human-readable labels (including non-Latin text) untouched.
pub(super) fn humanize_label(value: &str, fallback: &str) -> String {
    let trimmed = value.trim();
    if trimmed.is_empty() {
        return fallback.to_string();
    }
    if !trimmed.contains('_') {
        return trimmed.to_string();
    }
    let words: Vec<String> = trimmed
        .split(['_', ' '])
        .filter(|part| !part.is_empty())
        .enumerate()
        .map(|(idx, part)| title_case_word(part, idx == 0))
        .collect();
    if words.is_empty() {
        fallback.to_string()
    } else {
        words.join(" ")
    }
}

fn title_case_word(word: &str, is_first: bool) -> String {
    const MINOR: &[&str] = &["of", "the", "and", "for", "in", "on", "to", "a", "an"];
    let lower = word.to_ascii_lowercase();
    if !is_first && MINOR.contains(&lower.as_str()) {
        return lower;
    }
    word.split('-')
        .map(|segment| {
            let mut chars = segment.chars();
            match chars.next() {
                Some(first) => {
                    let mut out = String::new();
                    out.extend(first.to_uppercase());
                    out.push_str(&chars.as_str().to_ascii_lowercase());
                    out
                }
                None => String::new(),
            }
        })
        .collect::<Vec<_>>()
        .join("-")
}

#[cfg(test)]
mod tests {
    use super::humanize_label;

    #[test]
    fn humanize_label_formats_snake_case_and_preserves_normal_text() {
        assert_eq!(
            humanize_label("glacial_mammoth_tooth", "Fallback"),
            "Glacial Mammoth Tooth"
        );
        assert_eq!(
            humanize_label("horn_of_the_frost-wyrm", "Fallback"),
            "Horn of the Frost-Wyrm"
        );
        assert_eq!(
            humanize_label("Glacial Mammoth Tooth", "Fallback"),
            "Glacial Mammoth Tooth"
        );
        assert_eq!(humanize_label("  ", "Fallback"), "Fallback");
    }
}
