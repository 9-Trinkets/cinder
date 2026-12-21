mod equipment;
mod progression;

use std::collections::{BTreeMap, BTreeSet};

use super::*;
use crate::content::types::{ContentPack, StatDefinition};
use serde::{Deserialize, Serialize};

/// Combat and progression state: stat definitions and current/initial values
/// for actors and pairs, experience, levels, acquired skills, and stealth /
/// hostile-strike scheduling.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CombatState {
    pub actor_stat_defs: BTreeMap<String, StatDefinition>,
    pub pair_stat_defs: BTreeMap<String, StatDefinition>,
    pub pair_stats: BTreeMap<String, BTreeMap<String, i32>>,
    pub actor_stats: BTreeMap<String, BTreeMap<String, i32>>,
    #[serde(default)]
    pub initial_actor_stats: BTreeMap<String, BTreeMap<String, i32>>,
    #[serde(default)]
    pub initial_pair_stats: BTreeMap<String, BTreeMap<String, i32>>,
    /// Per-actor experience toward their next level. Absent entries read as 0.
    #[serde(default)]
    pub actor_xp: BTreeMap<String, u32>,
    /// Per-actor current level. Absent entries read as 1.
    #[serde(default)]
    pub actor_level: BTreeMap<String, u32>,
    /// Acquired skills per actor.
    #[serde(default)]
    pub actor_skills: BTreeMap<String, BTreeSet<String>>,
    /// Per-actor skill levels (actor_id -> (skill_id -> level 1..=10)).
    #[serde(default)]
    pub actor_skill_levels: BTreeMap<String, BTreeMap<String, u32>>,
    /// Per-actor skill proficiency points (actor_id -> (skill_id -> total SP)).
    #[serde(default)]
    pub actor_skill_sp: BTreeMap<String, BTreeMap<String, u32>>,
    /// Next game-minute at which each hostile actor may autonomously strike.
    /// Absent entries have no pending autonomous strike.
    #[serde(default)]
    pub next_hostile_strike_at: BTreeMap<String, u32>,
    /// Minute until which player is invisible. Absent or in the past means
    /// visible.
    #[serde(default)]
    pub invisible_until_minute: Option<u32>,
    /// Remaining turns on an action cooldown (action_id -> remaining_turns).
    #[serde(default)]
    pub action_cooldowns: BTreeMap<String, u32>,
}

impl WorldState {
    /// Whether an action is currently on cooldown.
    pub fn is_action_on_cooldown(&self, action_id: &str) -> bool {
        self.action_cooldown_remaining(action_id) > 0
    }

    /// Number of turns remaining until an action is ready. 0 means ready now.
    pub fn action_cooldown_remaining(&self, action_id: &str) -> u32 {
        self.combat
            .action_cooldowns
            .get(action_id)
            .copied()
            .unwrap_or(0)
    }

    /// Sets the remaining cooldown turns for an action.
    pub fn set_action_cooldown(&mut self, action_id: &str, remaining_turns: u32) {
        if remaining_turns > 0 {
            self.combat
                .action_cooldowns
                .insert(action_id.to_string(), remaining_turns);
        } else {
            self.combat.action_cooldowns.remove(action_id);
        }
    }

    /// Decrements all active action cooldowns by 1 on turns where time advances.
    pub fn decrement_action_cooldowns(&mut self) {
        self.combat.action_cooldowns.retain(|_, remaining| {
            *remaining = remaining.saturating_sub(1);
            *remaining > 0
        });
    }

    /// Whether `actor_id` is the player-controlled actor.
    pub fn is_player_actor(&self, actor_id: &str) -> bool {
        actor_id == self.player_actor_id
    }

    /// True only when an explicit entry for the pack's health stat records the
    /// actor at or below zero. Actors without such an entry (never touched by
    /// combat) are not considered defeated, so packs without combat are
    /// unaffected.
    pub fn actor_is_defeated(&self, actor_id: &str, health_stat_id: &str) -> bool {
        let stat_id = if health_stat_id.is_empty() {
            "hp"
        } else {
            health_stat_id
        };
        self.combat
            .actor_stats
            .get(actor_id)
            .and_then(|stats| stats.get(stat_id))
            .is_some_and(|hp| *hp <= 0)
    }

