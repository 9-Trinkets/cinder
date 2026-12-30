use super::Condition;
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

use super::{
    CombatSettingsDefinition, ItemDefinition, MessagingChannel, PartyCombatDecisionRule,
    PartyController, PartyDefinition, ThemeDefinition,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ActorTickScope {
    /// Tick only actors on the connected room graph containing the player.
    #[default]
    CurrentBoard,
    /// Tick actors regardless of which disconnected room graph they occupy.
    AllRooms,
}

/// How the "actor surrounded" conversion hook decides whether an encircled
/// non-player actor actually converts. The rule is a pure numeric gate; which
/// text narrates a refused conversion is the pack's `surround.refused` message.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(tag = "mode", rename_all = "snake_case")]
pub enum SurroundRule {
    /// Every candidate the pack's `actor.surrounded` hook names converts. The
    /// pack is fully responsible for gating (e.g. via hook conditions).
    #[default]
    None,
    /// A candidate converts only when the player out-scores it against the
    /// named stat: `player_stat + player_level + skill_bonus >= target_stat + 2*target_level`.
    /// Player side uses the effective value, so equipped bonuses count.
    Resistance {
        /// Actor stat the gate compares (e.g. the pack's mental stat).
        #[serde(default = "default_resistance_stat")]
        stat: String,
        /// Optional skill id whose scaling bonus adds to the player's score and
        /// receives SP on conversion.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        skill_id: Option<String>,
        /// Skill scaling parameter name supplying the conversion bonus.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        bonus_param: Option<String>,
        /// Skill proficiency (SP) awarded to `skill_id` on conversion.
        #[serde(default)]
        sp_reward: u32,
    },
}

fn default_resistance_stat() -> String {
    "intelligence".to_string()
}

/// One sidebar section a pack can show. Presence in
/// [`SidebarDefinition::sections`] means the section may appear at all;
/// its position in the list is the display order.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SidebarSectionDefinition {
    /// Section id the web UI's renderer registry keys on (e.g. `"vitals"`).
    /// Unknown ids are skipped by the client.
    pub id: String,
    /// Conditions that gate the section: it is shown only while they hold. No
    /// conditions means always visible.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub when: Vec<Condition>,
}

/// Ordered declarative list of the sidebar sections a pack shows. The engine
/// resolves it to the visible ids in [`SidebarDefinition::sections`] order,
/// honoring each section's `when` conditions.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct SidebarDefinition {
    #[serde(default)]
    pub sections: Vec<SidebarSectionDefinition>,
}

/// Declarative bulk-take category for the `take` panel and `take all <group>`
/// commands (e.g. grouping recyclable items under a single bulk option).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BulkTakeGroupDefinition {
    /// Stable identifier used for panel option ids (e.g. `"husks"` -> `"take_all_husks"`).
    pub id: String,
    /// Display title prefix (e.g. `"Take All Husks"`).
    pub label: String,
    /// Plural noun used in the count suffix (e.g. `"husks"` -> `"(3 husks)"`).
    pub plural_noun: String,
    /// Command sent when taking only this group (e.g. `"take all husks"`).
    pub command: String,
    /// Target phrases recognized by `take <phrase>` for bulk-taking this group
    /// (e.g. `["all husks", "husks"]`).
    #[serde(default)]
    pub phrases: Vec<String>,
    /// Item tags that belong to this bulk-take group.
    #[serde(default)]
    pub tags: Vec<String>,
}

impl BulkTakeGroupDefinition {
    /// Whether `item` belongs to this bulk-take group via its declared tags.
    pub fn matches_item(&self, item: &ItemDefinition) -> bool {
        item.tags.iter().any(|tag| {
            self.tags
                .iter()
                .any(|group_tag| group_tag.eq_ignore_ascii_case(tag))
        })
    }

    /// Whether a trimmed `take` target matches one of this group's phrases.
    pub fn matches_phrase(&self, trimmed: &str) -> bool {
        self.phrases
            .iter()
            .any(|phrase| phrase.eq_ignore_ascii_case(trimmed))
            || self.id.eq_ignore_ascii_case(trimmed)
            || self.plural_noun.eq_ignore_ascii_case(trimmed)
    }
}

