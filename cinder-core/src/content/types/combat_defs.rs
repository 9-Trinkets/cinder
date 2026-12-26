use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum XpRecipientMode {
    PlayerOnly,
    #[default]
    PlayerAndFollowers,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum XpDistributionMode {
    #[default]
    FullEach,
    SplitEvenly,
}

#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct XpDistributionDefinition {
    #[serde(default)]
    pub recipients: XpRecipientMode,
    #[serde(default)]
    pub mode: XpDistributionMode,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AllyAttackParticipants {
    Disabled,
    FollowersOnly,
    #[default]
    AllAlliesInRoom,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AllyAttackMode {
    #[default]
    AttackStat,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AllyAttackDefinition {
    #[serde(default)]
    pub participants: AllyAttackParticipants,
    #[serde(default)]
    pub mode: AllyAttackMode,
    #[serde(default = "default_contribution_percent")]
    pub contribution_percent: u32,
    #[serde(default)]
    pub maximum_per_ally: Option<i32>,
}

impl Default for AllyAttackDefinition {
    fn default() -> Self {
        Self {
            participants: AllyAttackParticipants::default(),
            mode: AllyAttackMode::default(),
            contribution_percent: default_contribution_percent(),
            maximum_per_ally: None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CombatSettingsDefinition {
    #[serde(default = "default_player_actor_id")]
    pub player_actor_id: String,
    #[serde(default = "default_health_stat_id")]
    pub health_stat_id: String,
    #[serde(default = "default_attack_stat_id")]
    pub attack_stat_id: String,
    #[serde(default = "default_defense_stat_id")]
    pub defense_stat_id: String,
    #[serde(default = "default_minimum_damage")]
    pub minimum_damage: i32,
    #[serde(default = "default_attack_interval_minutes")]
    pub default_attack_interval_minutes: u32,
    #[serde(default = "default_player_defeat_text")]
    pub player_defeat_text: String,
    #[serde(default)]
    pub xp_distribution: XpDistributionDefinition,
    #[serde(default)]
    pub ally_attack: AllyAttackDefinition,
    #[serde(default)]
    pub level_label: Option<String>,
    #[serde(default)]
    pub xp_label: Option<String>,
    /// Optional room id where the player is rescued/revived upon reaching 0 HP
    /// instead of ending the game (e.g. a Sanctum Altar or Guild Hearth).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rescue_room_id: Option<String>,
    /// Optional NPC actor id performing the revival at `rescue_room_id`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rescue_npc_id: Option<String>,
    /// Optional currency fee charged for revival. If the player holds less than
    /// this amount when they die, revival fails and the game ends.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rescue_fee: Option<u32>,
    /// Optional pack message key narrated first upon player death to describe
    /// the death experience before revival or game over.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub death_experience_message: Option<String>,
    /// Optional pack message key narrated when rescued/revived on death.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rescue_message: Option<String>,
    /// Optional pack message key spoken by `rescue_npc_id` upon revival.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rescue_npc_speech_message: Option<String>,
    /// Optional pack message key narrated when the player cannot afford
    /// `rescue_fee`, ending the game.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rescue_unaffordable_message: Option<String>,
    /// Whether death and revival narration should be delivered as a paced
    /// Continue-button sequence instead of all at once.
    #[serde(default)]
    pub rescue_paced: bool,
}

impl Default for CombatSettingsDefinition {
    fn default() -> Self {
        Self {
            player_actor_id: default_player_actor_id(),
            health_stat_id: default_health_stat_id(),
            attack_stat_id: default_attack_stat_id(),
            defense_stat_id: default_defense_stat_id(),
            minimum_damage: default_minimum_damage(),
            default_attack_interval_minutes: default_attack_interval_minutes(),
            player_defeat_text: default_player_defeat_text(),
            xp_distribution: XpDistributionDefinition::default(),
            ally_attack: AllyAttackDefinition::default(),
            level_label: None,
            xp_label: None,
            rescue_room_id: None,
            rescue_npc_id: None,
            rescue_fee: None,
            death_experience_message: None,
            rescue_message: None,
            rescue_npc_speech_message: None,
            rescue_unaffordable_message: None,
            rescue_paced: false,
        }
    }
}

fn default_player_actor_id() -> String {
    "player".to_string()
}

fn default_health_stat_id() -> String {
    "hp".to_string()
}

fn default_attack_stat_id() -> String {
    "strength".to_string()
}

fn default_defense_stat_id() -> String {
    "defense".to_string()
}

fn default_minimum_damage() -> i32 {
    1
}

pub(super) fn default_attack_interval_minutes() -> u32 {
    4
}

fn default_contribution_percent() -> u32 {
    100
}

fn default_player_defeat_text() -> String {
    "The world tilts. Your legs give out. The last thing you feel is the cold stone beneath your palms."
        .to_string()
}