    pub fn pair_stat(
        &self,
        first_participant_id: &str,
        second_participant_id: &str,
        stat_key: &str,
    ) -> i32 {
        self.combat
            .pair_stats
            .get(&Self::conversation_key(
                first_participant_id,
                second_participant_id,
            ))
            .and_then(|stats| stats.get(stat_key))
            .copied()
            .unwrap_or_else(|| {
                self.combat
                    .pair_stat_defs
                    .get(stat_key)
                    .map(|stat| stat.default)
                    .unwrap_or(0)
            })
    }

    pub fn actor_stat(&self, actor_id: &str, stat_key: &str) -> i32 {
        self.combat
            .actor_stats
            .get(actor_id)
            .and_then(|stats| stats.get(stat_key))
            .copied()
            .unwrap_or_else(|| {
                self.combat
                    .actor_stat_defs
                    .get(stat_key)
                    .map(|stat| stat.default)
                    .unwrap_or(0)
            })
    }

    pub fn actor_stat_u32(&self, actor_id: &str, stat_key: &str) -> u32 {
        self.actor_stat(actor_id, stat_key).max(0) as u32
    }

    pub fn actor_stats_snapshot(&self, actor_id: &str) -> BTreeMap<String, i32> {
        self.combat
            .actor_stat_defs
            .keys()
            .map(|stat_key| (stat_key.clone(), self.actor_stat(actor_id, stat_key)))
            .collect()
    }

    /// Full (undamaged) value for a stat: the actor's seeded value plus the
    /// growth granted by every level already reached. Damage only drives the
    /// stored stat below this, so it is the natural "max" to display alongside
    /// the current value.
    pub fn actor_stat_maximum(&self, content: &ContentPack, actor_id: &str, stat_key: &str) -> i32 {
        let definition = self.combat.actor_stat_defs.get(stat_key).cloned();
        let initial = self
            .combat
            .initial_actor_stats
            .get(actor_id)
            .and_then(|stats| stats.get(stat_key))
            .copied()
            .unwrap_or_else(|| definition.as_ref().map(|stat| stat.default).unwrap_or(0));
        let level = self
            .combat
            .actor_level
            .get(actor_id)
            .copied()
            .unwrap_or(1)
            .max(1);
        let initial_level = content
            .actor(actor_id)
            .map(|actor| actor.level.max(1))
            .unwrap_or(1);
        let growth = (initial_level..level)
            .filter_map(|prior_level| content.level_definition(actor_id, prior_level))
            .filter_map(|definition| definition.stat_changes.get(stat_key))
            .copied()
            .sum::<i32>();
        let full = initial.saturating_add(growth);
        definition
            .map(|definition| definition.clamp(full))
            .unwrap_or(full)
    }

    /// Full stat value the player can display: the natural maximum plus the
    /// equipped bonuses the current value itself also carries.
    pub fn effective_actor_stat_maximum(
        &self,
        content: &ContentPack,
        actor_id: &str,
        stat_key: &str,
    ) -> i32 {
        let mut value = self.actor_stat_maximum(content, actor_id, stat_key);
        value += self.actor_equipped_stat_bonus(content, actor_id, stat_key);
        value
    }

    /// Stat value as gameplay should see it: stored base plus equipped bonuses.
    pub fn effective_actor_stat(
        &self,
        content: &ContentPack,
        actor_id: &str,
        stat_key: &str,
    ) -> i32 {
        let mut value = self.actor_stat(actor_id, stat_key);
        value += self.actor_equipped_stat_bonus(content, actor_id, stat_key);
        value
    }

