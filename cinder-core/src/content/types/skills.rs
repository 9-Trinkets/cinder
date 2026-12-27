use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use serde_json::Value;

use super::{ActionDefinition, Condition, PartyCombatDecisionRule};

/// One skill assigned to an actor.
///
/// Most assignments are authored as a plain skill id. The object form carries
/// actor-specific tuning for skills whose output varies by user while keeping
/// the capability itself defined once in `skills.json`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum ActorSkillAssignment {
    Id(String),
    Configured(ActorSkillConfig),
}

impl ActorSkillAssignment {
    pub fn id(&self) -> &str {
        match self {
            Self::Id(id) => id,
            Self::Configured(config) => &config.id,
        }
    }

    pub fn power(&self) -> Option<i32> {
        match self {
            Self::Id(_) => None,
            Self::Configured(config) => config.power,
        }
    }

    pub fn level(&self) -> Option<u32> {
        match self {
            Self::Id(_) => None,
            Self::Configured(config) => config.level,
        }
    }

    pub fn narration_key(&self) -> Option<&str> {
        match self {
            Self::Id(_) => None,
            Self::Configured(config) => config.narration_key.as_deref(),
        }
    }

    pub fn stat(&self) -> Option<&str> {
        match self {
            Self::Id(_) => None,
            Self::Configured(config) => config.stat.as_deref(),
        }
    }

    pub fn template_id(&self) -> Option<&str> {
        match self {
            Self::Id(_) => None,
            Self::Configured(config) => config.template_id.as_deref(),
        }
    }

    pub fn max_active(&self) -> Option<usize> {
        match self {
            Self::Id(_) => None,
            Self::Configured(config) => config.max_active,
        }
    }
}

/// Actor-specific parameters for an assigned skill.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ActorSkillConfig {
    pub id: String,
    #[serde(default)]
    pub power: Option<i32>,
    #[serde(default)]
    pub level: Option<u32>,
    #[serde(default)]
    pub narration_key: Option<String>,
    /// Target stat id for `StatDrain` skills (defaults to `"mp"`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stat: Option<String>,
    /// Actor template id spawned by `Summon` skills.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub template_id: Option<String>,
    /// Maximum concurrent summoned instances allowed for `Summon` skills.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max_active: Option<usize>,
}

/// Operational kind of a skill.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SkillKind {
    Attack,
    Defend,
    Heal,
    Spell,
    Passive,
    Support,
}

/// Semantic engine capability supplied by a pack-authored skill.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SkillCapability {
    PrimaryAttack,
    Intercept,
    Healing,
    ResourceDrain,
    TelegraphedAttack,
    Summon,
    RemoteCommunication,
}

impl SkillCapability {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::PrimaryAttack => "primary_attack",
            Self::Intercept => "intercept",
            Self::Healing => "healing",
            Self::ResourceDrain => "resource_drain",
            Self::TelegraphedAttack => "telegraphed_attack",
            Self::Summon => "summon",
            Self::RemoteCommunication => "remote_communication",
        }
    }
}

/// Target selection mode for skill execution.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SkillTargetMode {
    SingleEnemy,
    AllEnemies,
    SingleAlly,
    LowestHealthAlly,
    SelfActor,
    Room,
    Anchor,
    None,
}

/// An autonomous use of a skill by a hostile actor.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SkillAutonomousAction {
    Strike,
    Heal,
    StatDrain,
    TelegraphedStrike,
    Summon,
}

impl SkillAutonomousAction {
    pub fn effect_kind(self) -> &'static str {
        match self {
            Self::Strike => "strike",
            Self::Heal => "heal",
            Self::StatDrain => "stat_drain",
            Self::TelegraphedStrike => "telegraphed_strike",
            Self::Summon => "summon",
        }
    }
}

/// Target selection for an autonomous skill use.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SkillAutonomousTarget {
    Player,
    LowestHealthHostileAlly,
    Room,
}

/// One content-authored autonomous activation path. Lower priorities are
/// considered first, so support skills can preempt attacks.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SkillAutonomousUse {
    pub id: String,
    #[serde(default)]
    pub priority: i32,
    pub action: SkillAutonomousAction,
    pub target: SkillAutonomousTarget,
    /// Symbolic `effect_table` rule evaluated against the shared hostile
    /// actor/world input. It emits the autonomous action's effect kind.
    pub rule: Value,
    /// When targeting hostile allies, prefer self below this health threshold.
    #[serde(default)]
    pub prefer_self_below_percent: Option<u8>,
}

