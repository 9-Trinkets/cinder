use super::super::Condition;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

fn is_false(value: &bool) -> bool {
    !*value
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RoomExitDefinition {
    pub room_id: String,
    pub label: String,
    #[serde(default)]
    pub aliases: Vec<String>,
    /// Optional label shown in the room-switch menu in place of the
    /// destination room title. When absent the room title is used.
    #[serde(default)]
    pub menu_label: Option<String>,
    /// Conditions that must hold for this exit to be visible to and
    /// traversable by the player. Until they do the exit is hidden from the
    /// room's prose, the room-switch menu, and `move` resolution.
    ///
    /// Gated exits are also treated as *non*-connectors by the room graph
    /// (`adjacent_room_ids` / `reachable_room_ids`): revealing them lets the
    /// player cross, but the two sides remain separate boards for NPC activity,
    /// so the destination level only comes alive once the player is on it.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub when: Vec<Condition>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RoomDefinition {
    pub id: String,
    pub title: String,
    pub summary: String,
    pub inspect_text: String,
    /// Whether this room is an elevated vantage point / overlook from which the
    /// player can visually observe remote room hazards and lingering effects.
    #[serde(default)]
    pub overlook: bool,
    /// When true, hostile roaming actors will not wander into this room (e.g.,
    /// safe waystone landings or sheltered camps).
    #[serde(default, skip_serializing_if = "is_false")]
    pub safe: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub floor: Option<String>,
    pub features: Vec<RoomFeatureDefinition>,
    pub exits: Vec<RoomExitDefinition>,
    /// Conditional description overrides, checked in order; the first whose
    /// condition matches the current world state replaces the room's
    /// `summary`/`inspect_text`. Keeps prose fresh as the world changes (e.g.
    /// the throne room reads differently after its king falls).
    #[serde(default)]
    pub descriptions: Vec<RoomDescriptionOverride>,
    /// Loose items lying in the room when play starts (item id → count), which
    /// the player can pick up with Take.
    #[serde(default)]
    pub items: BTreeMap<String, u32>,
}

impl Default for RoomDefinition {
    fn default() -> Self {
        Self {
            id: String::new(),
            title: String::new(),
            summary: String::new(),
            inspect_text: String::new(),
            overlook: false,
            safe: false,
            floor: None,
            features: Vec::new(),
            exits: Vec::new(),
            descriptions: Vec::new(),
            items: BTreeMap::new(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RoomDescriptionOverride {
    /// This override replaces the room's text once every condition holds. An
    /// override with no conditions never applies.
    #[serde(default)]
    pub when: Vec<Condition>,
    pub summary: String,
    pub inspect_text: String,
}

/// What a feature reads like while its conditions hold, such as a lamp that
/// is dim. The first description whose conditions hold may replace its visible
/// label and replaces `inspect_text`.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FeatureDescription {
    #[serde(default)]
    pub when: Vec<Condition>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub label: Option<String>,
    pub inspect_text: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct RoomFeatureDefinition {
    pub id: String,
    pub label: String,
    #[serde(default)]
    pub aliases: Vec<String>,
    /// Stable facts supplied to dialogue grounding when this feature is
    /// discussed. Keep floor-specific atmosphere in `inspect_text`.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub grounding_facts: Vec<String>,
    /// Items this feature holds, item id → how many are there when play starts.
    /// The player can take them (unless the item is a consumable, which is used
    /// in place), and a count of zero marks an item that belongs here and shows
    /// up once something puts it there.
    #[serde(default)]
    pub items: BTreeMap<String, u32>,
    /// How the feature's items are listed when it is inspected, with `{items}`
    /// and `{feature_label}`. Empty uses the pack's `feature_items` line.
    #[serde(default)]
    pub items_text: String,
    pub inspect_text: String,
    /// The states this feature can be in, such as `off`, `dim`, `bright`. Empty
    /// for a feature that is only looked at.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub states: Vec<String>,
    /// The state it starts in. Defaults to the first declared state.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub state: String,
    /// Descriptions that replace `inspect_text` while their conditions hold.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub descriptions: Vec<FeatureDescription>,
    /// Authored choices about this feature, offered in the Do panel.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub interactions: Vec<super::super::Interaction>,
    /// Whether hostiles in the room can target and damage this feature.
    #[serde(default)]
    pub attackable: bool,
    /// Optional conditions that must hold for the feature to be attackable.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub attackable_when: Option<Vec<crate::content::types::Condition>>,
    /// Starting structural integrity / health of this feature.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub integrity: Option<i32>,
    /// Maximum structural integrity when fully repaired (defaults to 100 or integrity if greater).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max_integrity: Option<i32>,
    /// Damage reduction applied to incoming attacks against this feature.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub defense: Option<i32>,
    /// When another feature shares this feature's integrity (e.g. "room/feature").
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub shared_integrity_feature: String,
    /// Effects executed when this feature's integrity drops to 0.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub on_destroyed: Vec<super::super::WorldEffect>,
    /// Optional recycler configuration if this feature accepts items for recycling/incineration.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub recycler: Option<FeatureRecyclerDefinition>,
    /// Whether this feature acts as a dynamic Guild Commission Board exposing
    /// posted dungeon quests for browsing and one-click acceptance.
    #[serde(default, skip_serializing_if = "is_false")]
    pub quest_board: bool,
}

/// Declarative specification for features that recycle, scrap, or incinerate items.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FeatureRecyclerDefinition {
    /// Action verb for menu options (e.g. "Feed", "Recycle", "Scrap", "Offer").
    #[serde(default = "default_recycler_verb")]
    pub verb: String,
    /// Custom title for the batch recycling option (e.g. "Feed all husks into furnace").
    #[serde(default)]
    pub batch_label: Option<String>,
    /// Optional template for individual item options (e.g. "Feed {item} into furnace").
    #[serde(default)]
    pub item_label_template: Option<String>,
    /// Tags of items accepted by this recycler (e.g. `["husk", "bio_waste", "scrap"]`).
    #[serde(default)]
    pub accepted_tags: Vec<String>,
    /// Interaction ID for batch recycling (defaults to "recycle_all").
    #[serde(default = "default_batch_interaction_id")]
    pub batch_interaction_id: String,
    /// Message key for the batch narration.
    #[serde(default)]
    pub batch_narration_key: Option<String>,
    /// Message key for the speaker/system reward announcement.
    #[serde(default)]
    pub reward_speech_key: Option<String>,
    /// Speaker actor ID for the reward announcement (e.g. "loudspeaker_klaxon").
    #[serde(default)]
    pub reward_speaker: Option<String>,
    /// Message key when player has no recyclable items.
    #[serde(default)]
    pub empty_narration_key: Option<String>,
    /// Optional objective completion signals emitted upon batch recycling.
    #[serde(default)]
    pub completion_signals: Vec<String>,
}

fn default_recycler_verb() -> String {
    "Recycle".to_string()
}

fn default_batch_interaction_id() -> String {
    "recycle_all".to_string()
}

impl RoomFeatureDefinition {
    /// The state this feature starts in.
    pub fn initial_state(&self) -> &str {
        if self.state.is_empty() {
            self.states.first().map(String::as_str).unwrap_or("")
        } else {
            &self.state
        }
    }
}
