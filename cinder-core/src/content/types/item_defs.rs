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
    #[serde(alias = "consumable")]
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

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum ConsumableKind {
    Eat,
    Drink,
    Consume,
    VideoClip,
}

/// What using up an item does. An item with this is a consumable: it is eaten,
/// drunk, consumed or watched where it is, and is not carried off.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ConsumableSpec {
    pub kind: ConsumableKind,
    #[serde(default)]
    pub hunger_recovery: u32,
    #[serde(default)]
    pub stamina_recovery: u32,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ItemDefinition {
    pub id: String,
    pub label: String,
    #[serde(default)]
    pub aliases: Vec<String>,
    pub description: String,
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
    /// Present for items that are used up in place (food, drink, clips).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub consumable: Option<ConsumableSpec>,
    /// Names a group this item is listed under (for example `journal`). The pack
    /// gives the group its heading in `ui_text.item_groups`; an item with no
    /// group is listed with the rest of what is carried.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub group: String,
    /// Free tags, matched against an actor's `required_consumable_tags`.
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

/// Specification for deployable traps, barriers, or hazards placed in a room.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ItemHazardDefinition {
    /// Damage dealt to hostiles when triggered.
    #[serde(default)]
    pub damage: i32,
    /// Whether triggering hits all hostiles in the room (AoE) or just the triggering actor.
    #[serde(default)]
    pub aoe: bool,
    /// Number of hits before the hazard item is consumed (default 1 for single-use mines).
    #[serde(default = "default_durability")]
    pub durability: u32,
    /// Lingering duration in turns (e.g. 4 for fire patch).
    #[serde(default)]
    pub linger_turns: Option<u32>,
    /// UI command verb: "arm", "deploy", "throw" (defaults to "use").
    #[serde(default)]
    pub verb: Option<String>,
    /// UI subtitle shown in action bar / menus.
    #[serde(default)]
    pub ui_subtitle: Option<String>,
    /// Message key or template when deployed/armed in room.
    #[serde(default)]
    pub arm_message: Option<String>,
    /// Message key or template when triggered by an entering hostile.
    #[serde(default)]
    pub trigger_message: Option<String>,
    /// Message key or template when triggered with ambient hostiles already present.
    #[serde(default)]
    pub ambient_trigger_message: Option<String>,
    /// Message key or template when AoE blast hits multiple hostiles.
    #[serde(default)]
    pub aoe_blast_message: Option<String>,
    /// Message key or template when echo is heard remotely.
    #[serde(default)]
    pub remote_echo_message: Option<String>,
    /// Message key or template when seen remotely from high vantage point (e.g. watchtower).
    #[serde(default)]
    pub remote_watchtower_message: Option<String>,
    /// Damage dealt to hostiles entering/standing in lingering hazard per turn.
    #[serde(default)]
    pub linger_damage: Option<i32>,
    /// Message key or template when a lingering hazard damages hostiles in the player's room.
    #[serde(default)]
    pub linger_tick_message: Option<String>,
    /// Message key or template when a lingering hazard damages hostiles visible from an overlook room.
    #[serde(default)]
    pub linger_tick_overlook_message: Option<String>,
    /// Message key or template when a lingering hazard expires in the player's room.
    #[serde(default)]
    pub linger_expire_message: Option<String>,
    /// Message key or template when a lingering hazard expires visible from an overlook room.
    #[serde(default)]
    pub linger_expire_overlook_message: Option<String>,
    /// Message key or template when durability is exhausted / broken.
    #[serde(default)]
    pub depleted_message: Option<String>,
}

fn default_durability() -> u32 {
    1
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
        !self.trace_mark && self.consumable.is_none()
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