/// Scaling parameters for a single numerical property of a skill across levels.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct SkillParameterScaling {
    /// Base value at level 1 (default: 0).
    #[serde(default)]
    pub base: i64,
    /// Value added per level above 1 (value = base + (level - 1) * growth_per_level).
    #[serde(default)]
    pub growth_per_level: i64,
    /// If specified, growth occurs every `step_levels` (e.g. 2 for every 2 levels).
    /// Formula: base + ((level - 1) / step_levels) * growth_per_step
    #[serde(default)]
    pub step_levels: Option<u32>,
    /// Value added per step if `step_levels` is set. If not set, defaults to `growth_per_level`.
    #[serde(default)]
    pub growth_per_step: Option<i64>,
    /// Explicit table of values by level (1-indexed, level 1 = table[0]). Overrides formula if non-empty.
    #[serde(default)]
    pub table: Vec<i64>,
}

impl SkillParameterScaling {
    pub fn evaluate(&self, level: u32) -> i64 {
        if !self.table.is_empty() {
            let idx = (level.max(1) - 1) as usize;
            return self
                .table
                .get(idx)
                .copied()
                .unwrap_or_else(|| self.table.last().copied().unwrap_or(self.base));
        }

        let step = self.step_levels.unwrap_or(1).max(1);
        let growth = self.growth_per_step.unwrap_or(self.growth_per_level);
        let steps_count = (level.saturating_sub(1) / step) as i64;
        self.base + steps_count * growth
    }
}

/// Declarative scaling configuration for a skill across levels 1..=10.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct SkillScalingDefinition {
    /// Named parameters and their per-level scaling curves.
    #[serde(default)]
    pub parameters: BTreeMap<String, SkillParameterScaling>,
    /// Format string for displaying the scalar summary in UI (e.g. "Bonus damage: +{bonus_damage}").
    #[serde(default)]
    pub summary_template: Option<String>,
    /// Optional override string when all parameters evaluate to 0 (e.g. "Base MP cost").
    #[serde(default)]
    pub zero_summary: Option<String>,
}

impl SkillScalingDefinition {
    pub fn evaluate_params(&self, level: u32) -> BTreeMap<String, i64> {
        self.parameters
            .iter()
            .map(|(k, v)| (k.clone(), v.evaluate(level)))
            .collect()
    }

    pub fn format_summary(&self, level: u32) -> Option<String> {
        let template = self.summary_template.as_ref()?;
        let values = self.evaluate_params(level);

        if let Some(zero_msg) = &self.zero_summary {
            if values.values().all(|&v| v == 0) {
                return Some(zero_msg.clone());
            }
        }

        let mut formatted = template.clone();
        for (name, val) in &values {
            formatted = formatted.replace(&format!("{{{}}}", name), &val.to_string());
        }
        Some(formatted)
    }
}

/// Declarative player-castable parameters for an active spell or martial skill.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct SkillCastDefinition {
    /// Stat spent as casting cost (defaults to `"mp"`).
    #[serde(default = "default_cast_cost_stat")]
    pub cost_stat: String,
    /// Base resource cost per cast.
    #[serde(default)]
    pub cost: i32,
    /// Optional scaling parameter name supplying the resource cost at the skill's level.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cost_param: Option<String>,
    /// Damage kind checked against target resistances (e.g. `"fire"`, `"ice"`, `"arcane"`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub damage_kind: Option<String>,
    /// Actor stat contributing to offensive or healing power (e.g. `"intelligence"`, `"strength"`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stat_id: Option<String>,
    /// Flat base power added before scaling parameters.
    #[serde(default)]
    pub base_power: i32,
    /// Scaling parameter name added to offensive damage.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub damage_param: Option<String>,
    /// Scaling parameter name added to healing amount.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub heal_param: Option<String>,
    /// Optional actor stat restored to the caster when an offensive cast hits (e.g. `"mp"`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub restore_stat: Option<String>,
    /// Scaling parameter name supplying the amount restored to `restore_stat` on hit.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub restore_param: Option<String>,
    /// When true, ignores the target's defense stat.
    #[serde(default)]
    pub armor_pierce: bool,
    /// Skill proficiency (SP) awarded on each successful cast (defaults to 1).
    #[serde(default = "default_cast_sp_reward")]
    pub sp_reward: u32,
    /// Optional pack message key for custom cast narration.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub message_key: Option<String>,
}

fn default_cast_cost_stat() -> String {
    "mp".to_string()
}

fn default_cast_sp_reward() -> u32 {
    1
}

