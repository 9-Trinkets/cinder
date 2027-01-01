pub use super::text_defs::{
    ShellMenuDefinition, ShellMenuItem, SystemTextDefinition, UiTextDefinition,
};

use serde_json::Value;
use std::collections::{BTreeMap, HashMap};

mod messages;
pub use messages::PackMessage;

mod dungeon_settings;
pub use dungeon_settings::{DungeonGenerationConfig, QUEST_ARCHETYPES};
mod settings;
pub use settings::{
    ActorTickScope, BulkTakeGroupDefinition, ChoiceSectionDefinition, ContentSettingsDefinition,
    CurrencySettingsDefinition, DungeonAidChoiceDefinition, DungeonDropDefinition,
    DungeonFallbackThemeDefinition, DungeonRecoveryBountyDefinition, DungeonSettingsDefinition,
    SidebarDefinition, SidebarSectionDefinition, SurroundRule,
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

mod story_defs;
pub use story_defs::{
    ActorRelocationDefinition, ActorSpeechEffect, AdvanceSignal, BeatDefinition, BeatsDefinition,
    MenuTriggerMode, MovieCardDefinition, MovieStyle, OpeningDefinition, OpeningMenuDefinition,
    OpeningMenuOptionDefinition, OpeningMovieDefinition, OpeningMovieFrameDefinition,
    OpeningPromptContext, ProtectionRuleDefinition, SetStanceByTagEffect, SpeechTopicSignal,
    SurvivorRewardDefinition, WorldEffect,
};

mod wave_defs;
pub use wave_defs::*;

mod theme;
pub use theme::ThemeDefinition;
mod combat_defs;
pub use combat_defs::*;

mod world_defs;
pub use world_defs::{
    ActorCapability, ActorCombatProfileDefinition, ActorCombatRole, ActorDefinition,
    ActorMovementRulesDefinition, ActorMovementTargetRuleDefinition, ActorProfileDefinition,
    ActorProfileLoadoutTier, ActorProfileSkillDefinition, ActorPromptContext, ActorTransformation,
    DropChanceSpec, DropConditionSpec, DropPoolEntry, DropPoolSpec, DropSpec, ErrorTextDefinition,
    FeatureDescription, FeatureRecyclerDefinition, LevelScaledValue, MovementConfigDefinition,
    MovementDefaultsDefinition, MovementOrderDefinition, MovementTargetBehavior,
    PresentationDefinition, PresentationTextDefinition, RoomDefinition, RoomDescriptionOverride,
    RoomExitDefinition, RoomFeatureDefinition, ShopListing, StatDefinition, StatsDefinition,
    TeleportAnchorDefinition, TeleportNetworkDefinition, TransformationRename,
    TransformationTrigger,
};

mod interaction;
pub use interaction::Interaction;

mod condition;
pub use condition::{Condition, PathCondition};

mod command_defs;
pub use command_defs::{
    CommandEffect, CommandInputMode, CommandOutcomeMode, ItemStorageTarget, PlayerCommandTargetMode,
};

mod action_defs;
pub use action_defs::{
    ActionAvailability, ActionDefinition, ActionItemCreation, ActionPlayerCommand,
    ActionPlayerCommandKind, ActionPlayerInput, ActionSurface, ActionTone, ActionUi,
    ActionVerbKind, ActionsDefinition, PanelConfig, PanelDataSource, PanelSelectAction,
};

mod content_pack;
pub use content_pack::{ContentPack, ResolvedTeleportTarget};

mod item_defs;
pub use item_defs::{
    ConditionalRecycleXp, HazardTargets, HazardTriggerMode, ItemDefinition, ItemHazardDefinition,
    ItemKind,
};

mod skills;
pub use skills::*;
