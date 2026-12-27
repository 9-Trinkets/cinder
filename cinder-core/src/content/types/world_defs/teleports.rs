use super::super::Condition;
use serde::{Deserialize, Serialize};

/// Pack-declared teleport network. The core engine implements the generic
/// teleport mechanic (resolution, movement, chalk anchors); which destinations
/// are *permanent* anchors vs *temporary* chalk anchors is content-defined.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct TeleportNetworkDefinition {
    /// Maximum number of temporary chalk anchors a player may hold at once.
    /// `None` uses the engine default. Set to `0` to disable chalk anchors.
    #[serde(default)]
    pub max_chalk_anchors: Option<usize>,
    /// Optional flat MP cost for traveling via this network. `None` uses the
    /// default trace-discounted teleport cost; `Some(0)` makes travel free.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mp_cost: Option<u32>,
    /// Skills whose `mp_discount` scaling parameter reduces teleport travel
    /// cost. The largest available discount is applied.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub cost_skills: Vec<String>,
    /// Anchors that stay active once armed; resolved before chalk anchors.
    #[serde(default)]
    pub permanent_anchors: Vec<TeleportAnchorDefinition>,
}

/// A permanent teleport anchor. It is only available while its `when`
/// conditions hold (set by pack content, e.g. a `player.moved` hook or
/// hydrated dungeon floors).
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TeleportAnchorDefinition {
    /// Destination room id.
    pub room_id: String,
    /// Conditions that must hold for the anchor to be available.
    #[serde(default)]
    pub when: Vec<Condition>,
    /// Title shown in the travel panel.
    #[serde(default)]
    pub title: String,
    /// Optional secondary label shown beneath the title in the travel panel.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub subtitle: Option<String>,
    /// Optional group heading in the travel panel. When omitted, permanent
    /// anchors default to `"permanent"` while chalk anchors are enabled.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub group: Option<String>,
    /// Extra names a player may use to target this anchor.
    #[serde(default)]
    pub aliases: Vec<String>,
    /// Optional dungeon floor number entered by traveling to this anchor.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub floor_number: Option<u32>,
}
