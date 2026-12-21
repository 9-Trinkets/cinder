mod actors;
mod items;
mod rooms;
mod text;

use super::*;
use crate::content::text_defs::{SystemTextDefinition, UiTextDefinition};
use crate::engine::state::{VariableDeclaration, WorldState};

#[derive(Debug, Clone)]
pub struct ContentPack {
    pub locale: String,
    pub settings: ContentSettingsDefinition,
    pub ui_text: UiTextDefinition,
    pub system_text: SystemTextDefinition,
    pub opening: OpeningDefinition,
    pub beats: BeatsDefinition,
    /// Content-driven scripted conversation sequences (opening exchanges,
    /// beat interstitials, etc.). Loaded from `sequences.json`.
    pub sequences: SequencesDefinition,
    pub menus: Vec<OpeningMenuDefinition>,
    pub movies: Vec<OpeningMovieDefinition>,
    pub presentation: PresentationDefinition,
    pub maps: Vec<MapDefinition>,
    pub rooms: Vec<RoomDefinition>,
    pub actors: Vec<ActorDefinition>,
    pub stats: StatsDefinition,
    pub actions: Vec<ActionDefinition>,
    pub movement: MovementConfigDefinition,
    pub behavior: BehaviorDefinition,
    pub speech: SpeechConfigDefinition,
    /// Pack-declared teleport network (permanent platforms, chalk capacity).
    pub teleports: TeleportNetworkDefinition,
    pub beat_objectives: BeatObjectivesDefinition,
    pub hooks: BTreeMap<String, Value>,
    pub speech_intents: SpeechIntentsConfig,
    pub items: Vec<ItemDefinition>,
    pub dynamic_store: std::sync::Arc<dyn crate::content::store::DynamicContentStore>,
    pub dynamic_items: std::sync::Arc<crate::content::store::DynamicItemRegistry>,
    pub dynamic_actors: std::sync::Arc<crate::content::store::DynamicActorRegistry>,
    pub dynamic_waves: std::sync::Arc<crate::content::store::DynamicWaveRegistry>,
    pub generator: std::sync::Arc<dyn crate::content::generator::DynamicContentGenerator>,
    pub prefetch: std::sync::Arc<crate::content::generator::PrefetchBuffer>,
    pub variables: BTreeMap<String, VariableDeclaration>,
    /// Per-actor leveling rules (XP thresholds, stat bonuses, future unlocks).
    pub levels: LevelingDefinition,
    /// Locale-authored templates for engine-emitted narration, keyed by
    /// message id. The engine never hardcodes player-facing prose; emit
    /// sites skip lines whose key the pack does not define. Entries may be
    /// plain strings (world narration) or voice-tagged handler messages.
    pub messages: BTreeMap<String, PackMessage>,
    pub skills: SkillsDefinition,
    pub waves: WavesDefinition,
    pub supply_drops: Vec<super::SupplyDropDefinition>,
    pub story_triggers: Vec<super::StoryTriggerDefinition>,
    pub dynamic_drops: std::sync::Arc<super::DynamicDropCatalog>,
    pub room_index: HashMap<String, usize>,
    pub actor_index: HashMap<String, usize>,
    pub action_index: HashMap<String, usize>,
    pub skill_index: HashMap<String, usize>,
}

/// A consumable item as a feature offers it: the item's own properties, read
/// from the item catalog.
#[derive(Debug, Clone, Copy)]
pub struct ConsumableView<'a> {
    pub id: &'a str,
    pub label: &'a str,
    pub aliases: &'a [String],
    pub tags: &'a [String],
    pub kind: ConsumableKind,
    pub hunger_recovery: u32,
    pub stamina_recovery: u32,
}

impl<'a> ConsumableView<'a> {
    /// The consumable view of `item`, when it is one.
    pub fn of(item: &'a ItemDefinition) -> Option<Self> {
        let spec = item.consumable.as_ref()?;
        Some(Self {
            id: &item.id,
            label: &item.label,
            aliases: &item.aliases,
            tags: &item.tags,
            kind: spec.kind,
            hunger_recovery: spec.hunger_recovery,
            stamina_recovery: spec.stamina_recovery,
        })
    }
}

