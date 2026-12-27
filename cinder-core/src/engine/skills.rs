//! Skill proficiency (SP) progression and declarative skill-parameter helpers.
//!
//! Per-skill numbers (bonus damage, heal amount, MP discounts, anchor capacity,
//! ...) are authored by each pack in `skills.json` under `scaling.parameters`
//! and read through [`SkillDefinition::param_value`]. This module only holds the
//! pack-agnostic progression math and the shared helpers built on top of those
//! authored parameters.
//!
//! [`SkillDefinition::param_value`]: crate::content::types::SkillDefinition::param_value

use crate::content::types::{ContentPack, ItemDefinition};
use crate::engine::state::WorldState;

/// Default cumulative SP thresholds for skill levels 1 through 10, used when a
/// pack does not declare its own `sp_thresholds`.
pub const SKILL_SP_THRESHOLDS: [u32; 10] = [0, 10, 25, 45, 70, 100, 135, 175, 220, 270];

/// Declarative skill parameter that reduces MP costs (see [`skill_mp_discount`]).
pub const MP_DISCOUNT_PARAM: &str = "mp_discount";

/// Calculates the skill level (1..=thresholds.len()) achieved for a given cumulative SP using provided thresholds.
pub fn skill_level_from_sp_with_thresholds(sp: u32, thresholds: &[u32]) -> u32 {
    let mut level = 1;
    for (idx, &threshold) in thresholds.iter().enumerate().skip(1) {
        if sp >= threshold {
            level = (idx + 1) as u32;
        } else {
            break;
        }
    }
    level
}

/// Calculates the skill level (1..=10) achieved for a given cumulative SP.
pub fn skill_level_from_sp(sp: u32) -> u32 {
    skill_level_from_sp_with_thresholds(sp, &SKILL_SP_THRESHOLDS)
}

/// Cumulative SP required to reach `level` using provided thresholds.
pub fn skill_sp_for_level_with_thresholds(level: u32, thresholds: &[u32]) -> u32 {
    if thresholds.is_empty() {
        return 0;
    }
    let idx = (level.max(1) as usize - 1).min(thresholds.len() - 1);
    thresholds[idx]
}

/// Cumulative SP required to reach `level` (1..=10).
pub fn skill_sp_for_level(level: u32) -> u32 {
    skill_sp_for_level_with_thresholds(level, &SKILL_SP_THRESHOLDS)
}

/// Cumulative SP required for the next level after `level` using provided thresholds.
pub fn skill_next_level_sp_with_thresholds(level: u32, thresholds: &[u32]) -> u32 {
    if thresholds.is_empty() {
        return 0;
    }
    let idx = (level as usize).min(thresholds.len() - 1);
    thresholds[idx]
}

/// Cumulative SP required for the next level after `level`. At level 10, returns 270.
pub fn skill_next_level_sp(level: u32) -> u32 {
    skill_next_level_sp_with_thresholds(level, &SKILL_SP_THRESHOLDS)
}

/// The authored value of `param` for `actor_id`'s current level in `skill_id`,
/// or `None` when the pack does not declare that parameter.
pub fn actor_skill_param(
    content: &ContentPack,
    state: &WorldState,
    actor_id: &str,
    skill_id: &str,
    param: &str,
) -> Option<i64> {
    if !state.actor_has_skill(actor_id, skill_id) {
        return None;
    }
    let level = state.actor_skill_level(actor_id, skill_id);
    content.skill(skill_id)?.param_value(param, level)
}

/// The largest MP discount any of `skill_ids` grants `actor_id`, read from
/// each skill's authored [`MP_DISCOUNT_PARAM`] parameter.
pub fn skill_mp_discount(
    content: &ContentPack,
    state: &WorldState,
    actor_id: &str,
    skill_ids: &[String],
) -> u32 {
    skill_ids
        .iter()
        .filter_map(|skill_id| {
            actor_skill_param(content, state, actor_id, skill_id, MP_DISCOUNT_PARAM)
        })
        .map(|discount| discount.max(0) as u32)
        .max()
        .unwrap_or(0)
}

/// Applies `discount` to `base_mp`, never reducing a non-zero cost below 1.
pub fn discounted_mp_cost(base_mp: u32, discount: u32) -> u32 {
    if base_mp == 0 {
        0
    } else {
        base_mp.saturating_sub(discount).max(1)
    }
}

