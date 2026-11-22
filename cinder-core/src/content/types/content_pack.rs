use super::*;
use crate::content::text_defs::{SystemTextDefinition, UiTextDefinition};
use crate::engine::state::{VariableDeclaration, WorldState};
use std::collections::BTreeSet;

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

    pub fn map_for_room(&self, room_id: &str) -> Option<&MapDefinition> {
        self.maps
            .iter()
            .find(|map| map.rooms.iter().any(|room| room.room_id == room_id))
    }

    /// The floor a room belongs to (e.g. "1F", "2F", "B1"), checking the room definition first
    /// and falling back to the room's map definition.
    pub fn room_floor(&self, room_id: &str) -> Option<&str> {
        if let Some(room) = self.room(room_id) {
            if let Some(floor) = &room.floor {
                return Some(floor.as_str());
            }
        }
        self.map_for_room(room_id)
            .and_then(|map| map.floor.as_deref())
    }

    pub fn room(&self, room_id: &str) -> Option<&RoomDefinition> {
        self.room_index.get(room_id).map(|&i| &self.rooms[i])
    }

    pub fn feature(&self, room_id: &str, feature_id: &str) -> Option<&RoomFeatureDefinition> {
        self.room(room_id)?
            .features
            .iter()
            .find(|feature| feature.id == feature_id)
    }

    /// What inspecting a feature reads right now: the first description whose
    /// conditions hold, else its plain text.
    pub fn feature_inspect_text(
        &self,
        state: &WorldState,
        room_id: &str,
        feature: &RoomFeatureDefinition,
    ) -> String {
        feature
            .descriptions
            .iter()
            .find(|description| {
                crate::engine::conditions::all_hold(
                    &description.when,
                    &crate::engine::conditions::ConditionContext::new(self, state, room_id),
                )
            })
            .map(|description| description.inspect_text.clone())
            .unwrap_or_else(|| feature.inspect_text.clone())
    }

    /// Whether an exit leaving `from_room_id` can be seen and used right now.
    pub fn exit_is_open(
        &self,
        state: &WorldState,
        from_room_id: &str,
        exit: &RoomExitDefinition,
    ) -> bool {
        crate::engine::conditions::all_hold(
            &exit.when,
            &crate::engine::conditions::ConditionContext::new(self, state, from_room_id),
        )
    }

    /// Exit resolution for the player, honouring exit conditions: an exit whose
    /// conditions do not hold is invisible and won't be resolved (as if it
    /// didn't exist).
    pub fn resolve_exit_for<'a>(
        &'a self,
        state: &WorldState,
        room_id: &str,
        raw_target: &str,
    ) -> Option<&'a RoomExitDefinition> {
        let target = raw_target.trim().to_ascii_lowercase();
        let target_without_the = target.strip_prefix("the ").unwrap_or(&target).trim();
        let target_without_to = target.strip_prefix("to ").unwrap_or(&target).trim();
        let target_without_to_the = target_without_to
            .strip_prefix("the ")
            .unwrap_or(target_without_to)
            .trim();

        self.room(room_id)?.exits.iter().find(|exit| {
            if !self.exit_is_open(state, room_id, exit) {
                return false;
            }

            let matches_candidate = |cand: &str| {
                let cand_lower = cand.to_ascii_lowercase();
                let cand_without_the = cand_lower
                    .strip_prefix("the ")
                    .unwrap_or(&cand_lower)
                    .trim();
                let cand_without_to = cand_lower.strip_prefix("to ").unwrap_or(&cand_lower).trim();
                let cand_without_to_the = cand_without_to
                    .strip_prefix("the ")
                    .unwrap_or(cand_without_to)
                    .trim();

                cand_lower == target
                    || cand_lower == target_without_the
                    || cand_lower == target_without_to
                    || cand_lower == target_without_to_the
                    || cand_without_the == target
                    || cand_without_the == target_without_the
                    || cand_without_to == target
                    || cand_without_to == target_without_to
                    || cand_without_to_the == target
                    || cand_without_to_the == target_without_to_the
            };

            matches_candidate(&exit.label)
                || exit.room_id.eq_ignore_ascii_case(&target)
                || exit.room_id.eq_ignore_ascii_case(target_without_the)
                || exit.aliases.iter().any(|alias| matches_candidate(alias))
                || self
                    .room(&exit.room_id)
                    .is_some_and(|r| matches_candidate(&r.title))
        })
    }

    pub fn actor(&self, actor_id: &str) -> Option<&ActorDefinition> {
        let clean_id = actor_id.trim();
        if let Some(&i) = self.actor_index.get(clean_id) {
            return Some(&self.actors[i]);
        }
        if let Some(actor) = self.dynamic_actors.get(clean_id) {
            return Some(actor);
        }
        let lower_id = clean_id.to_ascii_lowercase();
        if lower_id != clean_id {
            if let Some(&i) = self.actor_index.get(&lower_id) {
                return Some(&self.actors[i]);
            }
            if let Some(actor) = self.dynamic_actors.get(&lower_id) {
                return Some(actor);
            }
        }
        if let Ok(Some(actor)) = self.dynamic_store.get_actor("default", clean_id) {
            self.dynamic_actors.insert(actor);
            return self.dynamic_actors.get(clean_id);
        }
        if lower_id != clean_id {
            if let Ok(Some(actor)) = self.dynamic_store.get_actor("default", &lower_id) {
                self.dynamic_actors.insert(actor);
                return self.dynamic_actors.get(&lower_id);
            }
        }
        clean_id.rsplit_once('-').and_then(|(prefix, suffix)| {
            suffix
                .parse::<u32>()
                .ok()
                .and_then(|_| self.actor_index.get(prefix))
                .map(|&i| &self.actors[i])
                .or_else(|| self.dynamic_actors.get(prefix))
        })
    }

    pub fn all_actors(&self) -> Vec<&ActorDefinition> {
        if let Ok(store_actors) = self.dynamic_store.get_actors("default") {
            for actor in store_actors {
                self.dynamic_actors.insert(actor);
            }
        }
        let mut all = self.actors.iter().collect::<Vec<_>>();
        all.extend(self.dynamic_actors.all());
        all
    }

    pub fn insert_dynamic_actor(&self, actor: ActorDefinition) {
        let _ = self.dynamic_store.save_actor("default", &actor);
        self.dynamic_actors.insert(actor);
    }

    pub fn insert_dynamic_actors(&self, actors: impl IntoIterator<Item = ActorDefinition>) {
        for actor in actors {
            self.insert_dynamic_actor(actor);
        }
    }

    pub fn insert_dynamic_wave(&self, wave: WaveDefinition) {
        let _ = self.dynamic_store.save_wave("default", &wave);
        self.dynamic_waves.insert(wave);
    }

    pub fn wave(&self, id: &str) -> Option<&WaveDefinition> {
        let clean_id = id.trim();
        if let Some(wave) = self.dynamic_waves.get(clean_id) {
            return Some(wave);
        }
        for controller in self.waves.controllers() {
            if let Some(wave) = controller.waves.iter().find(|w| w.id == clean_id) {
                return Some(wave);
            }
        }
        if let Ok(Some(wave)) = self.dynamic_store.get_wave("default", clean_id) {
            self.dynamic_waves.insert(wave);
            return self.dynamic_waves.get(clean_id);
        }
        None
    }

    /// Whether `actor_id` is authored without a home room and is therefore
    /// offstage (no spatial participation). Unknown actor ids are treated as
    /// onstage so callers can't accidentally hide a real actor.
    pub fn actor_is_offstage(&self, actor_id: &str) -> bool {
        self.actor(actor_id)
            .is_some_and(|actor| actor.is_offstage())
    }

    /// Iterates the actors that occupy the world (onstage), excluding those
    /// authored offstage. Spatial mechanics iterate this instead of
    /// `self.actors` so the offstage rule lives in exactly one place.
    pub fn onstage_actors(&self) -> impl Iterator<Item = &ActorDefinition> {
        self.actors.iter().filter(|actor| !actor.is_offstage())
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

    /// Whether `actor_id` is the player-controlled actor. Packs may declare
    /// the player as an ordinary actor entry (id matching
    /// `combat.player_actor_id`); every NPC-oriented loop must skip it.
    pub fn is_player_actor(&self, actor_id: &str) -> bool {
        (!self.settings.combat.player_actor_id.is_empty()
            && actor_id == self.settings.combat.player_actor_id)
            || actor_id == "player"
            || actor_id.starts_with("viewer:")
    }

    /// Resolves a teleport target into its destination room id plus whether
    /// that destination is a permanent platform rather than a temporary chalk
    /// anchor. Permanent platforms are resolved first and only while their
    /// conditions hold; otherwise armed chalk anchors win.
    pub fn resolve_teleport_target(
        &self,
        state: &WorldState,
        target: &str,
    ) -> Option<(String, bool)> {
        let target = target.trim().to_ascii_lowercase();
        for anchor in &self.teleports.permanent_anchors {
            if self.teleport_anchor_is_armed(state, anchor)
                && (anchor.room_id.eq_ignore_ascii_case(&target)
                    || anchor
                        .aliases
                        .iter()
                        .any(|alias| alias.eq_ignore_ascii_case(&target)))
            {
                return Some((anchor.room_id.clone(), true));
            }
        }
        state.chalk_anchors.iter().find_map(|room_id| {
            let title_matches = self
                .room(room_id)
                .is_some_and(|room| room.title.eq_ignore_ascii_case(&target));
            if room_id.eq_ignore_ascii_case(&target) || title_matches {
                Some((room_id.clone(), false))
            } else {
                None
            }
        })
    }

    /// Whether a permanent teleport platform is armed right now.
    pub fn teleport_anchor_is_armed(
        &self,
        state: &WorldState,
        anchor: &TeleportAnchorDefinition,
    ) -> bool {
        crate::engine::conditions::all_hold(
            &anchor.when,
            &crate::engine::conditions::ConditionContext::new(self, state, &anchor.room_id),
        )
    }

    /// Whether any teleport destination is currently reachable: an armed
    /// permanent platform or at least one chalk anchor.
    pub fn has_any_teleport_destination(&self, state: &WorldState) -> bool {
        !state.chalk_anchors.is_empty()
            || self
                .teleports
                .permanent_anchors
                .iter()
                .any(|anchor| self.teleport_anchor_is_armed(state, anchor))
    }

    /// Whether `room_id` hosts a permanent teleport platform.
    pub fn is_permanent_teleport_room(&self, room_id: &str) -> bool {
        self.teleports
            .permanent_anchors
            .iter()
            .any(|anchor| anchor.room_id == room_id)
    }

    /// The actor's transformation stage that has been applied to them, if any.
    /// Returns the first applied stage the actor actually declares.
    pub fn applied_transformation<'a>(
        &'a self,
        state: &WorldState,
        actor_id: &str,
    ) -> Option<&'a ActorTransformation> {
        let actor = self.actor(actor_id)?;
        state
            .transformed_stages(actor_id)
            .iter()
            .find_map(|stage_id| {
                actor
                    .transformations
                    .iter()
                    .find(|stage| &stage.id == stage_id)
            })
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

    /// Whether player item transfers (taking items) are declaratively enabled
    /// by an action in this pack.
    pub fn player_can_take_items(&self) -> bool {
        self.actions
            .iter()
            .any(|a| a.player_enabled && a.verb_kind() == ActionVerbKind::Take)
    }

    /// Whether player item transfers (dropping items) are declaratively enabled
    /// by an action in this pack.
    pub fn player_can_drop_items(&self) -> bool {
        self.actions
            .iter()
            .any(|a| a.player_enabled && a.verb_kind() == ActionVerbKind::Drop)
    }

    pub fn action(&self, action_id: &str) -> Option<&ActionDefinition> {
        self.action_index.get(action_id).map(|&i| &self.actions[i])
    }

    /// The command that carries out an interaction, and whether `input` is one
    /// of the aliases or label an interaction declares for itself.
    pub fn interaction_alias_command(&self, input: &str) -> Option<&ActionDefinition> {
        let is_alias = |interaction: &super::Interaction| {
            interaction.label.eq_ignore_ascii_case(input)
                || interaction
                    .aliases
                    .iter()
                    .any(|alias| alias.eq_ignore_ascii_case(input))
        };
        let declared = self
            .actors
            .iter()
            .any(|actor| actor.interactions.iter().any(is_alias))
            || self.rooms.iter().any(|room| {
                room.features
                    .iter()
                    .any(|feature| feature.interactions.iter().any(is_alias))
            });
        if !declared {
            return None;
        }
        self.actions.iter().find(|action| {
            action.player_enabled && action.has_effect(CommandEffect::UseInteraction)
        })
    }

    pub fn menu(&self, menu_id: &str) -> Option<&OpeningMenuDefinition> {
        self.menus.iter().find(|menu| menu.id == menu_id)
    }

    pub fn item(&self, item_id: &str) -> Option<&ItemDefinition> {
        let clean_id = item_id.trim();
        if let Some(item) = self.items.iter().find(|item| item.id == clean_id) {
            return Some(item);
        }
        let lower_id = clean_id.to_ascii_lowercase();
        if lower_id != clean_id {
            if let Some(item) = self.items.iter().find(|item| item.id == lower_id) {
                return Some(item);
            }
        }
        if let Some(item) = self.dynamic_items.get(clean_id) {
            return Some(item);
        }
        if lower_id != clean_id {
            if let Some(item) = self.dynamic_items.get(&lower_id) {
                return Some(item);
            }
        }
        if let Ok(Some(item)) = self.dynamic_store.get_item("default", clean_id) {
            self.dynamic_items.insert(item);
            return self.dynamic_items.get(clean_id);
        }
        if lower_id != clean_id {
            if let Ok(Some(item)) = self.dynamic_store.get_item("default", &lower_id) {
                self.dynamic_items.insert(item);
                return self.dynamic_items.get(&lower_id);
            }
        }
        if lower_id.starts_with("husk-")
            || lower_id.starts_with("husk_")
            || lower_id.contains("husk")
        {
            let item = crate::content::dynamic_generator::generate_husk_for_id(clean_id);
            self.dynamic_items.insert(item);
            return self
                .dynamic_items
                .get(clean_id)
                .or_else(|| self.dynamic_items.get(&lower_id));
        }
        None
    }

    pub fn all_items(&self) -> Vec<&ItemDefinition> {
        if let Ok(store_items) = self.dynamic_store.get_items("default") {
            for item in store_items {
                self.dynamic_items.insert(item);
            }
        }
        let mut all = self.items.iter().collect::<Vec<_>>();
        all.extend(self.dynamic_items.all());
        all
    }

    pub fn insert_dynamic_item(&self, item: ItemDefinition) {
        let _ = self.dynamic_store.save_item("default", &item);
        self.dynamic_items.insert(item);
    }

    pub fn insert_dynamic_items(&self, items: impl IntoIterator<Item = ItemDefinition>) {
        for item in items {
            self.insert_dynamic_item(item);
        }
    }

    /// Display label for an item, falling back to a clean label or raw id when the item is
    /// unknown so callers always have a renderable name.
    pub fn item_label<'a>(&'a self, item_id: &'a str) -> &'a str {
        if let Some(item) = self.item(item_id) {
            return item.label.as_str();
        }
        let lower = item_id.trim().to_ascii_lowercase();
        if lower.starts_with("husk-") || lower.starts_with("husk_") || lower.contains("husk") {
            if lower.contains("stalker") {
                return "Slime Stalker Husk";
            } else if lower.contains("crawler") {
                return "Frost Crawler Husk";
            } else if lower.contains("burrower") {
                return "Chitin Burrower Husk";
            } else if lower.contains("hulk") {
                return "Spore Hulk Husk";
            } else if lower.contains("strider") {
                return "Thorn Strider Husk";
            } else {
                return "Slime Mite Husk";
            }
        }
        item_id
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

    /// The map (board) id a room belongs to, or an empty string when the room
    /// is on no map.
    pub fn board_id_for_room(&self, room_id: &str) -> String {
        self.map_for_room(room_id)
            .map(|map| map.id.clone())
            .unwrap_or_default()
    }
    /// rules ("truthy" = any non-empty value other than "false"/"0").
    pub fn story_var_is_truthy(&self, state: &WorldState, key: &str) -> bool {
        crate::engine::conditions::story_var_is_truthy(state, key)
    }

    pub fn resolve_item_in_scope<'a>(
        &'a self,
        state: &WorldState,
        current_room_id: &str,
        raw_target: &str,
    ) -> Option<&'a ItemDefinition> {
        let target = raw_target.trim().to_ascii_lowercase();
        self.all_items().into_iter().find(|item| {
            (state.has_item(&item.id)
                || state.has_item_in_storage(
                    &item.id,
                    super::ItemStorageTarget::CurrentRoom,
                    current_room_id,
                )
                || state
                    .takeable_feature_items(self, current_room_id)
                    .iter()
                    .any(|(_, id, _)| id.eq_ignore_ascii_case(&item.id)))
                && (item.id.eq_ignore_ascii_case(&target)
                    || item.label.eq_ignore_ascii_case(&target)
                    || item
                        .tags
                        .iter()
                        .any(|tag| tag.eq_ignore_ascii_case(&target))
                    || item
                        .aliases
                        .iter()
                        .any(|alias| alias.eq_ignore_ascii_case(&target)))
        })
    }

    /// An actor with no entry in movement.json simply has no target rules -- it still
    /// Gets movement rules for a concrete actor instance, checking specific actor ID first,
    /// then any matching tags (such as `template:<template_id>` or `<archetype>`), then prefix fallbacks.
    pub fn movement_rules_for_actor(
        &self,
        actor: &ActorDefinition,
    ) -> ActorMovementRulesDefinition {
        if let Some(rules) = self.movement.actors.get(&actor.id) {
            return rules.clone();
        }
        for tag in &actor.tags {
            if let Some(rules) = self.movement.actors.get(tag.as_str()) {
                return rules.clone();
            }
            if let Some(stripped) = tag.strip_prefix("template:") {
                if let Some(rules) = self.movement.actors.get(stripped) {
                    return rules.clone();
                }
            }
        }
        self.movement_rules(&actor.id)
    }

    /// gets NPC turns like any other actor. Never returns None.
    pub fn movement_rules(&self, actor_id: &str) -> ActorMovementRulesDefinition {
        if let Some(rules) = self.movement.actors.get(actor_id) {
            return rules.clone();
        }
        if let Some(actor) = self.actor(actor_id) {
            for tag in &actor.tags {
                if let Some(rules) = self.movement.actors.get(tag.as_str()) {
                    return rules.clone();
                }
                if let Some(stripped) = tag.strip_prefix("template:") {
                    if let Some(rules) = self.movement.actors.get(stripped) {
                        return rules.clone();
                    }
                }
            }
        }
        self.movement
            .actors
            .iter()
            .filter(|(template_id, _)| {
                actor_id
                    .strip_prefix(template_id.as_str())
                    .is_some_and(|suffix| {
                        suffix.strip_prefix('-').is_some_and(|counter| {
                            !counter.is_empty() && counter.chars().all(|ch| ch.is_ascii_digit())
                        })
                    })
            })
            .max_by_key(|(template_id, _)| template_id.len())
            .map(|(_, rules)| rules)
            .cloned()
            .unwrap_or_default()
    }

    pub fn room_is_reachable(&self, room_id: &str) -> bool {
        !self
            .movement
            .unreachable_rooms
            .iter()
            .any(|id| id == room_id)
    }

    /// Rooms directly connected to `room_id` by an exit in either direction.
    /// Every room reachable from `start_room_id` by walking exits — i.e. the
    /// connected board the player is on. Scripted transitions (like a ladder
    /// descent action) are not exits, so separate boards stay separate.
    pub fn reachable_room_ids(&self, start_room_id: &str) -> std::collections::BTreeSet<String> {
        let mut seen = std::collections::BTreeSet::new();
        let mut queue = std::collections::VecDeque::from([start_room_id.to_string()]);
        while let Some(room_id) = queue.pop_front() {
            if !seen.insert(room_id.clone()) {
                continue;
            }
            for neighbor in self.adjacent_room_ids(&room_id) {
                if !seen.contains(&neighbor) {
                    queue.push_back(neighbor);
                }
            }
        }
        seen
    }

    pub fn adjacent_room_ids(&self, room_id: &str) -> Vec<String> {
        let mut neighbors: Vec<String> = Vec::new();
        if let Some(room) = self.room(room_id) {
            for exit in &room.exits {
                if exit.room_id == room_id
                    || !exit.when.is_empty()
                    || neighbors.contains(&exit.room_id)
                {
                    continue;
                }
                neighbors.push(exit.room_id.clone());
            }
        }
        for other in &self.rooms {
            if other.id == room_id {
                continue;
            }
            let points_back = other
                .exits
                .iter()
                .any(|exit| exit.room_id == room_id && exit.when.is_empty());
            if points_back && !neighbors.contains(&other.id) {
                neighbors.push(other.id.clone());
            }
        }
        neighbors
    }

    pub fn resolve_actor(&self, raw_target: &str) -> Option<&ActorDefinition> {
        let target = raw_target.trim().to_ascii_lowercase();
        self.actors.iter().find(|actor| {
            actor.name.eq_ignore_ascii_case(&target)
                || actor.id.eq_ignore_ascii_case(&target)
                || actor
                    .aliases
                    .iter()
                    .any(|alias| alias.eq_ignore_ascii_case(&target))
        })
    }

    pub fn resolve_feature_in_room<'a>(
        &'a self,
        room_id: &str,
        raw_target: &str,
    ) -> Option<&'a RoomFeatureDefinition> {
        let target = raw_target.trim().to_ascii_lowercase();
        self.room(room_id)?.features.iter().find(|feature| {
            feature.label.eq_ignore_ascii_case(&target)
                || feature.id.eq_ignore_ascii_case(&target)
                || feature
                    .aliases
                    .iter()
                    .any(|alias| alias.eq_ignore_ascii_case(&target))
        })
    }

    pub fn room_consumables<'a>(&'a self, room_id: &str) -> Vec<RoomConsumableRef<'a>> {
        self.room(room_id)
            .map(|room| {
                room.features
                    .iter()
                    .flat_map(|feature| {
                        feature.items.iter().filter_map(move |(item_id, stock)| {
                            let consumable = ConsumableView::of(self.item(item_id)?)?;
                            Some(RoomConsumableRef {
                                feature,
                                consumable,
                                initial_stock: *stock,
                            })
                        })
                    })
                    .collect()
            })
            .unwrap_or_default()
    }

    pub fn room_consumable<'a>(
        &'a self,
        room_id: &str,
        feature_id: &str,
        consumable_id: &str,
    ) -> Option<RoomConsumableRef<'a>> {
        self.room(room_id)?.features.iter().find_map(|feature| {
            if feature.id != feature_id {
                return None;
            }
            let initial_stock = *feature.items.get(consumable_id)?;
            let consumable = ConsumableView::of(self.item(consumable_id)?)?;
            Some(RoomConsumableRef {
                feature,
                consumable,
                initial_stock,
            })
        })
    }

    pub fn crafted_current_room_item_ids(&self) -> BTreeSet<String> {
        self.actions
            .iter()
            .filter(|action| {
                action
                    .item_creation
                    .as_ref()
                    .is_some_and(|ic| ic.storage == ActionItemStorageTarget::CurrentRoom)
            })
            .filter_map(|action| {
                action
                    .item_creation
                    .as_ref()
                    .map(|ic| ic.creates_item.clone())
            })
            .collect()
    }

    /// Template for a pack-authored engine message, if the pack defines it.
    pub fn message(&self, key: &str) -> Option<&str> {
        self.messages.get(key).map(|message| message.text())
    }

    /// Who voices a pack-authored engine message. Unknown keys are world
    /// narration, so packs that never tag a voice keep their current styling.
    pub fn message_voice(&self, key: &str) -> PackMessageVoice {
        self.messages
            .get(key)
            .map(PackMessage::voice)
            .unwrap_or_default()
    }

    /// Optional speaker actor ID for a speaker-voiced pack message.
    pub fn message_speaker(&self, key: &str) -> Option<&str> {
        self.messages.get(key).and_then(PackMessage::speaker)
    }

    /// Optional target actor ID for a speaker-voiced pack message.
    pub fn message_target(&self, key: &str) -> Option<&str> {
        self.messages.get(key).and_then(PackMessage::target)
    }

    /// Render a pack-authored engine message, if the pack defines it.
    pub fn render_message(&self, key: &str, replacements: &[(&str, &str)]) -> Option<String> {
        self.render_template(self.message(key)?, replacements)
            .into()
    }

    /// Player-facing name of a stat (`stat.<id>` message), falling back to the
    /// raw id for packs that do not define one.
    pub fn stat_label(&self, stat_id: &str) -> String {
        self.message(&format!("stat.{stat_id}"))
            .unwrap_or(stat_id)
            .to_string()
    }

    /// Joins display labels with the locale's list separator (`, ` in English,
    /// `、` in Chinese).
    pub fn join_list<S: AsRef<str>>(&self, items: &[S]) -> String {
        let separator = self.message("list.separator").unwrap_or(", ");
        items
            .iter()
            .map(AsRef::as_ref)
            .collect::<Vec<_>>()
            .join(separator)
    }

    /// Joins labels as natural prose ("a and b", "a, b, and c"), using the
    /// locale's `list.*` messages for the conjunctions.
    pub fn join_list_natural(&self, mut items: Vec<String>) -> Option<String> {
        match items.len() {
            0 => None,
            1 => items.pop(),
            2 => {
                let template = self.message("list.pair").unwrap_or("{a} and {b}");
                Some(self.render_template(template, &[("a", &items[0]), ("b", &items[1])]))
            }
            _ => {
                let last = items.pop().expect("non-empty list");
                let template = self.message("list.last").unwrap_or("{rest}, and {last}");
                let rest = self.join_list(&items);
                Some(self.render_template(template, &[("rest", &rest), ("last", &last)]))
            }
        }
    }

    pub fn render_template(&self, template: &str, replacements: &[(&str, &str)]) -> String {
        let mut rendered = template.to_string();
        for (key, value) in replacements {
            rendered = rendered.replace(&format!("{{{key}}}"), value);
        }
        clean_double_determiners(&rendered)
    }
}

fn clean_double_determiners(text: &str) -> String {
    let mut result = text.to_string();
    let patterns = [
        (" from the The ", " from the "),
        (" to the The ", " to the "),
        (" in the The ", " in the "),
        (" into the The ", " into the "),
        (" toward the The ", " toward the "),
        (" the The ", " the "),
        (" the the ", " the "),
        (" The The ", " The "),
        (" a A ", " a "),
        (" a a ", " a "),
        (" an An ", " an "),
        (" an an ", " an "),
    ];
    for (from, to) in patterns {
        while result.contains(from) {
            result = result.replace(from, to);
        }
    }
    result
}
