use super::spec::*;
use crate::content::types::{ActorCapability, ActorCombatRole};
use crate::engine::dungeon::ActorProfileBrief;
use crate::engine::dungeon::fallback::fallback_floor_spec;
use crate::engine::dungeon::skeleton::build_floor_skeleton;
use crate::engine::dungeon::{WorldFactKind, WorldFactUpdate, WorldFactVisibility};
use crate::engine::test_fixtures::minimal_dungeon_fallback_theme;

#[test]
fn parse_floor_spec_accepts_fenced_json_and_rejects_blank_title() {
    let skel = build_floor_skeleton(1, 7);
    let req = DungeonFloorRequest::from_skeleton(&skel, 1, "en", "Test", Vec::new())
        .with_fallback_content(vec![minimal_dungeon_fallback_theme()], None);
    let fallback = fallback_floor_spec(&req).expect("fallback spec");
    let fenced = format!(
        "```json\n{}\n```",
        serde_json::to_string_pretty(&fallback).unwrap()
    );
    let parsed = parse_floor_spec(&fenced).expect("parse fenced json");
    assert_eq!(parsed.title, fallback.title);
    assert_eq!(parsed.rooms.len(), skel.rooms.len());
    assert!(parsed.chronicle_delta.is_some());
    assert!(parse_floor_spec(r#"{"title":"","biome":"cave"}"#).is_err());
}

#[test]
fn floor_prompt_preserves_existing_facts_and_requests_interaction_driven_lore() {
    let skel = build_floor_skeleton(2, 9);
    let mut req = DungeonFloorRequest::from_skeleton(&skel, 2, "en", "Test", Vec::new());
    req.chronicle.record_fact(
        1,
        WorldFactUpdate {
            id: "moon_moth".to_string(),
            topics: vec!["Moon Moth".to_string()],
            statement: "Moon moths carry memories in their silver wing scales.".to_string(),
            kind: WorldFactKind::Species,
            visibility: WorldFactVisibility::Public,
        },
    );
    let prompt = build_dungeon_floor_prompt(&req);
    assert!(prompt.contains("Moon moths carry memories"));
    assert!(prompt.contains("\"fact_updates\""));
    assert!(prompt.contains("Add at most 2 fact_updates"));
    assert!(prompt.contains("Never publish private conversation details"));
}

#[test]
fn floor_prompt_limits_monsters_to_pack_authored_profiles() {
    let skel = build_floor_skeleton(1, 7);
    let req = DungeonFloorRequest::from_skeleton(&skel, 1, "en", "Test", Vec::new())
        .with_actor_profiles(vec![ActorProfileBrief {
            id: "glass_sentinel".to_string(),
            description: "A defensive crystalline combatant.".to_string(),
            combat_role: Some(ActorCombatRole::Brute),
            capabilities: vec![ActorCapability::DungeonCombatant],
        }]);

    let prompt = build_dungeon_floor_prompt(&req);

    assert!(prompt.contains("glass_sentinel (brute)"));
    assert!(prompt.contains("\"profile_id\": \"...\""));
    assert!(prompt.contains("\"economic_drop\""));
    assert!(prompt.contains("\"merchant_stock\""));
    assert!(prompt.contains("engine determines stats, prices, drop rates, and stable ids"));
    assert!(!prompt.contains("skirmisher|brute|caster|healer"));
}
