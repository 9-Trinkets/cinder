//! Literary, non-numeric descriptions of combat impact, healing, and actor
//! health condition for immersive narration and inspection.

use crate::content::types::ContentPack;

/// Translates a hit's `damage` relative to the target's `target_max_hp` into a
/// descriptive severity phrase (e.g. `"a solid blow"`, `"a devastating blow"`).
pub fn describe_damage_impact(content: &ContentPack, damage: i32, target_max_hp: i32) -> String {
    let ratio = percent_of(damage.max(0), target_max_hp);
    let (key, fallback) = if ratio >= 45 {
        ("combat.impact.devastating", "a devastating blow")
    } else if ratio >= 28 {
        ("combat.impact.heavy", "a heavy blow")
    } else if ratio >= 14 {
        ("combat.impact.solid", "a solid blow")
    } else if ratio >= 6 {
        ("combat.impact.light", "a glancing blow")
    } else {
        ("combat.impact.scratch", "a grazing strike")
    };
    content
        .render_message(key, &[])
        .unwrap_or_else(|| fallback.to_string())
}

/// Translates an actor's current health (`hp` / `max_hp`) into a descriptive
/// predicate phrase suitable for `"{actor} {condition}."`
/// (e.g. `"looks unscathed"`, `"is visibly wounded"`, `"is barely standing"`).
pub fn describe_health_condition(content: &ContentPack, hp: i32, max_hp: i32) -> String {
    if hp <= 0 {
        return content
            .render_message("combat.health.fallen", &[])
            .unwrap_or_else(|| "lies fallen".to_string());
    }
    let ratio = percent_of(hp, max_hp);
    let (key, fallback) = if ratio >= 90 {
        ("combat.health.unscathed", "looks unscathed")
    } else if ratio >= 70 {
        ("combat.health.healthy", "looks mostly healthy")
    } else if ratio >= 45 {
        ("combat.health.wounded", "is visibly wounded")
    } else if ratio >= 20 {
        ("combat.health.bloodied", "is badly bloodied")
    } else {
        ("combat.health.critical", "is barely standing")
    };
    content
        .render_message(key, &[])
        .unwrap_or_else(|| fallback.to_string())
}

/// Translates a heal's restored amount relative to `target_max_hp` into a
/// descriptive recovery phrase (e.g. `"mending deep wounds"`).
pub fn describe_heal_magnitude(content: &ContentPack, restored: i32, target_max_hp: i32) -> String {
    if restored <= 0 {
        return content
            .render_message("combat.heal.none", &[])
            .unwrap_or_else(|| "leaving you already at full strength".to_string());
    }
    let ratio = percent_of(restored, target_max_hp);
    let (key, fallback) = if ratio >= 45 {
        ("combat.heal.major", "mending deep wounds")
    } else if ratio >= 20 {
        ("combat.heal.moderate", "easing the worst of the pain")
    } else {
        ("combat.heal.minor", "knitting minor wounds")
    };
    content
        .render_message(key, &[])
        .unwrap_or_else(|| fallback.to_string())
}

/// Translates a drained resource amount relative to `target_max` into a
/// descriptive magnitude phrase (e.g. `"a heavy tide"`, `"a steady current"`,
/// `"a faint thread"`).
pub fn describe_drain_magnitude(content: &ContentPack, drained: i32, target_max: i32) -> String {
    let ratio = percent_of(drained.max(0), target_max);
    let (key, fallback) = if ratio >= 30 {
        ("combat.drain.heavy", "a heavy tide")
    } else if ratio >= 12 {
        ("combat.drain.moderate", "a steady current")
    } else {
        ("combat.drain.light", "a faint thread")
    };
    content
        .render_message(key, &[])
        .unwrap_or_else(|| fallback.to_string())
}

fn percent_of(value: i32, max_value: i32) -> i32 {
    if max_value <= 0 {
        return 100;
    }
    ((i64::from(value.max(0)) * 100) / i64::from(max_value)) as i32
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::test_fixtures::minimal_test_pack;

    #[test]
    fn damage_impact_tiers_scale_with_target_max_hp() {
        let pack = minimal_test_pack();
        assert_eq!(describe_damage_impact(&pack, 1, 50), "a grazing strike");
        assert_eq!(describe_damage_impact(&pack, 4, 50), "a glancing blow");
        assert_eq!(describe_damage_impact(&pack, 10, 50), "a solid blow");
        assert_eq!(describe_damage_impact(&pack, 16, 50), "a heavy blow");
        assert_eq!(describe_damage_impact(&pack, 25, 50), "a devastating blow");
    }

    #[test]
    fn health_condition_tiers_reflect_remaining_ratio() {
        let pack = minimal_test_pack();
        assert_eq!(describe_health_condition(&pack, 46, 46), "looks unscathed");
        assert_eq!(
            describe_health_condition(&pack, 37, 46),
            "looks mostly healthy"
        );
        assert_eq!(
            describe_health_condition(&pack, 25, 46),
            "is visibly wounded"
        );
        assert_eq!(
            describe_health_condition(&pack, 14, 46),
            "is badly bloodied"
        );
        assert_eq!(
            describe_health_condition(&pack, 5, 46),
            "is barely standing"
        );
        assert_eq!(describe_health_condition(&pack, 0, 46), "lies fallen");
    }

    #[test]
    fn heal_magnitude_tiers_scale_with_target_max_hp() {
        let pack = minimal_test_pack();
        assert_eq!(
            describe_heal_magnitude(&pack, 0, 40),
            "leaving you already at full strength"
        );
        assert_eq!(
            describe_heal_magnitude(&pack, 5, 40),
            "knitting minor wounds"
        );
        assert_eq!(
            describe_heal_magnitude(&pack, 12, 40),
            "easing the worst of the pain"
        );
        assert_eq!(
            describe_heal_magnitude(&pack, 22, 40),
            "mending deep wounds"
        );
    }

    #[test]
    fn drain_magnitude_tiers_scale_with_target_max() {
        let pack = minimal_test_pack();
        assert_eq!(describe_drain_magnitude(&pack, 2, 40), "a faint thread");
        assert_eq!(describe_drain_magnitude(&pack, 6, 40), "a steady current");
        assert_eq!(describe_drain_magnitude(&pack, 14, 40), "a heavy tide");
    }
}
