use super::DropSpec;
use crate::content::types::ActorSkillAssignment;
use crate::content::types::Condition;
use crate::engine::state::ActorRelationship;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ActorPromptContext {
    #[serde(default)]
    pub character_notes: Vec<String>,
    #[serde(default)]
    pub subtext_notes: Vec<String>,
    #[serde(default)]
    pub response_notes: Vec<String>,
    #[serde(default)]
    pub behavior_examples: Vec<String>,
}

/// Reusable engine behavior supplied by an actor definition.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ActorCapability {
    TargetsCivilians,
    ProtectedCivilian,
    MajorEnemy,
    DungeonCombatant,
    CombatHealer,
    RelentlessHunter,
    PublicRumorListener,
    Merchant,
    Healer,
    Wanderer,
    Nonverbal,
    DungeonDelver,
    Recoverable,
    Reviver,
    BountyRegistrar,
    QuestRegistrar,
}

impl ActorCapability {
    const NAMES: &'static [&'static str] = &[
        "targets_civilians",
        "protected_civilian",
        "major_enemy",
        "dungeon_combatant",
        "combat_healer",
        "relentless_hunter",
        "public_rumor_listener",
        "merchant",
        "healer",
        "wanderer",
        "nonverbal",
        "dungeon_delver",
        "recoverable",
        "reviver",
        "bounty_registrar",
        "quest_registrar",
    ];

    pub const fn as_str(self) -> &'static str {
        Self::NAMES[self as usize]
    }
}

/// A single actor defined in `actors.json`. `room_id` is optional: empty means
/// the actor is offstage and has no spatial location.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ActorDefinition {
    #[serde(default)]
    pub id: String,
    #[serde(default)]
    pub name: String,
    /// Optional epithet, role, or honorific (e.g. `"the Whispered Scout"`).
    /// Kept separate from `name` so compact surfaces (room presence, party list,
    /// combat logs, action menus) display only the concise `name`, while
    /// inspection (`look at`) and character sheets surface both.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    /// The actor's home room. Omitted or empty means the actor is offstage:
    /// it has no spatial location and is excluded from movement, room
    /// observation, combat, targeting, party, and proximity while keeping its
    /// identity, relationships, and conversation memory.
    #[serde(default)]
    pub room_id: String,
    /// Starting level for this actor, seeded into world state at session
    /// creation and read by level-gated rules (e.g. the charm formula).
    /// Defaults to 1.
    #[serde(default = "default_actor_level")]
    pub level: u32,
    #[serde(default)]
    pub initial_stats: BTreeMap<String, i32>,
    #[serde(default)]
    pub initial_pair_stats: BTreeMap<String, BTreeMap<String, i32>>,
    #[serde(default)]
    pub aliases: Vec<String>,
    #[serde(default)]
    pub tags: Vec<String>,
    /// Typed engine behavior, independent from descriptive tags.
    #[serde(default)]
    pub capabilities: Vec<ActorCapability>,
    /// Reusable pack-authored behavior recipes applied in declaration order.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub profiles: Vec<String>,
    #[serde(default)]
    pub inspect_text: String,
    /// Purely visual, neutral appearance description observed by other actors
    /// on first sight (without revealing private biography or name).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub appearance: Option<String>,
    /// Optional stable identity key used for conversation and personal memory
    /// when distinct actor definitions represent the same individual.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub memory_id: Option<String>,
    /// Whether the player can attack this actor. Defaults to false; combat
    /// packs opt their creatures in explicitly.
    #[serde(default)]
    pub attackable: bool,
    /// Items scattered into this actor's room as loose items when it is
    /// defeated by the player's attack, item id → drop spec.
    #[serde(default)]
    pub drops: BTreeMap<String, DropSpec>,
    /// Equipment slots filled when this actor spawns (slot id → item id).
    #[serde(default)]
    pub initial_equipment: BTreeMap<String, String>,
    /// Loose items in this actor's inventory when it spawns (item id → count or drop spec).
    #[serde(default)]
    pub initial_inventory: BTreeMap<String, DropSpec>,
    /// XP awarded to the whole party when this actor is defeated.
    #[serde(default)]
    pub xp_drop: u32,
    /// Game minutes between this actor's autonomous hostile strikes. Only used
    /// while the actor is hostile; defaults to 4 when omitted.
    #[serde(default)]
    pub attack_interval_minutes: Option<u32>,
    /// Not at their `room_id` when play starts. They arrive when a stage
    /// relocates them, for a visitor who comes later in the story. Unlike an
    /// actor with no `room_id`, they have a place once they are here.
    #[serde(default)]
    pub starts_away: bool,
    /// Whether the actor starts hostile to the player's faction (used for mobs
    /// that attack on sight, like the level-2 elf army).
    #[serde(default)]
    pub initial_hostile: bool,
    /// The actor's authored relationship toward the player's faction, seeded
    /// into world state at session creation. Absent = neutral/non-following.
    /// When set, takes precedence over `initial_hostile` (which is shorthand
    /// for `{ stance: hostile, follows_player: false }`).
    #[serde(default)]
    pub initial_relationship: Option<ActorRelationship>,
    /// The element this actor's basic attacks deal (e.g. "physical", "fire").
    /// Resistances on the *target* are consulted against this key. Empty
    /// defaults to "physical".
    #[serde(default)]
    pub attack_kind: String,
    /// Damage reduction per damage kind (arbitrary element strings like
    /// "physical", "fire"). Each attack of that kind is reduced by the value;
    /// when it reaches zero the fully-resisted hit narrates `combat.no_effect`
    /// instead of `combat.attack_hit`. Partial resistance and weakness (via
    /// negative values) work through the same map.
    #[serde(default)]
    pub resistances: BTreeMap<String, i32>,
    #[serde(default)]
    pub skills: Vec<ActorSkillAssignment>,
    pub prompt_context: ActorPromptContext,
    #[serde(default)]
    pub transformations: Vec<ActorTransformation>,
    #[serde(default)]
    pub game_data: BTreeMap<String, String>,
    /// Conditions that free or unlock this actor from imprisonment. While they
    /// do not hold and the actor is in their home room, the actor is considered
    /// imprisoned: they cannot move on their own, cannot follow the player,
    /// cannot be charmed/converted via encirclement, and are not targeted by
    /// actors with `TargetsCivilians`. An actor with no conditions is never
    /// imprisoned.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub unlocked_when: Vec<Condition>,
    /// Authored things the player can say to this actor from the Talk panel.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub interactions: Vec<super::super::Interaction>,
    /// Optional shop stock sold by this actor when the player visits their room.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub shop_inventory: Vec<ShopListing>,
}

