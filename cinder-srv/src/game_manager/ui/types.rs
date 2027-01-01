use cinder_core::content::types::{
    ActionTone, PanelDataSource, SkillKind, ThemeDefinition, UiTextDefinition,
};
use cinder_core::engine::runtime::{PanelOption, RelationshipPair};
use serde::Serialize;
use std::collections::BTreeMap;

#[derive(Clone, Serialize)]
pub struct LocaleItem {
    pub code: String,
    pub label: String,
}

#[derive(Clone, Serialize)]
pub struct ObjectiveItem {
    pub stage_id: String,
    pub summary: String,
    pub message: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub quest_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub quest_title: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub quest_kind: Option<String>,
}

#[derive(Clone, Serialize)]
pub struct QuestItem {
    pub quest_id: String,
    pub title: String,
    pub kind: String,
    pub status: String,
    pub summary: String,
    pub message: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub patron: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub target_floor: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub progress: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reward_summary: Option<String>,
    #[serde(default, skip_serializing_if = "is_false")]
    pub ready_to_turn_in: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lore: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub arc_title: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub chain_step: Option<u32>,
}

fn is_false(b: &bool) -> bool {
    !*b
}

#[derive(Clone, Debug, Default, Serialize)]
pub struct InventoryItem {
    pub label: String,
    pub count: u32,
    /// Present for items so the UI can dispatch generic commands (take, use).
    pub id: Option<String>,
    #[serde(default, skip_serializing_if = "is_false")]
    pub usable: bool,
    /// True when the item can be equipped from inventory (not already worn).
    #[serde(default, skip_serializing_if = "is_false")]
    pub equippable: bool,
    /// Concrete command to use/read/deploy/unlock with this item right now.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub use_command: Option<String>,
    /// Optional concise button/action label for using this item.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub use_label: Option<String>,
    /// Heading of the item group this item is listed under (e.g. "Journal").
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub group: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub items: Vec<InventoryItem>,
}

/// An item worn in one of the player's equipment slots.
#[derive(Clone, Serialize)]
pub struct EquippedItem {
    pub slot: String,
    pub label: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub id: Option<String>,
}

/// A skill currently owned by a party member.
#[derive(Clone, Serialize)]
pub struct PartySkill {
    pub id: String,
    pub label: String,
    pub kind: Option<SkillKind>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub level: Option<u32>,
}

/// An acquired skill owned by the player, including its proficiency level and SP progress.
#[derive(Clone, Serialize)]
pub struct PlayerSkillItem {
    pub id: String,
    pub label: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub kind: Option<SkillKind>,
    pub level: u32,
    pub sp: u32,
    pub sp_level_min: u32,
    pub sp_level_max: u32,
    pub scalar_summary: String,
}

/// One living follower and its current combat directive.
#[derive(Clone, Serialize)]
pub struct PartyMember {
    pub id: String,
    pub label: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    pub level: u32,
    pub hp: u32,
    pub hp_max: u32,
    pub order: String,
    pub order_panel: String,
    pub inventory: Vec<InventoryItem>,
    pub equipped_items: Vec<EquippedItem>,
    pub skills: Vec<PartySkill>,
    pub in_room: bool,
}

/// A single stat value shown on the player's status.
#[derive(Clone, Serialize)]
pub struct StatValue {
    pub id: String,
    pub value: i32,
}

/// Player's currency purse display (when `settings.currency` is configured).
#[derive(Clone, Serialize)]
pub struct CurrencyBalance {
    pub label: String,
    pub amount: u32,
}

/// The player's vitals and other stats for the sidebar.
#[derive(Clone, Serialize)]
pub struct PlayerStatus {
    pub hp: u32,
    pub hp_max: u32,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub mp: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub mp_max: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub attack: Option<i32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub defense: Option<i32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub currency: Option<CurrencyBalance>,
    pub stats: Vec<StatValue>,
    /// The player's (per-actor) level.
    pub level: u32,
    /// The player's XP toward the next level (or cumulative if no curve).
    pub xp: u32,
    /// XP required to advance from the current level to the next (0 = maxed).
    pub xp_max: u32,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub level_label: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub xp_label: Option<String>,
}

#[derive(Clone, Serialize)]
pub struct MinimapRoom {
    pub id: String,
    pub label: String,
    pub x: f64,
    pub y: f64,
    pub current: bool,
    pub visited: bool,
    pub has_teleport: bool,
    pub has_stairs: bool,
    pub ally_count: usize,
    pub hostile_count: usize,
    pub ally_names: Vec<String>,
    pub hostile_names: Vec<String>,
}

