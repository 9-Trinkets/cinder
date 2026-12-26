use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "snake_case")]
pub enum CommandOutcomeMode {
    #[default]
    Event,
    Dialogue,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "snake_case")]
pub enum CommandInputMode {
    #[default]
    None,
    FreeformText,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum CommandEffect {
    ObserveRoom,
    MoveActor,
    ObserveFeature,
    ObserveActor,
    RememberInRoom,
    RememberWithTargetActor,
    FollowActor,
    DropItem,
    PickUpItem,
    AttackTarget,
    /// Moves one unit of the action's item from the player's inventory into
    /// its equipment slot (replacing anything there, which returns to the
    /// inventory) and applies its stat bonuses via effective stat reads.
    EquipItem,
    /// Returns the action's item from its equipment slot to the inventory.
    UnequipItem,
    /// Consumes one unit of the action's item from the inventory and fires
    /// the item's `use_hook` content rule (e.g. a potion healing hp).
    UseItem,
    /// Plays an interaction, an authored choice about an actor or a feature,
    /// chosen from the Talk or Do panel.
    UseInteraction,
    /// Casts a player-owned spell or active martial skill (`cast <skill> [target]`).
    CastSkill,
    /// Purchases an item from a merchant in the current room (`buy <item>`).
    BuyItem,
    /// Sells one or all unequipped copies of an item to a merchant in the current room (`sell [all] <item>`).
    SellItem,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "snake_case")]
pub enum PlayerCommandTargetMode {
    #[default]
    None,
    RoomReference,
    ActorReference,
    FirstActorInRoom,
    ActorOrFeatureReference,
    RangedActorReference,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "snake_case")]
pub enum ItemStorageTarget {
    #[default]
    PlayerInventory,
    CurrentRoom,
}
