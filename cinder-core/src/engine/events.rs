use crate::content::types::{ItemStorageTarget, PartyOrderKind};
use crate::engine::messaging::ChannelMessage;
use serde::{Deserialize, Serialize};
use std::time::{SystemTime, UNIX_EPOCH};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum ObservationMode {
    Summary,
    Detailed,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum WorldEvent {
    TurnStarted {
        turn_number: u32,
        raw_input: String,
        advances_time: bool,
    },
    CurrentRoomObserved {
        room_id: String,
        mode: ObservationMode,
    },
    FeatureObserved {
        room_id: String,
        feature_id: String,
    },
    ActorObserved {
        actor_id: String,
    },
    /// A message delivered over a messaging channel. Unifies same-room speech
    /// (the implicit public local channel) with remote communication such as
    /// the handler's comms (a private direct channel). See
    /// [`crate::engine::messaging`].
    ChannelMessage {
        message: ChannelMessage,
    },
    ActorStatAdjusted {
        actor_id: String,
        stat: String,
        delta: i32,
    },
    SkillSpAwarded {
        actor_id: String,
        skill_id: String,
        sp: u32,
    },
    PairStatAdjusted {
        participant_a_id: String,
        participant_b_id: String,
        stat: String,
        delta: i32,
    },
    StoryVarSet {
        key: String,
        value: String,
    },
    ActorCommandUsed {
        actor_id: String,
        actor_name: String,
        room_id: String,
        command_id: String,
        target_room_id: Option<String>,
        target_actor_id: Option<String>,
        target_actor_name: Option<String>,
        context_label: Option<String>,
        feature_id: Option<String>,
        freeform_text: Option<String>,
    },
    ActorObservedRoom {
        actor_id: String,
        actor_name: String,
        room_id: String,
    },
    ActorObservedFeature {
        actor_id: String,
        actor_name: String,
        room_id: String,
        feature_id: String,
    },
    ActorObservedActor {
        actor_id: String,
        actor_name: String,
        room_id: String,
        target_actor_id: String,
        target_actor_name: String,
    },
    ActorRelocated {
        actor_id: String,
        to_room_id: String,
    },
    ActorMoved {
        actor_id: String,
        from_room_id: String,
        to_room_id: String,
    },
    PlayerMoved {
        from_room_id: String,
        to_room_id: String,
    },
    PlayerFollowedActor {
        actor_id: Option<String>,
    },
    MenuOpened {
        menu_id: String,
    },
    MenuChoiceMade {
        menu_id: String,
        option_id: String,
        title: String,
    },
    MenuSelectionToggled {
        menu_id: String,
        option_id: String,
        selected: bool,
    },
    NarrativeLine {
        text: String,
    },
    AuthoredMessage {
        message: crate::content::types::PackMessage,
    },
    ActionRejected {
        message: String,
    },
    PartyOrderAssigned {
        actor_id: String,
        order: PartyOrderKind,
    },
    HelpShown,
    UnknownInput {
        raw_input: String,
    },
    ActEnded,
    /// A player moved an item from the current room into their inventory via
    /// the generic `take <item>` command. It lay loose in the room, or sat in
    /// the feature named by `feature_id`.
    PlayerTookItem {
        item_id: String,
        #[serde(default)]
        feature_id: Option<String>,
    },
    /// A player took multiple items (or all items) from the current room in a single turn.
    PlayerTookAllItems {
        items: Vec<(String, Option<String>, u32)>,
    },
    /// A player moved an inventory item into the current room via the generic
    /// `drop <item>` command.
    PlayerDroppedItem {
        item_id: String,
    },
    PlayerEquippedItem {
        item_id: String,
    },
    PlayerUnequippedItem {
        item_id: String,
    },
    PlayerUsedItem {
        item_id: String,
    },
    /// An item was transferred from one actor to another (player-to-NPC, NPC-to-player, or NPC-to-NPC).
    ItemTransferred {
        item_id: String,
        from_actor_id: String,
        to_actor_id: String,
        #[serde(default)]
        initiator_actor_id: Option<String>,
    },
    ItemAcquired {
        item_id: String,
        storage: ItemStorageTarget,
    },
    ItemConsumed {
        item_id: String,
        storage: ItemStorageTarget,
        consumer_id: Option<String>,
        consumer_name: Option<String>,
    },
    /// A single-use temporary chalk anchor was consumed by teleporting to it.
    ChalkAnchorConsumed {
        room_id: String,
    },
    ItemObserved {
        item_id: String,
    },
    /// The player chose an interaction. `owner` is `actor:<id>` or
    /// `feature:<room>/<feature>`.
    InteractionUsed {
        owner: String,
        interaction_id: String,
    },
    ActorRelationshipUpdated {
        actor_id: String,
        relationship: crate::engine::state::ActorRelationship,
    },
    StageEffectApplied {
        effect: crate::content::types::WorldEffect,
    },
    /// The player made a valid skill choice in the pre-command state.
    PlayerSkillChosen {
        skill_id: String,
        decision_turn: u32,
    },
    /// A player or actor casts a castable spell or martial skill.
    SkillCast {
        actor_id: String,
        skill_id: String,
        #[serde(default)]
        target_actor_id: Option<String>,
        room_id: String,
    },
    /// The player bought an item from a merchant in the current room.
    ItemBought {
        actor_id: String,
        merchant_id: String,
        item_id: String,
        price: u32,
    },
    /// The player sold one or more unequipped copies of an item to a merchant.
    ItemSold {
        actor_id: String,
        merchant_id: String,
        item_id: String,
        count: u32,
        total_value: u32,
    },
    /// A hostile actor strikes a living member of the player's party in its
    /// room. The reducer selects the target and resolves mechanics from stats.
    HostileStrike {
        actor_id: String,
    },
    /// A hostile actor heals an ally or themselves. Declared by tick policies;
    /// the reducer resolves healing and caps at maximum health.
    HostileHeal {
        actor_id: String,
        target_id: String,
        amount: i32,
        message: String,
    },
    /// A hostile actor drains a resource stat (e.g. MP) from the target.
    HostileStatDrain {
        actor_id: String,
        target_id: String,
        stat: String,
        amount: i32,
        message: String,
    },
    /// A hostile actor either winds up a telegraphed heavy strike (tick 1) or
    /// unleashes the charged blow (tick 2).
    HostileTelegraphStrike {
        actor_id: String,
        bonus_damage: i32,
        message: String,
    },
    /// A hostile actor summons a minion from an authored/generated template.
    HostileSummon {
        actor_id: String,
        template_id: String,
        max_active: usize,
        message: String,
    },
    /// A non-hostile autonomous combatant (solo delver or party companion)
    /// strikes a hostile actor in its current room with its equipped weapon.
    ActorAutonomousStrike {
        actor_id: String,
        target_id: String,
    },
    /// A non-hostile autonomous combatant casts a skill (self-heal or
    /// offensive) in its current room.
    ActorAutonomousSkillCast {
        actor_id: String,
        skill_id: String,
        target_id: Option<String>,
    },
    /// A non-hostile autonomous combatant consumes a restorative item from its
    /// own inventory during combat.
    ActorAutonomousUseItem {
        actor_id: String,
        item_id: String,
    },
    /// A room hazard item (`trigger: on_tick`) applies to an actor sharing its
    /// room. The reducer looks up the item's hazard spec, revalidates its
    /// target and room presence, and resolves damage, cues, and charge depletion.
    RoomHazardTriggered {
        actor_id: String,
        item_id: String,
    },
    /// Commits that one step of a content-driven scripted conversation
    /// sequence played. The planner emits this alongside the step's content
    /// event so the playhead advance stays in the deterministic event log.
    ScriptedSequenceStepPlayed {
        sequence_id: String,
        next_step: usize,
        finished: bool,
    },
}

pub(crate) fn render_actor_action_text(actor_name: &str, action: &str) -> Result<String, String> {
    let trimmed = action.trim();
    if trimmed.is_empty() {
        return Err("actor action text cannot be empty".to_string());
    }
    let without_actor_name = trimmed
        .strip_prefix(actor_name)
        .map(str::trim_start)
        .unwrap_or(trimmed);
    let normalized = without_actor_name
        .trim_end_matches(['.', '!', '?', ' '])
        .trim();
    if normalized.is_empty() {
        return Err("actor action text cannot be empty".to_string());
    }
    Ok(format!(
        "{actor_name} {}.",
        lowercase_sentence_start(normalized)
    ))
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TimestampedWorldEvent {
    pub timestamp_ms: u128,
    pub event: WorldEvent,
}

impl TimestampedWorldEvent {
    pub fn now(event: WorldEvent) -> Self {
        Self {
            timestamp_ms: now_millis(),
            event,
        }
    }
}

fn now_millis() -> u128 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_millis())
        .unwrap_or(0)
}

fn lowercase_sentence_start(text: &str) -> String {
    let mut chars = text.chars();
    let Some(first) = chars.next() else {
        return String::new();
    };
    let rest = chars.collect::<String>();
    format!("{}{}", first.to_lowercase(), rest)
}

#[cfg(test)]
mod tests {
    use super::render_actor_action_text;

    #[test]
    fn actor_action_text_normalizes_sentence_start() {
        assert_eq!(
            render_actor_action_text("Alice", "Adjust a chair at the table").unwrap(),
            "Alice adjust a chair at the table."
        );
    }

    #[test]
    fn actor_action_text_strips_repeated_actor_name() {
        assert_eq!(
            render_actor_action_text("Alice", "Alice smooths the stack of mail.").unwrap(),
            "Alice smooths the stack of mail."
        );
    }
}