/// One item offered for sale by a merchant actor.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ShopListing {
    pub item_id: String,
    /// Optional override buy price; falls back to the item's `value`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub price: Option<u32>,
    /// Optional conditions gating when this listing appears in the shop.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub when: Vec<Condition>,
}

impl Default for ActorDefinition {
    fn default() -> Self {
        Self {
            id: String::new(),
            name: String::new(),
            title: None,
            room_id: String::new(),
            level: 1,
            initial_stats: BTreeMap::new(),
            initial_pair_stats: BTreeMap::new(),
            aliases: Vec::new(),
            tags: Vec::new(),
            capabilities: Vec::new(),
            profiles: Vec::new(),
            inspect_text: String::new(),
            appearance: None,
            memory_id: None,
            attackable: false,
            drops: BTreeMap::new(),
            initial_equipment: BTreeMap::new(),
            initial_inventory: BTreeMap::new(),
            xp_drop: 0,
            attack_interval_minutes: None,
            starts_away: false,
            initial_hostile: false,
            initial_relationship: None,
            attack_kind: String::new(),
            resistances: BTreeMap::new(),
            skills: Vec::new(),
            prompt_context: ActorPromptContext::default(),
            transformations: Vec::new(),
            game_data: BTreeMap::new(),
            unlocked_when: Vec::new(),
            interactions: Vec::new(),
            shop_inventory: Vec::new(),
        }
    }
}

impl ActorDefinition {
    /// Returns `"Name, title"` when a non-empty `title` is present, otherwise `name`.
    pub fn full_name(&self) -> String {
        match self
            .title
            .as_deref()
            .map(str::trim)
            .filter(|title| !title.is_empty())
        {
            Some(title) => format!("{}, {}", self.name, title),
            None => self.name.clone(),
        }
    }

    pub fn has_capability(&self, capability: ActorCapability) -> bool {
        self.capabilities.contains(&capability)
    }

    pub fn add_capability(&mut self, capability: ActorCapability) {
        if !self.has_capability(capability) {
            self.capabilities.push(capability);
        }
    }

    pub fn skill(&self, skill_id: &str) -> Option<&ActorSkillAssignment> {
        self.skills.iter().find(|skill| skill.id() == skill_id)
    }

    /// Whether the actor has no home room and therefore no spatial location.
    /// Offstage actors never participate in movement, room observation,
    /// combat, targeting, party, or proximity, but keep their identity,
    /// relationships, and conversation memory.
    pub fn is_offstage(&self) -> bool {
        self.room_id.trim().is_empty()
    }

