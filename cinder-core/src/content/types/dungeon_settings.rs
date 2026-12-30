use serde::{Deserialize, Serialize};

/// Declarative dungeon configuration for packs with AI-generated vertical floors.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct DungeonSettingsDefinition {
    /// Surface hub room id where dungeon return waystones and Floor 1 ascent lead back.
    pub hub_room_id: String,
    /// Optional feature id inside `hub_room_id` that receives fast-travel
    /// interactions for each discovered floor.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub gate_feature_id: Option<String>,
    /// Transition window heading template (`{floor}` is replaced with the floor number).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub transition_heading: Option<String>,
    /// Transition window subtitle shown while the AI GM weaves the floor.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub transition_subtitle: Option<String>,
    /// Deterministic offline themes used when AI floor generation is
    /// unavailable. Theme identity, creatures, NPCs, and rewards are authored
    /// by the pack rather than embedded in the engine.
    #[serde(default)]
    pub fallback_themes: Vec<DungeonFallbackThemeDefinition>,
    /// Optional authored supplemental drops for regular generated monsters.
    /// Generated economic trade goods are materialized independently.
    #[serde(default)]
    pub regular_monster_drops: Vec<DungeonDropDefinition>,
    /// Optional authored supplemental drops for generated floor guardians.
    /// The generated guardian relic is materialized independently.
    #[serde(default)]
    pub guardian_drops: Vec<DungeonDropDefinition>,
    /// Optional supply-sharing choice included by the deterministic fallback
    /// floor generator.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fallback_aid_choice: Option<DungeonAidChoiceDefinition>,
    /// Optional floor-scaled Guild bounty settings for recovering fallen
    /// dungeon delvers.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub recovery_bounty: Option<DungeonRecoveryBountyDefinition>,
    /// Optional starter commission posted on the Guild Commission Board at the
    /// start of a new run.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub starter_quest: Option<DungeonStarterQuestDefinition>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DungeonStarterQuestDefinition {
    pub id: String,
    pub title: String,
    pub patron_name: String,
    pub story: String,
    #[serde(default = "default_one")]
    pub target_floor: u32,
    pub item_id: String,
    pub item_label: String,
    pub item_description: String,
    #[serde(default = "default_one")]
    pub required_count: u32,
    #[serde(default)]
    pub source_kind: String,
    #[serde(default)]
    pub feature_label: String,
    #[serde(default)]
    pub feature_inspect: String,
    #[serde(default)]
    pub reward_gold: i32,
    #[serde(default)]
    pub reward_xp: u32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reward_item_id: Option<String>,
    #[serde(default)]
    pub lore_fact_id: String,
    #[serde(default)]
    pub lore_fact_topics: Vec<String>,
    #[serde(default)]
    pub lore_fact_statement: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DungeonRecoveryBountyDefinition {
    #[serde(default = "default_bounty_gold_base")]
    pub gold_base: i32,
    #[serde(default = "default_bounty_gold_per_floor")]
    pub gold_per_floor: i32,
    #[serde(default = "default_bounty_xp_base")]
    pub xp_base: u32,
    #[serde(default = "default_bounty_xp_per_floor")]
    pub xp_per_floor: u32,
}

impl Default for DungeonRecoveryBountyDefinition {
    fn default() -> Self {
        Self {
            gold_base: default_bounty_gold_base(),
            gold_per_floor: default_bounty_gold_per_floor(),
            xp_base: default_bounty_xp_base(),
            xp_per_floor: default_bounty_xp_per_floor(),
        }
    }
}

impl DungeonRecoveryBountyDefinition {
    pub fn gold_for_floor(&self, floor_number: u32) -> i32 {
        self.gold_base
            .saturating_add(self.gold_per_floor.saturating_mul(floor_number as i32))
            .max(0)
    }

    pub fn xp_for_floor(&self, floor_number: u32) -> u32 {
        self.xp_base
            .saturating_add(self.xp_per_floor.saturating_mul(floor_number))
    }
}

const fn default_bounty_gold_base() -> i32 {
    25
}

const fn default_bounty_gold_per_floor() -> i32 {
    15
}

const fn default_bounty_xp_base() -> u32 {
    20
}

const fn default_bounty_xp_per_floor() -> u32 {
    12
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DungeonDropDefinition {
    pub item_id: String,
    #[serde(default = "default_one")]
    pub min_floor: u32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max_floor: Option<u32>,
    #[serde(default = "default_one")]
    pub count: u32,
    #[serde(default = "default_full_chance")]
    pub chance_percent: u32,
}

impl DungeonDropDefinition {
    pub fn applies_to_floor(&self, floor: u32) -> bool {
        floor >= self.min_floor && self.max_floor.is_none_or(|maximum| floor <= maximum)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DungeonAidChoiceDefinition {
    pub id_prefix: String,
    pub story_flag_prefix: String,
    pub item_id: String,
    pub item_label: String,
    pub reward_gold: i32,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DungeonFallbackThemeDefinition {
    pub title: String,
    pub biome: String,
    pub summary: String,
    pub skirmisher: String,
    pub brute: String,
    pub caster: String,
    pub healer: String,
    pub guardian: String,
    pub relic: String,
    pub npc_id: String,
    pub npc_name: String,
    pub npc_inspect: String,
    pub npc_greeting: String,
    pub key_name: String,
    pub treasure_name: String,
    pub spring_name: String,
    pub primary_weakness: String,
    pub secondary_weakness: String,
    pub primary_resistance: String,
}

const fn default_one() -> u32 {
    1
}

const fn default_full_chance() -> u32 {
    100
}