/// Declarative dungeon configuration for packs with AI-generated vertical floors.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct DungeonSettingsDefinition {
    /// Surface hub room id where dungeon return waystones and Floor 1 ascent lead back.
    pub hub_room_id: String,
    /// Optional feature id inside `hub_room_id` that receives fast-travel
    /// interactions for each discovered floor.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub gate_feature_id: Option<String>,
    /// Transition window heading template (`{floor}` is replaced with the floor number).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub transition_heading: Option<String>,
    /// Transition window subtitle shown while the AI GM weaves the floor.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub transition_subtitle: Option<String>,
    /// Deterministic offline themes used when AI floor generation is
    /// unavailable. Theme identity, creatures, NPCs, and rewards are authored
    /// by the pack rather than embedded in the engine.
    #[serde(default)]
    pub fallback_themes: Vec<DungeonFallbackThemeDefinition>,
    /// Optional authored supplemental drops for regular generated monsters.
    /// Generated economic trade goods are materialized independently.
    #[serde(default)]
    pub regular_monster_drops: Vec<DungeonDropDefinition>,
    /// Optional authored supplemental drops for generated floor guardians.
    /// The generated guardian relic is materialized independently.
    #[serde(default)]
    pub guardian_drops: Vec<DungeonDropDefinition>,
    /// Optional supply-sharing choice included by the deterministic fallback
    /// floor generator.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fallback_aid_choice: Option<DungeonAidChoiceDefinition>,
    /// Optional floor-scaled Guild bounty settings for recovering fallen
    /// dungeon delvers.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub recovery_bounty: Option<DungeonRecoveryBountyDefinition>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DungeonRecoveryBountyDefinition {
    #[serde(default = "default_bounty_gold_base")]
    pub gold_base: i32,
    #[serde(default = "default_bounty_gold_per_floor")]
    pub gold_per_floor: i32,
    #[serde(default = "default_bounty_xp_base")]
    pub xp_base: u32,
    #[serde(default = "default_bounty_xp_per_floor")]
    pub xp_per_floor: u32,
}

impl Default for DungeonRecoveryBountyDefinition {
    fn default() -> Self {
        Self {
            gold_base: default_bounty_gold_base(),
            gold_per_floor: default_bounty_gold_per_floor(),
            xp_base: default_bounty_xp_base(),
            xp_per_floor: default_bounty_xp_per_floor(),
        }
    }
}

impl DungeonRecoveryBountyDefinition {
    pub fn gold_for_floor(&self, floor_number: u32) -> i32 {
        self.gold_base
            .saturating_add(self.gold_per_floor.saturating_mul(floor_number as i32))
            .max(0)
    }

    pub fn xp_for_floor(&self, floor_number: u32) -> u32 {
        self.xp_base
            .saturating_add(self.xp_per_floor.saturating_mul(floor_number))
    }
}

const fn default_bounty_gold_base() -> i32 {
    25
}

const fn default_bounty_gold_per_floor() -> i32 {
    15
}

const fn default_bounty_xp_base() -> u32 {
    20
}

