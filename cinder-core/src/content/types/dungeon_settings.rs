use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// All supported dynamic quest archetype identifiers for dungeon floor rolls.
pub const QUEST_ARCHETYPES: &[&str] = &[
    "investigate_site",
    "deliver_parcel",
    "retrieve_memento",
    "avenge_foe",
    "gather_flora",
    "gather_monster_drop",
];

/// Declarative dungeon configuration for packs with AI-generated vertical floors.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct DungeonSettingsDefinition {
    /// Nonempty template opts new games into independent opening campaign generation.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub campaign_template: String,
    /// Pack-authored alternatives used when the Campaign Designer is unavailable.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub fallback_campaigns: Vec<crate::engine::campaign::CampaignCharter>,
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
    /// Configurable randomization weights for floor quest counts, quest
    /// archetypes, and new NPC introductions.
    #[serde(default)]
    pub generation: DungeonGenerationConfig,
}

/// Configurable randomization weights for dungeon floor quests and NPCs.
/// Quest archetype weights are keyed by archetype id so they can be tuned
/// per pack or dynamically adjusted over time based on player selections.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DungeonGenerationConfig {
    /// Relative weights for rolling 0, 1, or 2 quests on a newly generated floor.
    /// Defaults to `[1, 1, 1]` (uniform 1/3 chance for 0, 1, or 2).
    #[serde(default = "default_quest_count_weights")]
    pub quest_count_weights: [u32; 3],
    /// Relative weights per quest archetype id (`investigate_site`,
    /// `deliver_parcel`, `retrieve_memento`, `avenge_foe`, `gather_flora`,
    /// `gather_monster_drop`). Omitted archetypes default to `100`; setting `0`
    /// disables an archetype.
    #[serde(default = "default_quest_archetype_weights")]
    pub quest_archetype_weights: BTreeMap<String, u32>,
    /// Relative weights per non-combat NPC profile id (e.g. `delver_spellblade`,
    /// `delver_vanguard`, `delver_cleric`, `delver_arcanist`, `merchant`).
    /// Omitted profile ids default to `100` (even chance across all eligible
    /// pack profiles); setting `0` disables a profile.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub npc_profile_weights: BTreeMap<String, u32>,
    /// Numerator of the probability of introducing a brand-new NPC on a floor
    /// (default `1` out of `3`).
    #[serde(default = "default_one")]
    pub new_npc_chance_numerator: u32,
    /// Denominator of the probability of introducing a brand-new NPC on a floor
    /// (default `3`).
    #[serde(default = "default_three")]
    pub new_npc_chance_denominator: u32,
}

impl Default for DungeonGenerationConfig {
    fn default() -> Self {
        Self {
            quest_count_weights: default_quest_count_weights(),
            quest_archetype_weights: default_quest_archetype_weights(),
            npc_profile_weights: BTreeMap::new(),
            new_npc_chance_numerator: default_one(),
            new_npc_chance_denominator: default_three(),
        }
    }
}

impl DungeonGenerationConfig {
    pub const DEFAULT_ARCHETYPE_WEIGHT: u32 = 100;

    /// Effective relative weight for `archetype`, falling back to
    /// [`Self::DEFAULT_ARCHETYPE_WEIGHT`] when omitted from the map.
    pub fn weight_for_archetype(&self, archetype: &str) -> u32 {
        self.quest_archetype_weights
            .get(archetype)
            .copied()
            .unwrap_or(Self::DEFAULT_ARCHETYPE_WEIGHT)
    }

    /// Effective relative weight for a non-combat NPC `profile_id`, falling
    /// back to [`Self::DEFAULT_ARCHETYPE_WEIGHT`] when omitted from the map.
    pub fn weight_for_npc_profile(&self, profile_id: &str) -> u32 {
        self.npc_profile_weights
            .get(profile_id)
            .copied()
            .unwrap_or(Self::DEFAULT_ARCHETYPE_WEIGHT)
    }
}

const fn default_quest_count_weights() -> [u32; 3] {
    [1, 1, 1]
}

fn default_quest_archetype_weights() -> BTreeMap<String, u32> {
    QUEST_ARCHETYPES
        .iter()
        .map(|&id| {
            (
                id.to_string(),
                DungeonGenerationConfig::DEFAULT_ARCHETYPE_WEIGHT,
            )
        })
        .collect()
}

const fn default_three() -> u32 {
    3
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
