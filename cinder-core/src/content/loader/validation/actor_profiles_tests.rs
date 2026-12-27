use super::super::validate;
use crate::content::types::{ActorProfileDefinition, LevelScaledValue};
use crate::engine::test_fixtures::minimal_test_pack;

#[test]
fn validation_rejects_unknown_profiles_and_invalid_scaling() {
    let mut pack = minimal_test_pack();
    pack.actors[0].profiles.push("missing".to_string());
    pack.actor_profiles.push(ActorProfileDefinition {
        id: "broken".to_string(),
        skills: vec![Default::default()],
        combat: Some(crate::content::types::ActorCombatProfileDefinition {
            health: LevelScaledValue {
                divisor: 0,
                ..Default::default()
            },
            ..Default::default()
        }),
        ..Default::default()
    });

    let rendered = validate(&pack).expect_err("profile is invalid").to_string();
    assert!(rendered.contains("unknown profile 'missing'"), "{rendered}");
    assert!(
        rendered.contains("must declare exactly one of skill_id or skill_capability"),
        "{rendered}"
    );
    assert!(
        rendered.contains("combat health divisor must be greater than zero"),
        "{rendered}"
    );
}
