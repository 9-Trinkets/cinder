use super::Condition;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// What an item is for. Drives UI grouping; behavior itself stays in the
/// action/effect/hook layer so packs can repurpose any kind.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "snake_case")]
pub enum ItemKind {
    #[default]
    Misc,
    Weapon,
    Armor,
    Trinket,
    Potion,
    Key,
}

impl ItemKind {
    pub fn as_str(&self) -> &'static str {
        match self {
            ItemKind::Misc => "misc",
            ItemKind::Weapon => "weapon",
            ItemKind::Armor => "armor",
            ItemKind::Trinket => "trinket",
            ItemKind::Potion => "potion",
            ItemKind::Key => "key",
        }
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ItemDefinition {
    pub id: String,
    pub label: String,
    #[serde(default)]
    pub aliases: Vec<String>,
    pub description: String,
    /// Optional structured transcript lines shown when inspecting this item
    /// (e.g. prose framing + a styled `note` excerpt). When non-empty, used in
    /// place of `description` on inspect.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub inspect_lines: Vec<super::PackMessage>,
    #[serde(default)]
    pub kind: ItemKind,
    /// Equipment slots this item occupies when equipped (e.g. `["weapon"]`).
    /// One-handed items list a single slot; two-hand weapons list both hands
    /// (e.g. `["weapon", "off-hand"]`). Every slot must be declared in
    /// `settings.equipment_slots`; an empty list means not equippable.
    #[serde(default)]
    pub equip_slots: Vec<String>,
    /// Stat id → bonus applied while this item is equipped. Keys must
    /// reference stats declared by the pack.
    #[serde(default)]
    pub stat_bonuses: BTreeMap<String, i32>,
    /// Hook fired once per use when a `UseItem` action targets this item.
    /// Rules typically adjust actor stats (potions healing hp/mp).
    #[serde(default)]
    pub use_hook: String,
    /// Minutes the player is hidden from hostile actors after using this item.
    /// Zero means the item hides no one. Attacking ends it early.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub hides_player_minutes: u32,
    /// Hook fired when this item is equipped (once per equip). Rules can make
    /// lasting world changes, e.g. converting surviving tagged actors into
    /// followers.
    #[serde(default)]
    pub equip_hook: String,
    /// Prose shown in a room observation when this item lies loose there,
    /// in place of the generic "On the ground: {label}" line. Lets non-object
    /// room marks (e.g. chalk drawings) read as part of the room, not loot.
    #[serde(default)]
    pub look_description: String,
    /// Whether this item is a persistent room mark (e.g. a chalk sigil)
    /// rather than a portable object. Trace marks cannot be picked up via the
    /// generic `take <item>` command and, once created in a room, cannot be
    /// dropped or relocated there by the player.
    #[serde(default)]
    pub trace_mark: bool,
    /// Skills that receive 1 SP for the player whenever this item is placed in a room.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub placement_skills: Vec<String>,
    /// Whether placing this item in a room registers a temporary teleport anchor
    /// (or consumes the mark if placed on a permanent teleport room).
    #[serde(default, skip_serializing_if = "is_false")]
    pub teleport_anchor: bool,
    /// Whether completing a `actor.surrounded` conversion with this item spends
    /// it: the item is removed from the room where it was just placed and that
    /// placement stops converting further actors. Gives charm sigils their
    /// one-shot behavior.
    #[serde(default, skip_serializing_if = "is_false")]
    pub consumed_on_surround_conversion: bool,
    /// Hook fired when this item is placed in a room (e.g. via `trace` or `drop`).
    #[serde(default)]
    pub placement_hook: String,
    /// Whether executing `placement_hook` with this item spends it: the item is
    /// removed from the room where it was just placed. Gives spawn sigils their
    /// one-shot behavior.
    #[serde(default, skip_serializing_if = "is_false")]
    pub consumed_on_placement: bool,
    /// MP cost required to trace or cast this item.
    #[serde(default, skip_serializing_if = "is_zero_u32")]
    pub mp_cost: u32,
    /// Maximum active spawned instances allowed for this item.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max_active_instances: Option<usize>,
    /// Actor template id tracked for max active instances.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub spawn_template_id: String,
    /// Message key rendered when max active instances is reached.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub max_instances_message: String,
    /// Optional group name for mutually exclusive carryable items (e.g. `"book"`).
    /// Picking up an item in this group returns any other carried item from the
    /// same group to the current room.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub exclusive_group: String,
    /// Names a group this item is listed under (for example `journal`). The pack
    /// gives the group its heading in `ui_text.item_groups`; an item with no
    /// group is listed with the rest of what is carried.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub group: String,
    /// Free-form tags on the item (e.g. `"consumable"`, `"heal"`, `"repair"`).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub tags: Vec<String>,
    /// Optional custom label shown when offering the item in the use panel (e.g. "Tune Sniper Rifle").
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub use_label: Option<String>,
    /// Optional subtitle/hint shown in the use panel (e.g. "Restore 25 HP").
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub use_subtitle: Option<String>,
    /// Hazard/defense specification if this item can be armed or deployed into a room.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hazard: Option<ItemHazardDefinition>,
    /// XP awarded when this item is recycled or incinerated in a reclamation facility.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub recycle_xp: Option<u32>,
    /// Conditional overrides for recycle XP based on story progression.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub conditional_recycle_xp: Vec<ConditionalRecycleXp>,
    /// Base currency value when buying or selling this item at a merchant.
    /// Items without a value cannot be sold (e.g. quest or vault keys).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub value: Option<u32>,
}

/// Conditional XP awarded for recycling when specific story conditions hold.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ConditionalRecycleXp {
    /// Conditions required for this override to apply.
    #[serde(default)]
    pub when: Vec<Condition>,
    /// Amount of XP awarded when conditions hold.
    pub xp: u32,
}