/// Declarative definition of an ability in Cinder. Every activation path for
/// the skill is authored here: player command, party reactions, and autonomous
/// hostile uses. The loader binds nested actions and reactions back to this id
/// before the generic runtime engines consume them.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct SkillDefinition {
    pub id: String,
    pub label: String,
    /// Reusable engine roles this skill fulfills. Capability lookup never
    /// depends on the skill's id, label, or scaling parameter names.
    #[serde(default)]
    pub capabilities: Vec<SkillCapability>,
    #[serde(default)]
    pub kind: Option<SkillKind>,
    #[serde(default)]
    pub target: Option<SkillTargetMode>,
    #[serde(default)]
    pub description: String,
    /// Conditions under which the player automatically unlocks/possesses this skill.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub unlock_when: Vec<Condition>,
    /// Whether transforming/awakening an actor grants this skill automatically.
    #[serde(default, skip_serializing_if = "is_false")]
    pub granted_on_awakening: bool,
    /// Per-skill override for SP level-up thresholds.
    #[serde(default)]
    pub sp_thresholds: Option<Vec<u32>>,
    /// Declarative parameter scaling across skill levels.
    #[serde(default)]
    pub scaling: Option<SkillScalingDefinition>,
    /// Optional player-castable spell or martial skill configuration (`cast <skill> [target]`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cast: Option<SkillCastDefinition>,
    #[serde(default)]
    pub player_action: Option<ActionDefinition>,
    /// Cross-skill party reaction precedence. Lower values are evaluated first;
    /// authored order is retained among skills with the same value.
    #[serde(default)]
    pub reaction_priority: i32,
    #[serde(default)]
    pub reactions: Vec<PartyCombatDecisionRule>,
    #[serde(default)]
    pub autonomous: Vec<SkillAutonomousUse>,
}

impl SkillDefinition {
    pub fn has_capability(&self, capability: SkillCapability) -> bool {
        self.capabilities.contains(&capability)
    }

    /// Evaluates a named scaling parameter at the given skill level.
    pub fn param_value(&self, param_name: &str, level: u32) -> Option<i64> {
        let scaling = self.scaling.as_ref()?;
        let param = scaling.parameters.get(param_name)?;
        Some(param.evaluate(level))
    }

    /// Formats the UI scalar summary using `summary_template` at the given skill level.
    pub fn format_summary(&self, level: u32) -> Option<String> {
        let scaling = self.scaling.as_ref()?;
        scaling.format_summary(level)
    }

    /// Whether this skill can be invoked through the generic `cast` command.
    pub fn is_castable(&self) -> bool {
        self.cast.is_some()
    }

    /// Whether casting this skill targets the caster rather than a room enemy.
    pub fn cast_is_self_target(&self) -> bool {
        let Some(cast) = self.cast.as_ref() else {
            return false;
        };
        matches!(self.target, Some(SkillTargetMode::SelfActor))
            || (cast.heal_param.is_some() && cast.damage_param.is_none())
    }

    /// Whether casting this skill strikes every living enemy in the room.
    pub fn cast_is_all_enemies(&self) -> bool {
        self.is_castable() && matches!(self.target, Some(SkillTargetMode::AllEnemies))
    }

    /// Resource cost of casting this skill at `level`.
    pub fn cast_cost(&self, level: u32) -> i32 {
        let Some(cast) = self.cast.as_ref() else {
            return 0;
        };
        if let Some(param) = cast.cost_param.as_deref()
            && let Some(val) = self.param_value(param, level)
        {
            return (val as i32).max(0);
        }
        cast.cost.max(0)
    }

    /// Base + scaled power for offensive damage or healing at `level`.
    pub fn cast_power(&self, level: u32, param_name: Option<&str>) -> i32 {
        let Some(cast) = self.cast.as_ref() else {
            return 0;
        };
        let scaled = param_name
            .and_then(|name| self.param_value(name, level))
            .unwrap_or(0) as i32;
        cast.base_power.saturating_add(scaled)
    }
}

/// Top-level container for all skills declared in `skills.json`.
///
/// Skills are always strictly enforced: every skill reference and actor
/// capability is validated, and runtime behavior never falls back to implicit
/// ownership.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct SkillsDefinition {
    /// Pack-level default SP level-up thresholds for skills.
    #[serde(default)]
    pub sp_thresholds: Option<Vec<u32>>,
    #[serde(default)]
    pub skills: Vec<SkillDefinition>,
}

fn is_false(value: &bool) -> bool {
    !*value
}

#[cfg(test)]
mod tests {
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
        assert_eq!(skill.cast_cost(1), 4);
        assert_eq!(skill.cast_cost(3), 6);
        assert_eq!(skill.cast_power(1, Some("power")), 7);
        assert_eq!(skill.cast_power(3, Some("power")), 13);
    }
}
