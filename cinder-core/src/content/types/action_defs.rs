use super::{
    BeatObjectiveProgressRef, CommandEffect, CommandInputMode, CommandOutcomeMode,
    CommandTargetMode, Condition, ConsumableKind, ItemStorageTarget, PlayerCommandTargetMode,
};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ActionAvailability {
    /// Conditions that must all hold for the action to be available, such as
    /// `warden_defeated`, `!zayd_rescued` or `here:trace_mark`.
    #[serde(default)]
    pub when: Vec<Condition>,
    /// Number of player turns that must elapse after using this action before
    /// it can be used again.
    #[serde(default)]
    pub cooldown_turns: u32,
    #[serde(default)]
    pub allowed_rooms: Vec<String>,
    #[serde(default)]
    pub available_during: Vec<String>,
    #[serde(default)]
    pub required_objective_progress: Vec<BeatObjectiveProgressRef>,
    #[serde(default)]
    pub blocked_by_objective_progress: Vec<BeatObjectiveProgressRef>,
    #[serde(default)]
    pub requires_item: Option<String>,
    #[serde(default)]
    pub requires_item_storage: ActionItemStorageTarget,
    #[serde(default)]
    pub requires_any: Vec<String>,
    #[serde(default)]
    pub requires_any_storage: ActionItemStorageTarget,
    #[serde(default)]
    pub consumes_any: Vec<String>,
    #[serde(default)]
    pub consumes_any_storage: ActionItemStorageTarget,
    #[serde(default)]
    pub consumes_item: Option<String>,
    #[serde(default)]
    pub consumes_item_storage: ActionItemStorageTarget,
    /// Optional conditions whose satisfaction reduces cooldown.
    #[serde(default)]
    pub cooldown_reduction_when: Vec<Condition>,
    /// Number of turns by which cooldown is reduced when reduction conditions hold.
    #[serde(default)]
    pub cooldown_reduction_turns: u32,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum ActionItemStorageTarget {
    #[default]
    PlayerInventory,
    CurrentRoom,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ActionUi {
    #[serde(default = "default_true")]
    pub bar: bool,
    #[serde(default)]
    pub overflow: bool,
    #[serde(default)]
    pub panel: Option<String>,
    #[serde(default)]
    pub panel_config: Option<PanelConfig>,
    #[serde(default)]
    pub group: String,
    #[serde(default)]
    pub sort_order: usize,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub shortcut: Option<u8>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct PanelConfig {
    #[serde(default)]
    pub title: String,
    #[serde(default)]
    pub prompt: String,
    #[serde(default)]
    pub data_source: PanelDataSource,
    #[serde(default)]
    pub on_select: PanelSelectAction,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub layout: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
#[derive(Default)]
pub enum PanelDataSource {
    #[default]
    ActorsInRoom,
    Exits,
    Features,
    CraftableItems,
    /// Loose items lying in the current room, each picked up via the generic
    /// `take <item>` command.
    LooseRoomItems,
    /// The player's droppable inventory items (not currently equipped), each
    /// dropped via the generic `drop <item>` command.
    InventoryItems,
    /// Actors the player can follow or stop following.
    FollowActors,
    /// Known spatial anchors (permanent platforms and active chalk anchors).
    TeleportAnchors,
    /// Interactions of the actors in the room, each chosen via
    /// `say <actor>:<interaction>`.
    ActorInteractions,
    /// Interactions of the features in the room, each chosen via
    /// `do <feature>:<interaction>`.
    FeatureInteractions,
    /// Spotted living hostiles at range across visible approach rooms.
    RangedTargets,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
#[derive(Default)]
pub enum PanelSelectAction {
    #[default]
    ExecuteCommand,
    PrefillInput,
}

fn default_true() -> bool {
    true
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ActionNpc {
    #[serde(default)]
    pub prompt_verb: String,
    #[serde(default)]
    pub prompt_reply_verb: String,
    #[serde(default = "default_true")]
    pub visible_by_default: bool,
    #[serde(default)]
    pub actor_scope: Option<Vec<String>>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ActionContentEvent {
    #[serde(default)]
    pub id: String,
    #[serde(default)]
    pub event_text: String,
    #[serde(default)]
    pub player_event_text: String,
    #[serde(default)]
    pub target_player_event_text: String,
    #[serde(default)]
    pub hook_id: String,
    #[serde(default)]
    pub signals: Vec<String>,
    #[serde(default)]
    pub open_menu: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ActionPlayerInput {
    #[serde(default)]
    pub payload_key: String,
    #[serde(default)]
    pub required: bool,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ActionPlayerCommand {
    #[serde(default)]
    pub target_mode: PlayerCommandTargetMode,
    #[serde(default)]
    pub usage: String,
    #[serde(default)]
    pub example: String,
    #[serde(default)]
    pub advances_time: bool,
    #[serde(default)]
    pub input: Option<ActionPlayerInput>,
    /// Optional engine-kind tag (e.g. `"teleport"`) used to route the
    /// command to a dedicated engine planner instead of matching by id.
    #[serde(default)]
    pub kind: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ActionItemCreation {
    #[serde(default)]
    pub creates_item: String,
    #[serde(default)]
    pub creates_item_story_var: String,
    /// Optional item-id template for target-derived creation. The supported
    /// placeholder is `{target_actor_id}`.
    #[serde(default)]
    pub creates_item_target_template: String,
    #[serde(default)]
    pub craftable_items: Vec<String>,
    /// Optional story variable that must be set (truthy) before each craftable
    /// item id becomes available to the player. Items with no entry are always
    /// available. Used to gate a trace-craftable item behind learning it.
    #[serde(default)]
    pub craftable_item_gates: BTreeMap<String, Vec<Condition>>,
    #[serde(default)]
    pub storage: ActionItemStorageTarget,
}

impl ActionItemCreation {
    pub fn resolve_target_item_id(&self, target_actor_id: Option<&str>) -> String {
        let Some(target_actor_id) = target_actor_id else {
            return self.creates_item.clone();
        };
        if !self.creates_item_target_template.is_empty() {
            return self
                .creates_item_target_template
                .replace("{target_actor_id}", target_actor_id);
        }
        self.creates_item.clone()
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ActionDefinition {
    pub id: String,
    /// Skill required to invoke this action.
    #[serde(default)]
    pub skill_id: String,
    #[serde(default)]
    pub command: String,
    #[serde(default)]
    pub label: String,
    #[serde(default)]
    pub group: String,

    // Player input
    #[serde(default)]
    pub phrases: Vec<String>,
    #[serde(default)]
    pub player_enabled: bool,

    // Behavior
    #[serde(default)]
    pub target_mode: CommandTargetMode,
    /// A fixed destination room for a `MoveActor` action, overriding any
    /// player-chosen exit. Used for scripted transitions like descending a
    /// ladder to another level.
    #[serde(default)]
    pub destination_room_id: String,
    #[serde(default)]
    pub outcome_mode: CommandOutcomeMode,
    #[serde(default)]
    pub input_mode: CommandInputMode,
    #[serde(default)]
    pub consumable_kind: Option<ConsumableKind>,
    #[serde(default)]
    pub effects: Vec<CommandEffect>,
    /// Item this action operates on, when the action has the `DropItem`,
    /// `PickUpItem`, `EquipItem`, `UnequipItem`, or `UseItem` effects.
    #[serde(default)]
    pub item_id: String,
    #[serde(default)]
    pub event_text: String,
    #[serde(default)]
    pub player_event_text: String,
    #[serde(default)]
    pub target_player_event_text: String,
    #[serde(default)]
    pub hook_id: String,
    #[serde(default)]
    pub content_event: Option<ActionContentEvent>,
    #[serde(default)]
    pub player_command: Option<ActionPlayerCommand>,
    #[serde(default)]
    pub item_creation: Option<ActionItemCreation>,
    #[serde(default)]
    pub item_consumer: ActionItemConsumerTarget,

    // Availability
    #[serde(default)]
    pub available: ActionAvailability,

    // UI
    #[serde(default)]
    pub ui: ActionUi,

    // NPC
    #[serde(default)]
    pub npc: Option<ActionNpc>,

    #[serde(default)]
    pub sets_objective_progress: Vec<BeatObjectiveProgressRef>,
    #[serde(default)]
    pub clears_objective_progress: Vec<BeatObjectiveProgressRef>,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "snake_case")]
pub enum ActionItemConsumerTarget {
    #[default]
    None,
    Player,
    FirstActorInRoom,
}

impl From<ActionItemStorageTarget> for ItemStorageTarget {
    fn from(v: ActionItemStorageTarget) -> Self {
        match v {
            ActionItemStorageTarget::PlayerInventory => ItemStorageTarget::PlayerInventory,
            ActionItemStorageTarget::CurrentRoom => ItemStorageTarget::CurrentRoom,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ActionVerbKind {
    Take,
    Give,
    Drop,
    Equip,
    Unequip,
    Use,
    Authored,
}

impl ActionDefinition {
    pub fn has_effect(&self, effect: CommandEffect) -> bool {
        self.effects.contains(&effect)
    }

    pub fn has_any_effect(&self, effects: &[CommandEffect]) -> bool {
        effects.iter().any(|effect| self.has_effect(*effect))
    }

    pub fn verb_kind(&self) -> ActionVerbKind {
        if self.matches_item_verb("take", CommandEffect::PickUpItem) {
            ActionVerbKind::Take
        } else if self.id == "give" {
            ActionVerbKind::Give
        } else if self.matches_item_verb("drop", CommandEffect::DropItem) {
            ActionVerbKind::Drop
        } else if self.matches_item_verb("equip", CommandEffect::EquipItem) {
            ActionVerbKind::Equip
        } else if self.matches_item_verb("unequip", CommandEffect::UnequipItem) {
            ActionVerbKind::Unequip
        } else if self.matches_item_verb("use", CommandEffect::UseItem) {
            ActionVerbKind::Use
        } else {
            ActionVerbKind::Authored
        }
    }

    fn matches_item_verb(&self, id: &str, effect: CommandEffect) -> bool {
        (self.id == id || self.has_effect(effect)) && self.item_id.is_empty()
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ActionsDefinition {
    #[serde(default)]
    pub actions: Vec<ActionDefinition>,
}

#[cfg(test)]
mod tests {
    use super::ActionItemCreation;

    #[test]
    fn rejects_removed_target_item_compatibility_flag() {
        let error = serde_json::from_str::<ActionItemCreation>(
            r#"{"creates_item_resolve_from_target":true}"#,
        )
        .unwrap_err();

        assert!(
            error
                .to_string()
                .contains("creates_item_resolve_from_target")
        );
    }
}