const fn default_bounty_xp_per_floor() -> u32 {
    12
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DungeonDropDefinition {
    pub item_id: String,
    #[serde(default = "default_one")]
    pub min_floor: u32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max_floor: Option<u32>,
    #[serde(default = "default_one")]
    pub count: u32,
    #[serde(default = "default_full_chance")]
    pub chance_percent: u32,
}

impl DungeonDropDefinition {
    pub fn applies_to_floor(&self, floor: u32) -> bool {
        floor >= self.min_floor && self.max_floor.is_none_or(|maximum| floor <= maximum)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DungeonAidChoiceDefinition {
    pub id_prefix: String,
    pub story_flag_prefix: String,
    pub item_id: String,
    pub item_label: String,
    pub reward_gold: i32,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DungeonFallbackThemeDefinition {
    pub title: String,
    pub biome: String,
    pub summary: String,
    pub skirmisher: String,
    pub brute: String,
    pub caster: String,
    pub healer: String,
    pub guardian: String,
    pub relic: String,
    pub npc_id: String,
    pub npc_name: String,
    pub npc_inspect: String,
    pub npc_greeting: String,
    pub key_name: String,
    pub treasure_name: String,
    pub spring_name: String,
    pub primary_weakness: String,
    pub secondary_weakness: String,
    pub primary_resistance: String,
}

const fn default_one() -> u32 {
    1
}

const fn default_full_chance() -> u32 {
    100
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ContentSettingsDefinition {
    #[serde(default)]
    pub title: String,
    #[serde(default)]
    pub tagline: String,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub tags: Vec<String>,
    #[serde(default = "default_npc_tick_interval_ms")]
    pub npc_tick_interval_ms: u64,
    #[serde(default = "default_tick_minutes_per_turn")]
    pub tick_minutes_per_turn: u32,
    /// Whether player commands advance the in-world clock. Defaults to true.
    /// Real-time packs (where time is driven solely by the background ticker)
    /// set this to false so spamming player actions does not accelerate time.
    #[serde(default = "default_true")]
    pub player_actions_advance_time: bool,
    #[serde(default = "default_default_language")]
    pub default_language: String,
    /// Whether the web UI shows the player's free-text input box. Spectator
    /// packs (e.g. spectator packs) set this to false so the player
    /// watches the show instead of typing commands.
    #[serde(default = "default_true")]
    pub show_player_input: bool,
    /// Whether the web UI shows the in-world day and time. Packs whose setting
    /// has no clocks (a room with no clock on the wall) set this to false.
    #[serde(default = "default_true")]
    pub show_clock: bool,
    /// Limits which actors participate in background ticks.
    #[serde(default)]
    pub actor_tick_scope: ActorTickScope,
    #[serde(default)]
    pub workflow_id: String,
    #[serde(default)]
    pub fallback_stage_id: String,
    /// Conditions under which the minimap also shows allies, hostiles and teleport
    /// anchors. Empty means it never does.
    #[serde(default)]
    pub minimap_entity_tracking_when: Vec<Condition>,
    /// Conditions that must hold before the fallback stage may start.
    #[serde(default)]
    pub fallback_when: Vec<Condition>,
    /// Declarative sidebar section list. Presence means a section may appear;
    /// order is display order; a section's `when` conditions gate it (see
    /// [`SidebarSectionDefinition`]). Omitting a section hides it entirely.
    #[serde(default)]
    pub sidebar: SidebarDefinition,
    /// Actor messaging channels the pack declares (e.g. the handler's private
    /// remote comms). Same-room speech needs no declaration; the implicit
    /// `local` channel is always available.
    #[serde(default)]
    pub channels: Vec<MessagingChannel>,
    /// Id of the *direct* channel used when a pack message explicitly selects
    /// the `handler` voice. Automated feedback keeps its own error, system, or
    /// narration delivery unless the individual message opts into commentary.
    #[serde(default)]
    pub feedback_channel_id: String,
    /// Binds the generic strike mechanism to this pack's stat vocabulary.
    #[serde(default)]
    pub combat: CombatSettingsDefinition,
    /// Faction-agnostic parties: the player's command group plus any
    /// AI-controlled groups. At most one party may use the player controller.
    #[serde(default)]
    pub parties: Vec<PartyDefinition>,
    /// Whether encircling an actor converts it at all, and under what numeric
    /// gate (see [`SurroundRule`]). Refused conversions narrate the pack's
    /// `surround.refused` message.
    #[serde(default)]
    pub surround_rule: SurroundRule,
    /// Fixed equipment slot list (e.g. "weapon", "armor", "trinket"). Each
    /// slot holds at most one equipped item; equippable items name one of
    /// these slots and their bonuses feed effective stat reads.
    #[serde(default)]
    pub equipment_slots: BTreeSet<String>,
    /// Optional content-defined bulk-take item groups surfaced in the `take`
    /// panel and matched by `take all <group>` commands.
    #[serde(default)]
    pub bulk_take_groups: Vec<BulkTakeGroupDefinition>,
    /// Optional vertical dungeon generator configuration.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub dungeon: Option<DungeonSettingsDefinition>,
    /// Optional pack currency configuration (e.g. Gold / Valis) for merchant shops.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub currency: Option<CurrencySettingsDefinition>,
    /// Optional neutral label used to refer to the player in NPC dialogue prompts
    /// (e.g. `"the adventurer"`). When set, NPCs do not receive the player's name
    /// automatically and must learn it from conversation history.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub player_dialogue_label: Option<String>,
    #[serde(default)]
    pub theme: ThemeDefinition,
}

/// Content-driven currency settings backed by a declared actor stat (e.g. `"gold"`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CurrencySettingsDefinition {
    /// Actor stat id storing the player's currency balance.
    pub stat_id: String,
    /// Human-readable currency label shown in shop UI and narration (e.g. `"Gold"`).
    pub label: String,
    /// Percentage of `item.value` paid when selling non-trade-good items (defaults to 50).
    #[serde(default = "default_sell_rate_percent")]
    pub sell_rate_percent: u32,
}

fn default_sell_rate_percent() -> u32 {
    50
}

fn default_npc_tick_interval_ms() -> u64 {
    2_000
}

fn default_tick_minutes_per_turn() -> u32 {
    1
}

pub(crate) fn default_stat_default_value() -> i32 {
    0
}

pub(crate) fn default_actor_targeted_speech() -> String {
    "{actor_name} to {target_name}: {text}".to_string()
}

fn default_default_language() -> String {
    "en".to_string()
}

pub(super) fn default_true() -> bool {
    true
}

impl Default for ContentSettingsDefinition {
    fn default() -> Self {
        Self {
            title: String::default(),
            tagline: String::default(),
            description: String::default(),
            tags: Vec::new(),
            npc_tick_interval_ms: default_npc_tick_interval_ms(),
            tick_minutes_per_turn: default_tick_minutes_per_turn(),
            player_actions_advance_time: true,
            default_language: default_default_language(),
            show_player_input: true,
            show_clock: true,
            actor_tick_scope: ActorTickScope::default(),
            fallback_stage_id: String::default(),
            minimap_entity_tracking_when: Vec::new(),
            fallback_when: Vec::new(),
            workflow_id: String::default(),
            sidebar: SidebarDefinition::default(),
            channels: Vec::new(),
            feedback_channel_id: String::default(),
            combat: CombatSettingsDefinition::default(),
            parties: Vec::new(),
            surround_rule: SurroundRule::None,
            equipment_slots: BTreeSet::new(),
            bulk_take_groups: Vec::new(),
            dungeon: None,
            currency: None,
            player_dialogue_label: None,
            theme: ThemeDefinition::default(),
        }
    }
}

impl ContentSettingsDefinition {
    /// The party the player controls, if authored.
    pub fn player_party(&self) -> Option<&PartyDefinition> {
        self.parties
            .iter()
            .find(|party| party.controller == PartyController::Player)
    }

    /// Ordered combat rules authored on the player party (empty if none).
    pub fn player_party_combat_rules(&self) -> &[PartyCombatDecisionRule] {
        self.player_party()
            .map_or(&[], |party| party.combat_rules.as_slice())
    }

    /// The party the player controls, creating a bare `"player"` party if the
    /// pack authored none. Loader-authored party reactions attach here.
    pub fn ensure_player_party(&mut self) -> &mut PartyDefinition {
        if self
            .parties
            .iter()
            .all(|party| party.controller != PartyController::Player)
        {
            self.parties.push(PartyDefinition {
                id: "player".to_string(),
                controller: PartyController::Player,
                ..PartyDefinition::default()
            });
        }
        self.parties
            .iter_mut()
            .find(|party| party.controller == PartyController::Player)
            .expect("player party exists after insertion")
    }
}