/// When a room hazard item fires.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum HazardTriggerMode {
    /// Fires when a matching actor enters the room (or on deploy if matching actors are present).
    #[default]
    OnEnter,
    /// Fires on each background actor tick for matching actors sharing the room.
    OnTick,
}

/// Which actors a room hazard affects.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum HazardTargets {
    #[default]
    HostileLiving,
    AlliedLiving,
    AnyLiving,
}

/// Unified specification for room hazards: deployable traps (`on_enter`) and
/// periodic room effects (`on_tick`) placed in a room as items.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct ItemHazardDefinition {
    /// When the hazard triggers: `on_enter` (default) or `on_tick`.
    #[serde(default)]
    pub trigger: HazardTriggerMode,
    /// Which actors are affected (defaults to `hostile_living`).
    #[serde(default)]
    pub targets: HazardTargets,
    /// Optional target stat drained/damaged by this hazard (defaults to `combat.health_stat_id`,
    /// e.g. `"mp"` for a mana-siphoning floor hazard).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stat: Option<String>,
    /// Base damage dealt when triggered.
    #[serde(default)]
    pub damage: i32,
    /// Whether `on_enter` hits all matching actors in the room (AoE) or only the triggering actor.
    #[serde(default)]
    pub aoe: bool,
    /// Number of activations before the hazard item is consumed (`None` = unlimited).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub charges: Option<u32>,
    /// Optional skill id whose level scales damage/charges and receives SP on trigger.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub skill_id: Option<String>,
    /// Skill scaling parameter name supplying damage (defaults to `"damage"` when `skill_id` is set).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub damage_param: Option<String>,
    /// Skill scaling parameter name supplying max charges (defaults to `"charges"` when `skill_id` is set).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub charges_param: Option<String>,
    /// Skill proficiency (SP) awarded to the player when this hazard fires.
    #[serde(default, skip_serializing_if = "is_zero_u32")]
    pub sp_reward: u32,
    /// UI command verb when deployed from inventory: "arm", "deploy", etc. (defaults to "use").
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub verb: Option<String>,
    /// UI subtitle shown in action bar / menus.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ui_subtitle: Option<String>,
    /// Message key or template when deployed/armed in a room.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub arm_message: Option<String>,
    /// Message key or template when triggered in the player's room.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub trigger_message: Option<String>,
    /// Message key or template when triggered on deploy with hostiles already present.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ambient_trigger_message: Option<String>,
    /// Message key or template when an AoE blast hits multiple targets.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub aoe_blast_message: Option<String>,
    /// Message key or template when seen remotely from an overlook room.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub overlook_message: Option<String>,
    /// Message key or template when heard/felt remotely from a distant room.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub distant_message: Option<String>,
    /// Message key or template when charges are exhausted in the player's room.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub depleted_message: Option<String>,
    /// Optional message key prefix for offscreen spatial cues (`{prefix}_adjacent`,
    /// `{prefix}_adjacent_kill`, `{prefix}_adjacent_boss`, `{prefix}_adjacent_depleted`,
    /// `{prefix}_distant_kill`, `{prefix}_distant_boss`, `{prefix}_distant_depleted`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cue_prefix: Option<String>,
}

impl ItemDefinition {
    pub fn is_equippable(&self) -> bool {
        !self.equip_slots.is_empty()
    }

    /// Slots this item occupies while equipped.
    pub fn occupied_slots(&self) -> &[String] {
        &self.equip_slots
    }

    pub fn is_takeable(&self) -> bool {
        !self.trace_mark
    }
}

fn is_false(value: &bool) -> bool {
    !*value
}

fn is_zero(value: &u32) -> bool {
    *value == 0
}

fn is_zero_u32(value: &u32) -> bool {
    *value == 0
}

#[cfg(test)]
mod tests {
    use super::ItemDefinition;

    #[test]
    fn two_hand_weapons_use_the_list_form() {
        let item: ItemDefinition = serde_json::from_str(
            r#"{"id":"x","label":"x","description":"","equip_slots":["weapon","off-hand"]}"#,
        )
        .unwrap();
        assert_eq!(
            item.occupied_slots(),
            &["weapon".to_string(), "off-hand".to_string()]
        );
    }

    #[test]
    fn empty_equipment_is_not_equippable() {
        let item: ItemDefinition =
            serde_json::from_str(r#"{"id":"x","label":"x","description":""}"#).unwrap();
        assert!(!item.is_equippable());
    }
}