#[derive(Clone, Serialize)]
pub struct MinimapConnection {
    pub from: String,
    pub to: String,
}

#[derive(Clone, Serialize)]
pub struct MinimapData {
    pub id: String,
    pub label: String,
    pub fully_revealed: bool,
    pub visited_count: usize,
    pub total_count: Option<usize>,
    pub rooms: Vec<MinimapRoom>,
    pub connections: Vec<MinimapConnection>,
    pub entity_tracking: bool,
    pub has_teleports: bool,
    pub has_stairs: bool,
}

#[derive(Clone, Serialize)]
pub struct ActionBarAction {
    pub id: String,
    pub label: String,
    #[serde(default)]
    pub tone: ActionTone,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub panel: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub panel_config: Option<PanelConfigData>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub shortcut: Option<u8>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cooldown_remaining: Option<u32>,
    /// When set, clicking this bar button executes the command directly
    /// instead of opening a 1-option picker panel.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub direct_command: Option<String>,
}

#[derive(Clone, Serialize)]
pub struct PanelConfigData {
    pub title: String,
    pub prompt: String,
    pub data_source: PanelDataSource,
    pub on_select: cinder_core::content::types::PanelSelectAction,
    /// How the web UI lays the options out. `"list"` shows one option per
    /// row in the player's own words (no title-casing, numbered, and a pick
    /// echoes only its text); absent means the default grid of short labels.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub layout: Option<String>,
}

#[derive(Clone, Debug, Serialize)]
pub struct PanelOptionData {
    pub id: String,
    pub title: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub subtitle: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub command: Option<String>,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub disabled: bool,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub selected: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub group: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub panel: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub prefill: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub count: Option<u32>,
}

fn split_trailing_stack_count(title: &str) -> Option<(&str, u32)> {
    let (base, count_str) = title.rsplit_once(" ×")?;
    let count: u32 = count_str.parse().ok()?;
    (count > 1 && !base.is_empty()).then_some((base, count))
}

impl From<PanelOption> for PanelOptionData {
    fn from(option: PanelOption) -> Self {
        let subtitle = (!option.menu_text.is_empty() && option.menu_text != option.title)
            .then_some(option.menu_text);
        let (title, count) = match split_trailing_stack_count(&option.title) {
            Some((base, count)) => (base.to_string(), Some(count)),
            None => (option.title, None),
        };
        PanelOptionData {
            id: option.id,
            title,
            subtitle,
            command: Some(option.command),
            disabled: false,
            selected: false,
            group: option.group,
            panel: None,
            prefill: None,
            count,
        }
    }
}

/// The per-panel option sets built for one UI snapshot, grouped so that the
/// overflow builder and the panel-options builder share a single value.
#[derive(Default)]
pub struct PanelOptionGroups {
    pub take: Vec<PanelOptionData>,
    pub use_item: Vec<PanelOptionData>,
    pub give: Vec<PanelOptionData>,
    pub drop: Vec<PanelOptionData>,
    pub equipment: Vec<PanelOptionData>,
}

#[derive(Clone, Serialize)]
pub struct OverflowAction {
    pub id: String,
    pub label: String,
    pub group: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub group_label: Option<String>,
    pub usage: String,
    /// Panel this action opens (e.g. the speak/talk picker), if any.
    #[serde(default)]
    pub panel: String,
    #[serde(default)]
    pub panel_config: Option<PanelConfigData>,
}

#[derive(Clone, Serialize)]
pub struct LookOptionData {
    pub id: String,
    pub title: String,
    pub command: String,
    /// Heading of the item group this option belongs to (e.g. "Journal").
    #[serde(skip_serializing_if = "Option::is_none")]
    pub group: Option<String>,
}

#[derive(Clone, Serialize)]
pub struct MenuOptionData {
    pub id: String,
    pub title: String,
    pub menu_text: String,
}

#[derive(Clone, Serialize)]
pub struct ActiveMenuData {
    pub prompt: String,
    pub options: Vec<MenuOptionData>,
    #[serde(default, skip_serializing_if = "is_zero")]
    pub max_selections: usize,
    #[serde(default, skip_serializing_if = "is_zero")]
    pub min_selections: usize,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub selected_ids: Vec<String>,
}

fn is_zero(value: &usize) -> bool {
    *value == 0
}

