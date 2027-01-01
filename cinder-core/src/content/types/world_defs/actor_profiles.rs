use super::{ActorCapability, ActorPromptContext, DropSpec, ShopListing};
use crate::content::types::{Interaction, SkillCapability};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ActorCombatRole {
    #[default]
    Skirmisher,
    Brute,
    Caster,
    Healer,
}

impl ActorCombatRole {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Skirmisher => "skirmisher",
            Self::Brute => "brute",
            Self::Caster => "caster",
            Self::Healer => "healer",
        }
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct LevelScaledValue {
    #[serde(default)]
    pub base: i32,
    #[serde(default)]
    pub per_level: i32,
    #[serde(default = "default_scale_divisor")]
    pub divisor: u32,
}

impl LevelScaledValue {
    pub fn resolve(self, level: u32) -> i32 {
        self.base + self.per_level * (level / self.divisor.max(1)) as i32
    }
}

fn default_scale_divisor() -> u32 {
    1
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ActorCombatProfileDefinition {
    #[serde(default)]
    pub role: ActorCombatRole,
    #[serde(default)]
    pub health: LevelScaledValue,
    #[serde(default)]
    pub attack: LevelScaledValue,
    #[serde(default)]
    pub defense: LevelScaledValue,
    #[serde(default)]
    pub xp: LevelScaledValue,
    #[serde(default = "default_true")]
    pub attackable: bool,
    #[serde(default = "default_true")]
    pub initially_hostile: bool,
}

fn default_true() -> bool {
    true
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ActorProfileSkillDefinition {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub skill_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub skill_capability: Option<SkillCapability>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub power: Option<LevelScaledValue>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub narration_key: Option<String>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ActorProfileLoadoutTier {
    #[serde(default = "default_scale_divisor")]
    pub min_level: u32,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub equipment: BTreeMap<String, String>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub inventory: BTreeMap<String, DropSpec>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ActorProfileDefinition {
    pub id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub job_label: Option<String>,
    #[serde(default)]
    pub description: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub tags: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub capabilities: Vec<ActorCapability>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub skills: Vec<ActorProfileSkillDefinition>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub stats: BTreeMap<String, LevelScaledValue>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub equipment: BTreeMap<String, String>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub inventory: BTreeMap<String, DropSpec>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub loadout_tiers: Vec<ActorProfileLoadoutTier>,
    #[serde(default)]
    pub prompt_context: ActorPromptContext,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub interactions: Vec<Interaction>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub shop_inventory: Vec<ShopListing>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub combat: Option<ActorCombatProfileDefinition>,
}