#[derive(Debug, Clone, Copy)]
pub struct RoomConsumableRef<'a> {
    pub feature: &'a RoomFeatureDefinition,
    pub consumable: ConsumableView<'a>,
    /// How many the feature held when play started.
    pub initial_stock: u32,
}

impl ContentPack {
    pub fn skill(&self, id: &str) -> Option<&SkillDefinition> {
        self.skill_index
            .get(id)
            .and_then(|&index| self.skills.skills.get(index))
    }

    /// SP thresholds for a given skill. Uses skill's own thresholds if set,
    /// otherwise pack-level `skills.sp_thresholds`, otherwise engine default.
    pub fn skill_sp_thresholds(&self, skill_id: &str) -> &[u32] {
        if let Some(skill) = self.skill(skill_id) {
            if let Some(thresholds) = &skill.sp_thresholds {
                return thresholds.as_slice();
            }
        }
        if let Some(thresholds) = &self.skills.sp_thresholds {
            return thresholds.as_slice();
        }
        &crate::engine::skills::SKILL_SP_THRESHOLDS
    }

    /// The channel declared by the pack with this id (`settings.channels`).
    /// The implicit `local` same-room channel is never declared and is not
    /// returned; messaging wraps it directly.
    pub fn channel(&self, channel_id: &str) -> Option<&MessagingChannel> {
        self.settings
            .channels
            .iter()
            .find(|channel| channel.id == channel_id)
    }

    /// A scripted conversation sequence declared by the pack.
    pub fn sequence(&self, sequence_id: &str) -> Option<&ScriptedSequence> {
        self.sequences
            .sequences
            .iter()
            .find(|sequence| sequence.id == sequence_id)
    }

    pub fn hook(&self, hook_id: &str) -> Option<&Value> {
        self.hooks.get(hook_id)
    }

    pub fn command(&self, command_id: &str) -> Option<&ActionDefinition> {
        self.action(command_id)
    }

    pub fn content_event(&self, event_id: &str) -> Option<&ActionContentEvent> {
        self.actions
            .iter()
            .filter_map(|action| action.content_event.as_ref())
            .find(|event| event.id == event_id)
    }

    pub fn action(&self, action_id: &str) -> Option<&ActionDefinition> {
        self.action_index.get(action_id).map(|&i| &self.actions[i])
    }

    pub fn menu(&self, menu_id: &str) -> Option<&OpeningMenuDefinition> {
        self.menus.iter().find(|menu| menu.id == menu_id)
    }

    /// Advance table for an actor: their per-actor override if declared,
    /// otherwise the pack's shared `default` table. Empty means no leveling.
    pub fn level_table(&self, actor_id: &str) -> &[LevelDefinition] {
        self.levels
            .actors
            .get(actor_id)
            .map(Vec::as_slice)
            .unwrap_or(&self.levels.default)
    }

    /// The growth entry governing an actor's transition from the given level
    /// to the next (index `level - 1`). `None` when the table ends before that
    /// level (the actor has hit their cap) or leveling is disabled.
    pub fn level_definition(&self, actor_id: &str, level: u32) -> Option<&LevelDefinition> {
        if level == 0 {
            return None;
        }
        self.level_table(actor_id).get((level - 1) as usize)
    }

    /// XP an actor at `level` needs to reach the next level.
    pub fn xp_required_for_next_level(&self, actor_id: &str, level: u32) -> Option<u32> {
        self.level_definition(actor_id, level)
            .map(|lvl| lvl.exp_required)
    }

    /// Ordered ids of the sidebar sections currently visible for `state`,
    /// honoring each section's `when` conditions. Callers render sections in
    /// this order and skip ids their renderer registry doesn't know.
    pub fn visible_sidebar_sections(&self, state: &WorldState) -> Vec<String> {
        self.settings
            .sidebar
            .sections
            .iter()
            .filter(|section| {
                crate::engine::conditions::all_hold(
                    &section.when,
                    &crate::engine::conditions::ConditionContext::new(
                        self,
                        state,
                        &state.current_room_id,
                    ),
                )
            })
            .map(|section| section.id.clone())
            .collect()
    }

    /// rules ("truthy" = any non-empty value other than "false"/"0").
    pub fn story_var_is_truthy(&self, state: &WorldState, key: &str) -> bool {
        crate::engine::conditions::story_var_is_truthy(state, key)
    }
}