#[derive(Clone, Serialize)]
pub struct UiSnapshot {
    pub pack_id: String,
    pub turn_number: u32,
    pub title: String,
    pub time_label: String,
    pub npc_tick_interval_ms: u64,
    pub day_number: u32,
    pub current_room_name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub current_room_floor: Option<String>,
    pub followed_actor_name: Option<String>,
    pub help_text: String,
    pub about_body: String,
    pub current_locale: String,
    pub locale_options: Vec<LocaleItem>,
    pub objectives: Vec<ObjectiveItem>,
    pub quests: Vec<QuestItem>,
    pub objective_message: String,
    pub secrets_found: usize,
    pub secrets_total: usize,
    pub rooms: Vec<MenuOptionData>,
    pub follow_options: Vec<MenuOptionData>,
    /// Whether the web UI should show the player's free-text input box.
    /// False for spectator packs where the player watches rather
    /// than types commands.
    pub show_player_input: bool,
    pub show_clock: bool,
    pub action_bar_actions: Vec<ActionBarAction>,
    pub overflow_actions: Vec<OverflowAction>,
    /// Action IDs enabled on the `sidebar` surface (e.g. `"take"`, `"use"`, `"equipment"`).
    #[serde(default)]
    pub sidebar_actions: Vec<String>,
    pub look_options: Vec<LookOptionData>,
    /// Labels of actors/features/items present in the current room, for
    /// transcript highlighting.
    #[serde(default)]
    pub interactable_labels: Vec<String>,
    /// Persistent entity labels (visited rooms' actors/features, items, learned
    /// castable skills) highlighted across the entire transcript.
    #[serde(default)]
    pub transcript_highlight_labels: Vec<String>,
    pub talk_options: Vec<MenuOptionData>,
    #[serde(default)]
    pub panel_options: BTreeMap<String, Vec<PanelOptionData>>,
    pub active_menu: Option<ActiveMenuData>,
    pub ui_text: UiTextDefinition,
    /// Whether the game has ended (phase-derived). The single source of truth the web UI
    /// uses to lock command input at game over.
    #[serde(default)]
    pub game_over: bool,
    pub inventory: Vec<InventoryItem>,
    /// Items worn in the player's equipment slots (slot → label).
    pub equipped_items: Vec<EquippedItem>,
    /// Living followers, listed individually so each can receive an order.
    pub party: Vec<PartyMember>,
    /// The player's vitals and other stats for the sidebar.
    pub player: PlayerStatus,
    /// Player's acquired skills and proficiency levels.
    #[serde(default)]
    pub skills: Vec<PlayerSkillItem>,
    pub minimap: Option<MinimapData>,
    /// Ordered ids of the sidebar sections this pack shows right now, after
    /// applying each section's story-var gate. The web UI renders them in this
    /// order, skipping ids it has no renderer for.
    #[serde(default)]
    pub sidebar_sections: Vec<String>,
    /// Loose items lying in the current room (dropped there).
    pub current_room_items: Vec<InventoryItem>,
    pub relationship_pairs: Vec<RelationshipPair>,
    pub theme: ThemeDefinition,
    /// Present when an uncharted dungeon floor awaits AI generation behind the
    /// full-screen transition overlay.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pending_transition: Option<cinder_core::engine::dungeon::PendingTransitionInfo>,
}

#[cfg(test)]
mod tests {
    use super::{ActiveMenuData, MenuOptionData, PanelOptionData};
    use cinder_core::engine::runtime::PanelOption;

    #[test]
    fn panel_option_from_extracts_trailing_stack_count() {
        let stacked = PanelOptionData::from(PanelOption {
            id: "elda:claim_recovery_bounty".to_string(),
            title: "Claim Recovery Bounty ×3".to_string(),
            command: "do elda:claim_recovery_bounty".to_string(),
            menu_text: String::new(),
            group: None,
        });
        assert_eq!(stacked.title, "Claim Recovery Bounty");
        assert_eq!(stacked.count, Some(3));

        let single = PanelOptionData::from(PanelOption {
            id: "elda:claim_recovery_bounty".to_string(),
            title: "Claim Recovery Bounty · Kaelen".to_string(),
            command: "do elda:claim_recovery_bounty".to_string(),
            menu_text: String::new(),
            group: None,
        });
        assert_eq!(single.title, "Claim Recovery Bounty · Kaelen");
        assert_eq!(single.count, None);
    }

    #[test]
    fn zero_selection_counts_are_omitted_from_menu_payload() {
        let payload = serde_json::to_value(ActiveMenuData {
            prompt: "Choose".to_string(),
            options: vec![MenuOptionData {
                id: "1".to_string(),
                title: "First".to_string(),
                menu_text: "First option".to_string(),
            }],
            max_selections: 0,
            min_selections: 0,
            selected_ids: vec![],
        })
        .expect("serialize active menu");

        assert!(payload.get("max_selections").is_none());
        assert!(payload.get("min_selections").is_none());
        assert!(payload.get("selected_ids").is_none());
    }
}
