use super::*;

#[test]
fn cast_helpers_evaluate_scaling_cost_power_and_target_mode() {
    let skill = SkillDefinition {
        id: "flame_edge".to_string(),
        label: "Flame Edge".to_string(),
        target: Some(SkillTargetMode::SingleEnemy),
        scaling: Some(SkillScalingDefinition {
            parameters: BTreeMap::from([
                (
                    "power".to_string(),
                    SkillParameterScaling {
                        base: 5,
                        growth_per_level: 3,
                        ..Default::default()
                    },
                ),
                (
                    "mp_cost".to_string(),
                    SkillParameterScaling {
                        base: 4,
                        growth_per_level: 1,
                        ..Default::default()
                    },
                ),
            ]),
            ..Default::default()
        }),
        cast: Some(SkillCastDefinition {
            cost_stat: "mp".to_string(),
            cost: 3,
            cost_param: Some("mp_cost".to_string()),
            base_power: 2,
            damage_param: Some("power".to_string()),
            ..Default::default()
        }),
        ..Default::default()
    };

    assert!(skill.is_castable());
    assert!(!skill.cast_is_self_target());
    assert!(!skill.cast_is_ally_heal());
    assert_eq!(skill.cast_cost(1), 4);
    assert_eq!(skill.cast_cost(3), 6);
    assert_eq!(skill.cast_power(1, Some("power")), 7);
    assert_eq!(skill.cast_power(3, Some("power")), 13);

    let ally_heal = SkillDefinition {
        id: "sanctuary_mend".to_string(),
        label: "Sanctuary Mend".to_string(),
        kind: Some(SkillKind::Heal),
        target: Some(SkillTargetMode::LowestHealthAlly),
        cast: Some(SkillCastDefinition {
            cost_stat: "mp".to_string(),
            cost: 5,
            heal_param: Some("heal".to_string()),
            ..Default::default()
        }),
        ..Default::default()
    };
    assert!(ally_heal.cast_is_ally_heal());
    assert!(!ally_heal.cast_is_self_target());
}
