use cinder_core::content::types::ContentPack;
use cinder_core::engine::state::WorldState;

use super::super::{CurrencyBalance, PlayerSkillItem, PlayerStatus, StatValue};

pub(crate) fn build_player_skills(
    state: &WorldState,
    content: &ContentPack,
) -> Vec<PlayerSkillItem> {
    let player_id = &content.settings.combat.player_actor_id;
    let Some(skills_set) = state.combat.actor_skills.get(player_id) else {
        return Vec::new();
    };

    let mut result = Vec::new();
    for skill_id in skills_set {
        let Some(skill) = content.skill(skill_id) else {
            continue;
        };
        let level = state.actor_skill_level(player_id, skill_id);
        let sp = state.actor_skill_sp(player_id, skill_id);
        let thresholds = content.skill_sp_thresholds(skill_id);
        let sp_level_min =
            cinder_core::engine::skills::skill_sp_for_level_with_thresholds(level, thresholds);
        let sp_level_max =
            cinder_core::engine::skills::skill_next_level_sp_with_thresholds(level, thresholds);
        let scalar_summary = skill.format_summary(level).unwrap_or_else(|| {
            cinder_core::engine::skills::skill_scalar_summary(content, skill_id, level)
        });

        result.push(PlayerSkillItem {
            id: skill.id.clone(),
            label: skill.label.clone(),
            kind: skill.kind,
            level,
            sp,
            sp_level_min,
            sp_level_max,
            scalar_summary,
        });
    }

    result.sort_by(|a, b| a.label.cmp(&b.label));
    result
}

/// The player's progress toward the next level. XP/level are per-actor now:
/// `actor_xp` holds progress toward the *next* level (reset past each
/// threshold on level-up), so `xp_max` is the threshold at the player's own
/// current level. A missing threshold means the actor is at max level
/// (xp_max == 0).
pub(crate) fn xp_progress(state: &WorldState, content: &ContentPack) -> (u32, u32, u32) {
    let player_id = &content.settings.combat.player_actor_id;
    let level = state.actor_level(player_id);
    let xp = state.actor_xp(player_id);
    let xp_max = content
        .xp_required_for_next_level(player_id, level)
        .unwrap_or(0);
    (level, xp, xp_max)
}

pub(crate) fn build_player_status(state: &WorldState, content: &ContentPack) -> PlayerStatus {
    let player_id = &content.settings.combat.player_actor_id;
    let health_stat = &content.settings.combat.health_stat_id;
    let hp = state
        .effective_actor_stat(content, player_id, health_stat)
        .max(0) as u32;
    let hp_max = state
        .effective_actor_stat_maximum(content, player_id, health_stat)
        .max(0) as u32;
    let has_mp = content.stats.actor.contains_key("mp");
    let (mp, mp_max) = if has_mp {
        (
            Some(state.effective_actor_stat(content, player_id, "mp").max(0) as u32),
            Some(
                state
                    .effective_actor_stat_maximum(content, player_id, "mp")
                    .max(0) as u32,
            ),
        )
    } else {
        (None, None)
    };
    let currency_stat_id = content
        .settings
        .currency
        .as_ref()
        .map(|c| c.stat_id.as_str());
    let currency = content.settings.currency.as_ref().map(|c| CurrencyBalance {
        label: c.label.clone(),
        amount: state
            .effective_actor_stat(content, player_id, &c.stat_id)
            .max(0) as u32,
    });
    let attack_stat = content.settings.combat.attack_stat_id.as_str();
    let defense_stat = content.settings.combat.defense_stat_id.as_str();
    let mut stats = content
        .stats
        .actor
        .iter()
        .filter(|(stat_id, _)| {
            let id = stat_id.as_str();
            id != health_stat.as_str()
                && (id != "mp" || !has_mp)
                && currency_stat_id != Some(id)
                && id != attack_stat
                && id != defense_stat
        })
        .map(|(stat_id, _)| StatValue {
            id: stat_id.clone(),
            value: state.effective_actor_stat(content, player_id, stat_id),
        })
        .collect::<Vec<_>>();
    stats.sort_by(|a, b| a.id.cmp(&b.id));

    let (level, xp, xp_max) = xp_progress(state, content);
    let attack = if !content.settings.combat.attack_stat_id.is_empty() {
        Some(state.actor_combat_attack(content, player_id))
    } else {
        None
    };
    let defense = if !content.settings.combat.defense_stat_id.is_empty() {
        Some(state.actor_combat_defense(content, player_id))
    } else {
        None
    };
    PlayerStatus {
        hp,
        hp_max,
        mp,
        mp_max,
        attack,
        defense,
        currency,
        stats,
        level,
        xp,
        xp_max,
        level_label: content.settings.combat.level_label.clone(),
        xp_label: content.settings.combat.xp_label.clone(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use cinder_core::engine::test_fixtures::minimal_test_pack;

    #[test]
    fn player_status_surfaces_custom_level_and_xp_labels_without_extra_stats() {
        let mut pack = minimal_test_pack();
        pack.settings.combat.level_label = Some("Rank".to_string());
        pack.settings.combat.xp_label = Some("Star Points".to_string());
        let state = WorldState::new(&pack);

        let status = build_player_status(&state, &pack);
        assert_eq!(status.level_label.as_deref(), Some("Rank"));
        assert_eq!(status.xp_label.as_deref(), Some("Star Points"));
        assert!(!status.stats.iter().any(|s| s.id == "score"));
    }

    #[test]
    fn player_status_omits_attack_defense_and_currency_from_extra_stats() {
        use cinder_core::content::types::{CurrencySettingsDefinition, StatDefinition};

        let mut pack = minimal_test_pack();
        pack.settings.combat.attack_stat_id = "strength".to_string();
        pack.settings.combat.defense_stat_id = "defense".to_string();
        pack.settings.currency = Some(CurrencySettingsDefinition {
            stat_id: "gold".to_string(),
            label: "Gold".to_string(),
            sell_rate_percent: 50,
        });
        for (id, default) in [
            ("strength", 6),
            ("defense", 4),
            ("gold", 25),
            ("intelligence", 8),
        ] {
            pack.stats.actor.insert(
                id.to_string(),
                StatDefinition {
                    default,
                    min: Some(0),
                    max: None,
                    time_step_minutes: None,
                },
            );
        }
        let state = WorldState::new(&pack);

        let status = build_player_status(&state, &pack);
        assert_eq!(status.attack, Some(6));
        assert_eq!(status.defense, Some(4));
        assert_eq!(status.currency.as_ref().map(|c| c.amount), Some(25));
        let extra_ids: Vec<&str> = status.stats.iter().map(|s| s.id.as_str()).collect();
        assert!(extra_ids.contains(&"intelligence"));
        for omitted in ["strength", "defense", "gold", "hp"] {
            assert!(
                !extra_ids.contains(&omitted),
                "{omitted} should not be duplicated in extra stats: {extra_ids:?}"
            );
        }
    }
}