    /// Effective combat attack rating: the actor's effective attack attribute
    /// (e.g. `strength`) plus any equipment bonuses to `"attack"`.
    pub fn actor_combat_attack(&self, content: &ContentPack, actor_id: &str) -> i32 {
        let base =
            self.effective_actor_stat(content, actor_id, &content.settings.combat.attack_stat_id);
        let weapon_bonus = if content.settings.combat.attack_stat_id != "attack" {
            self.actor_equipped_stat_bonus(content, actor_id, "attack")
        } else {
            0
        };
        let strike_bonus = if self.actor_has_skill(actor_id, "strike") {
            let lvl = self.actor_skill_level(actor_id, "strike");
            content
                .skill("strike")
                .and_then(|s| s.param_value("bonus_damage", lvl))
                .unwrap_or_else(|| crate::engine::skills::strike_bonus_damage(lvl) as i64)
                as i32
        } else {
            0
        };
        base + weapon_bonus + strike_bonus
    }

    /// Effective combat defense rating: the actor's effective defense attribute
    /// (e.g. `endurance`) plus any equipment bonuses to `"defense"`.
    pub fn actor_combat_defense(&self, content: &ContentPack, actor_id: &str) -> i32 {
        let base =
            self.effective_actor_stat(content, actor_id, &content.settings.combat.defense_stat_id);
        let armor_bonus = if content.settings.combat.defense_stat_id != "defense" {
            self.actor_equipped_stat_bonus(content, actor_id, "defense")
        } else {
            0
        };
        base + armor_bonus
    }

    pub fn pair_stats_snapshot(
        &self,
        first_participant_id: &str,
        second_participant_id: &str,
    ) -> BTreeMap<String, i32> {
        self.combat
            .pair_stat_defs
            .keys()
            .map(|stat_key| {
                (
                    stat_key.clone(),
                    self.pair_stat(first_participant_id, second_participant_id, stat_key),
                )
            })
            .collect()
    }

    pub fn actor_stat_deltas(&self, actor_id: &str) -> Option<BTreeMap<String, i32>> {
        let initial = self.combat.initial_actor_stats.get(actor_id)?;
        Some(
            initial
                .keys()
                .map(|stat_key| {
                    let current = self.actor_stat(actor_id, stat_key);
                    let init = initial.get(stat_key).copied().unwrap_or(0);
                    (stat_key.clone(), current - init)
                })
                .collect(),
        )
    }

    pub fn pair_stat_u32(
        &self,
        first_participant_id: &str,
        second_participant_id: &str,
        stat_key: &str,
    ) -> u32 {
        self.pair_stat(first_participant_id, second_participant_id, stat_key)
            .max(0) as u32
    }

    pub fn adjust_pair_stat(
        &mut self,
        first_participant_id: &str,
        second_participant_id: &str,
        stat_key: &str,
        delta: i32,
    ) -> Result<(), String> {
        let definition = self
            .combat
            .pair_stat_defs
            .get(stat_key)
            .ok_or_else(|| format!("unknown pair stat '{stat_key}'"))?
            .clone();
        let stats = self
            .combat
            .pair_stats
            .entry(Self::conversation_key(
                first_participant_id,
                second_participant_id,
            ))
            .or_default();
        let value = stats
            .entry(stat_key.to_string())
            .or_insert(definition.default);
        *value = definition.clamp(*value + delta);
        Ok(())
    }

    pub fn adjust_actor_stat(
        &mut self,
        content: &ContentPack,
        actor_id: &str,
        stat_key: &str,
        delta: i32,
    ) -> Result<(), String> {
        let actor_id = actor_id.to_string();
        let definition = self
            .combat
            .actor_stat_defs
            .get(stat_key)
            .ok_or_else(|| format!("unknown actor stat '{stat_key}'"))?
            .clone();
        let adjusted = self.actor_stat(&actor_id, stat_key) + delta;
        let clamped = if stat_key == content.settings.combat.health_stat_id || stat_key == "mp" {
            // The health and mana pools are resources that can be depleted below their
            // natural maximum (seed + level growth) but never refilled above
            // it. Clamping positive deltas against the declared content max
            // lets a heal or regen overshoot the value displayed as max, so cap it at
            // the actor's natural maximum instead.
            adjusted.clamp(
                definition.min.unwrap_or(i32::MIN),
                self.actor_stat_maximum(content, &actor_id, stat_key),
            )
        } else {
            definition.clamp(adjusted)
        };
        self.combat
            .actor_stats
            .entry(actor_id)
            .or_default()
            .insert(stat_key.to_string(), clamped);
        Ok(())
    }
}
