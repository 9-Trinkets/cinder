//! World-shape definitions for a content pack, split by concern: movement,
//! behavior, speech, presentation, rooms, actors, drops, and stat metadata.

mod actor_defs;
mod actor_profiles;
mod drops;
mod movement;
mod presentation;
mod rooms;
mod stats;
mod teleports;

pub use actor_defs::{
    ActorCapability, ActorDefinition, ActorPromptContext, ActorTransformation, ShopListing,
    TransformationRename, TransformationTrigger,
};
pub use actor_profiles::{
    ActorCombatProfileDefinition, ActorCombatRole, ActorProfileDefinition, ActorProfileLoadoutTier,
    ActorProfileSkillDefinition, LevelScaledValue,
};
pub use drops::{DropChanceSpec, DropConditionSpec, DropPoolEntry, DropPoolSpec, DropSpec};
pub use movement::{
    ActorMovementRulesDefinition, ActorMovementTargetRuleDefinition, MovementConfigDefinition,
    MovementDefaultsDefinition, MovementOrderDefinition, MovementTargetBehavior,
};
pub use presentation::{ErrorTextDefinition, PresentationDefinition, PresentationTextDefinition};
pub use rooms::{
    FeatureDescription, FeatureRecyclerDefinition, RoomDefinition, RoomDescriptionOverride,
    RoomExitDefinition, RoomFeatureDefinition,
};
pub use stats::{StatDefinition, StatsDefinition};
pub use teleports::{TeleportAnchorDefinition, TeleportNetworkDefinition};
