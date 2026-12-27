use super::{
    CommandEffect, CommandInputMode, CommandOutcomeMode, Condition, ItemStorageTarget,
    PlayerCommandTargetMode,
};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ActionAvailability {
    /// Conditions that must all hold for the action to be available, such as
    /// `warden_defeated`, `!zayd_rescued`, `item:magic-chalk`, `room:watchtower_top`,
    /// or `here:trace_mark`.
    #[serde(default)]
    pub when: Vec<Condition>,
    /// Number of player turns that must elapse after using this action before
    /// it can be used again.
    #[serde(default)]
    pub cooldown_turns: u32,
    /// Optional conditions whose satisfaction reduces cooldown.
    #[serde(default)]
    pub cooldown_reduction_when: Vec<Condition>,
    /// Number of turns by which cooldown is reduced when reduction conditions hold.
    #[serde(default)]
    pub cooldown_reduction_turns: u32,
}

/// UI surface where an action can appear.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Hash)]
#[serde(rename_all = "snake_case")]
pub enum ActionSurface {
    /// Bottom quick-action bar.
    Bar,
    /// `…` overflow / more-actions drawer.
    Overflow,
    /// Contextual inline controls in the sidebar (room items, inventory, equipped).
    Sidebar,
}

/// Semantic visual tone for action buttons (replaces English string matching).
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "snake_case")]
pub enum ActionTone {
    #[default]
    Neutral,
    Observe,
    Move,
    Combat,
    Social,
    Craft,
    Item,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ActionUi {
    /// Surfaces where this action is offered. Empty means hidden (typed command
    /// only, or embedded inside another panel).
    #[serde(default)]
    pub surfaces: Vec<ActionSurface>,
    /// Sort priority within each surface (lower values appear first).
    #[serde(default)]
    pub order: usize,
    /// Optional keyboard shortcut (1–9) when displayed on the Bar.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub shortcut: Option<u8>,
    /// Semantic button styling tone.
    #[serde(default)]
    pub tone: ActionTone,
    /// Optional panel identifier override when different from `action.id`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub panel: Option<String>,
    /// Configuration for the picker panel opened by this action.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub panel_config: Option<PanelConfig>,
}

impl ActionUi {
    pub fn has_surface(&self, surface: ActionSurface) -> bool {
        self.surfaces.contains(&surface)
    }

    /// Panel key for this action: explicit `panel` if set, otherwise `action_id`
    /// whenever `panel_config` is present.
    pub fn panel_key<'a>(&'a self, action_id: &'a str) -> Option<&'a str> {
        if let Some(panel) = self.panel.as_deref() {
            Some(panel)
        } else if self.panel_config.is_some() {
            Some(action_id)
        } else {
            None
        }
    }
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
    /// Room exits, player movement actions, and authored interactions that
    /// move the player.
    MovementOptions,
    /// Authored feature interactions whose effects move the player.
    MovementInteractions,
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
    /// Actors and features in the room that the player can interact with.
    InteractionTargets,
    /// Player-owned combat, magic, and craft skills.
    Skills,
    /// Contextual actions for carried and equipped items.
    ItemActions,
    /// Interactions of the features in the room, each chosen via
    /// `do <feature>:<interaction>`.
    FeatureInteractions,
    /// Spotted living hostiles at range across visible approach rooms.
    RangedTargets,
    /// Castable spells and active martial skills owned by the player.
    CastableSkills,
    /// Merchant buy/sell shop panel when a merchant actor is in the current room.
    Shop,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
#[derive(Default)]
pub enum PanelSelectAction {
    #[default]
    ExecuteCommand,
    PrefillInput,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ActionPlayerInput {
    #[serde(default)]
    pub required: bool,
}

/// Engine planner used for an authored player command.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ActionPlayerCommandKind {
    /// Use the action's authored effects, dialogue mode, or generic content
    /// command planning.
    #[default]
    Standard,
    Teleport,
    Erase,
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
    /// Dedicated engine planner used instead of matching by action id.
    #[serde(default)]
    pub kind: ActionPlayerCommandKind,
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
    pub storage: ItemStorageTarget,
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
    /// Single logical group used by both the Overflow drawer and `help`.
    #[serde(default)]
    pub group: String,

    // Player input
    #[serde(default)]
    pub phrases: Vec<String>,
    #[serde(default)]
    pub player_enabled: bool,

    // Behavior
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
    pub player_command: Option<ActionPlayerCommand>,
    #[serde(default)]
    pub item_creation: Option<ActionItemCreation>,

    // Availability
    #[serde(default)]
    pub available: ActionAvailability,

    // UI
    #[serde(default)]
    pub ui: ActionUi,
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
    use super::{ActionItemCreation, ActionPlayerCommand, ActionPlayerCommandKind};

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

    #[test]
    fn player_command_kind_deserializes_known_planners_and_rejects_unknown_ones() {
        let teleport =
            serde_json::from_str::<ActionPlayerCommand>(r#"{"kind":"teleport"}"#).unwrap();
        assert_eq!(teleport.kind, ActionPlayerCommandKind::Teleport);

        let error =
            serde_json::from_str::<ActionPlayerCommand>(r#"{"kind":"missing"}"#).unwrap_err();
        assert!(error.to_string().contains("unknown variant"));
    }
}