/// The MP `actor_id` pays to place `item`, discounted by the item's own
/// `placement_skills`.
pub fn placement_mp_cost(
    content: &ContentPack,
    state: &WorldState,
    actor_id: &str,
    item: &ItemDefinition,
) -> u32 {
    let discount = skill_mp_discount(content, state, actor_id, &item.placement_skills);
    discounted_mp_cost(item.mp_cost, discount)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sp_thresholds_and_levels() {
        assert_eq!(skill_level_from_sp(0), 1);
        assert_eq!(skill_level_from_sp(9), 1);
        assert_eq!(skill_level_from_sp(10), 2);
        assert_eq!(skill_level_from_sp(24), 2);
        assert_eq!(skill_level_from_sp(25), 3);
        assert_eq!(skill_level_from_sp(270), 10);
        assert_eq!(skill_level_from_sp(500), 10);

        assert_eq!(skill_sp_for_level(1), 0);
        assert_eq!(skill_sp_for_level(2), 10);
        assert_eq!(skill_sp_for_level(10), 270);

        assert_eq!(skill_next_level_sp(1), 10);
        assert_eq!(skill_next_level_sp(9), 270);
        assert_eq!(skill_next_level_sp(10), 270);
    }

    #[test]
    fn discounted_mp_cost_never_drops_a_paid_cost_below_one() {
        assert_eq!(discounted_mp_cost(0, 3), 0);
        assert_eq!(discounted_mp_cost(1, 0), 1);
        assert_eq!(discounted_mp_cost(1, 4), 1);
        assert_eq!(discounted_mp_cost(5, 2), 3);
        assert_eq!(discounted_mp_cost(5, 10), 1);
    }

    #[test]
    fn declarative_skill_scaling_and_summaries() {
        use crate::content::types::SkillDefinition;
        use serde_json::json;

        let strike: SkillDefinition = serde_json::from_value(json!({
            "id": "strike",
            "label": "Strike",
            "scaling": {
                "parameters": {
                    "bonus_damage": { "base": 0, "growth_per_level": 1 }
                },
                "summary_template": "Bonus damage: +{bonus_damage}"
            }
        }))
        .unwrap();
        assert_eq!(strike.param_value("bonus_damage", 1), Some(0));
        assert_eq!(strike.param_value("bonus_damage", 5), Some(4));
        assert_eq!(strike.param_value("bonus_damage", 10), Some(9));
        assert_eq!(
            strike.format_summary(1),
            Some("Bonus damage: +0".to_string())
        );
        assert_eq!(
            strike.format_summary(10),
            Some("Bonus damage: +9".to_string())
        );

        // Zero-summary fallback & step scaling.
        let trace: SkillDefinition = serde_json::from_value(json!({
            "id": "trace",
            "label": "Trace",
            "scaling": {
                "parameters": {
                    "mp_discount": { "base": 0, "step_levels": 2, "growth_per_step": 1 }
                },
                "summary_template": "-{mp_discount} Tracing MP",
                "zero_summary": "Base MP cost"
            }
        }))
        .unwrap();
        assert_eq!(trace.param_value("mp_discount", 1), Some(0));
        assert_eq!(trace.param_value("mp_discount", 2), Some(0));
        assert_eq!(trace.param_value("mp_discount", 3), Some(1));
        assert_eq!(trace.param_value("mp_discount", 10), Some(4));
        assert_eq!(trace.format_summary(1), Some("Base MP cost".to_string()));
        assert_eq!(trace.format_summary(2), Some("Base MP cost".to_string()));
        assert_eq!(trace.format_summary(3), Some("-1 Tracing MP".to_string()));
        assert_eq!(trace.format_summary(10), Some("-4 Tracing MP".to_string()));

        // Multi-parameter & explicit table scaling.
        let drain: SkillDefinition = serde_json::from_value(json!({
            "id": "drain",
            "label": "Drain",
            "scaling": {
                "parameters": {
                    "damage": { "base": 2, "growth_per_level": 1 },
                    "charges": { "table": [4, 5, 6, 7, 8, 9, 10, 11, 12, 13] }
                },
                "summary_template": "Damage: {damage} · Charges: {charges}"
            }
        }))
        .unwrap();
        assert_eq!(
            drain.format_summary(1),
            Some("Damage: 2 · Charges: 4".to_string())
        );
        assert_eq!(
            drain.format_summary(10),
            Some("Damage: 11 · Charges: 13".to_string())
        );

        // Static summary with no params.
        let comms: SkillDefinition = serde_json::from_value(json!({
            "id": "comms",
            "label": "Comms",
            "scaling": {
                "summary_template": "Telepathic link with awakened allies"
            }
        }))
        .unwrap();
        assert_eq!(
            comms.format_summary(1),
            Some("Telepathic link with awakened allies".to_string())
        );
    }
}