    pub fn attack_interval_minutes(&self, default_minutes: u32) -> u32 {
        self.attack_interval_minutes.unwrap_or(default_minutes)
    }

    /// The element this actor's attacks deal, defaulting to "physical" when
    /// the pack omits `attack_kind`.
    pub fn attack_kind(&self) -> &str {
        if self.attack_kind.is_empty() {
            "physical"
        } else {
            &self.attack_kind
        }
    }
}

fn default_actor_level() -> u32 {
    1
}

/// A content-declared transformation stage for an actor (job change,
/// evolution, awakening, promotion, ...). The engine applies the first stage
/// whose trigger is met at a transformation checkpoint (e.g. when the actor
/// joins or follows the party), but never decides *what* transformations
/// mean — renames, stance changes, signals, and narration are pack-authored.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ActorTransformation {
    /// Stable stage id for state tracking (e.g. `"awakening"`). Applied
    /// stages are recorded as `transformed:{actor}:{id}` story variables and
    /// exposed through `WorldState::is_actor_transformed`.
    pub id: String,
    /// Condition under which the transformation applies.
    #[serde(default)]
    pub trigger: TransformationTrigger,
    /// Optional rename the actor takes on when transformed.
    #[serde(default)]
    pub rename: Option<TransformationRename>,
    /// Stance the actor adopts once transformed.
    #[serde(default)]
    pub stance: Option<String>,
    /// Whether the actor also follows/joins the player once transformed.
    #[serde(default = "default_transformation_follows")]
    pub follows_player: bool,
    /// Beat advance signals emitted when the transformation is applied.
    #[serde(default)]
    pub signals: Vec<String>,
    /// Override message keys used for the transformation's narration. When
    /// empty the engine uses the pack's standard `transformation.wake.*`
    /// narration keys, so all renames share one prose set by default.
    #[serde(default)]
    pub narration_keys: Vec<String>,
    /// Suppresses the transformation's narration entirely. Use for quiet state
    /// shifts — a villager's mood turning, an actor settling into a new role —
    /// where the pack narrates its own beat or nothing should be said at all.
    /// Without this, a shift with no `narration_keys` falls back to the
    /// `transformation.wake.*` prose, which would be wrong for it.
    #[serde(default)]
    pub silent: bool,
    /// Story variables set in WorldState when the transformation is applied.
    #[serde(default)]
    pub story_vars: std::collections::BTreeMap<String, String>,
    /// Optional stat adjustments applied immediately when this stage triggers
    /// (e.g. a boss Phase 2 attack/defense surge).
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub stat_deltas: BTreeMap<String, i32>,
    /// Optional runtime elemental resistance overrides replacing the actor's
    /// authored resistances once transformed (e.g. elemental stance shift).
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub resistance_overrides: BTreeMap<String, i32>,
    /// Optional attack damage kind override once transformed (e.g. `"fire"`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub attack_kind: Option<String>,
    /// Optional direct narration line rendered when this stage fires (useful for
    /// procedurally generated bosses without pre-authored message keys).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub inline_narration: Option<String>,
}

fn default_transformation_follows() -> bool {
    true
}

/// Condition a transformation stage waits on.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", tag = "kind")]
pub enum TransformationTrigger {
    /// Fires immediately whenever the transformation is evaluated.
    #[default]
    Always,
    /// Requires an (effective) stat to meet a threshold.
    Stat {
        /// Stat key, e.g. `"strength"`.
        stat: String,
        #[serde(default = "default_trigger_gte")]
        gte: i32,
    },
    /// Fires when a living actor's health falls to or below `percent` of its max HP.
    HealthBelowPercent { percent: u8 },
    /// Requires a story variable to equal `value`.
    StoryVar {
        key: String,
        #[serde(default)]
        value: String,
    },
}

fn default_trigger_gte() -> i32 {
    10
}

/// The identity a transformed actor takes on.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct TransformationRename {
    /// New display name (kept empty to keep the actor's current name).
    #[serde(default)]
    pub name: String,
    /// Blurb establishing who they really are (used in prompt grounding).
    #[serde(default)]
    pub who: String,
    /// Forgotten-memory fragment surfaced during the transformation.
    #[serde(default)]
    pub fragment: String,
    /// Inspect text shown after the transformation.
    #[serde(default)]
    pub inspect_text: Option<String>,
    /// Prompt context used for the transformed actor.
    #[serde(default)]
    pub prompt_context: Option<ActorPromptContext>,
}
