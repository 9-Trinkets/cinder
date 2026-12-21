pub use super::text_defs::{
    ShellMenuDefinition, ShellMenuItem, SystemTextDefinition, UiTextDefinition,
};

use serde_json::Value;
use std::collections::{BTreeMap, HashMap};

mod messages;
pub use messages::{PackMessage, PackMessageVoice};

mod settings;
pub use settings::{
    BulkTakeGroupDefinition, ContentSettingsDefinition, SidebarDefinition,
    SidebarSectionDefinition, SurroundRule,
};
pub(super) use settings::{default_actor_targeted_speech, default_stat_default_value};

mod channels;
pub use channels::{ChannelKind, ChannelPrivacy, LOCAL_CHANNEL_ID, MessagingChannel};

mod sequences;
pub use sequences::{ScriptedLine, ScriptedSequence, SequencesDefinition};

mod party_defs;
pub use party_defs::{
    PartyCandidatePriority, PartyCombatDecisionRule, PartyController, PartyDecisionCondition,
    PartyDecisionTier, PartyDefinition, PartyOrderKind, PartyReactionAction, PartyReactionCooldown,
    PartyReactionWindow, PartySupportEffect, PartyTargetSelection,
};

mod leveling;
pub use leveling::{LevelDefinition, LevelTable, LevelingDefinition};

mod map_defs;
pub use map_defs::{MapDefinition, MapRoomDefinition};

mod speech;
pub use speech::{SpeechIntentEffect, SpeechIntentLabel, SpeechIntentsConfig};

mod story_defs;
pub use story_defs::{
    ActorHealthThreshold, ActorRelocationDefinition, AdvanceEffect, AdvanceSignal, BeatDefinition,
    BeatsDefinition, ItemEventFilter, MenuTriggerMode, MovieCardDefinition, MovieStyle,
    OpeningDefinition, OpeningMenuDefinition, OpeningMenuOptionDefinition, OpeningMovieDefinition,
    OpeningMovieFrameDefinition, OpeningPromptContext, ProtectionRuleDefinition, SpeechTopicSignal,
    StageAssignmentDefinition, StoryTriggerDefinition, SurvivorRewardDefinition,
};

mod wave_defs;
pub use wave_defs::*;

mod theme;
pub use theme::ThemeDefinition;
mod combat_defs;
pub use combat_defs::*;
mod actor_tick_defs;
pub use actor_tick_defs::*;

mod world_defs;
pub use world_defs::{
    ActorDefinition, ActorMovementRulesDefinition, ActorMovementTargetRuleDefinition,
    ActorPromptContext, ActorTransformation, BeatObjectiveAffordancePriorityDefinition,
    BeatObjectiveAffordanceTarget, BeatObjectiveCompletionDefinition,
    BeatObjectiveCompletionTrigger, BeatObjectiveConditionalGuidanceDefinition,
    BeatObjectiveDefinition, BeatObjectiveGuidanceDefinition, BeatObjectiveProgressDefinition,
    BeatObjectiveProgressKeyDefinition, BeatObjectivesDefinition, BehaviorActorDefinition,
    BehaviorDefinition, DropChanceSpec, DropConditionSpec, DropPoolEntry, DropPoolSpec, DropSpec,
    ErrorTextDefinition, FeatureDescription, FeatureRecyclerDefinition, MovementConfigDefinition,
    MovementDefaultsDefinition, MovementOrderDefinition, MovementTargetBehavior,
    PresentationDefinition, PresentationTextDefinition, RoomDefinition, RoomDescriptionOverride,
    RoomExitDefinition, RoomFeatureDefinition, SpeechConfigDefinition, StatDefinition,
    StatsDefinition, TeleportAnchorDefinition, TeleportNetworkDefinition, TransformationRename,
    TransformationTrigger,
};

mod interaction;
pub use interaction::Interaction;

mod condition;
pub use condition::{Condition, PathCondition};

mod command_defs;
pub use command_defs::{
    BeatObjectiveProgressRef, CommandEffect, CommandInputMode, CommandOutcomeMode,
    CommandTargetMode, ContentEventDefinition, ItemConsumerTarget, ItemStorageTarget,
    PlayerCommandInputMetadata, PlayerCommandMetadata, PlayerCommandTargetMode,
};

mod action_defs;
pub use action_defs::{
    ActionAvailability, ActionContentEvent, ActionDefinition, ActionItemConsumerTarget,
    ActionItemCreation, ActionItemStorageTarget, ActionNpc, ActionPlayerCommand, ActionPlayerInput,
    ActionUi, ActionVerbKind, ActionsDefinition, PanelConfig, PanelDataSource, PanelSelectAction,
};

mod content_pack;
pub use content_pack::{ConsumableView, ContentPack, RoomConsumableRef};

mod item_defs;
pub use item_defs::{
    ConditionalRecycleXp, ConsumableKind, ConsumableSpec, ItemDefinition, ItemHazardDefinition,
    ItemKind,
};

mod dynamic_drop_defs;
pub use dynamic_drop_defs::{DynamicDropCatalog, DynamicDropTemplate, DynamicDropVariant};

mod supply_drop_defs;
pub use supply_drop_defs::*;

mod skills;
pub use skills::*;
