use super::*;
use crate::content::types::{ActorDefinition, ContentPack};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

/// Per-actor world knowledge and runtime placements: room overrides, observed
////known rooms and features, known actors, recent observations, spawned and
/// renamed actors, and applied transformation stages.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ActorRegistry {
    pub actor_room_overrides: BTreeMap<String, String>,
    pub actor_known_room_ids: BTreeMap<String, BTreeSet<String>>,
    pub actor_observed_room_ids: BTreeMap<String, BTreeSet<String>>,
    pub actor_known_feature_ids: BTreeMap<String, BTreeSet<String>>,
    pub actor_known_actor_ids: BTreeMap<String, BTreeSet<String>>,
    pub actor_recent_observation_notes: BTreeMap<String, Vec<String>>,
    /// Dynamically spawned actors instantiated at runtime from templates.
    #[serde(default)]
    pub spawned_actors: BTreeMap<String, ActorDefinition>,
    /// Runtime name overrides for actors (e.g. awakened names).
    #[serde(default)]
    pub actor_name_overrides: BTreeMap<String, String>,
    /// Transformation stages applied per actor, in application order (e.g.
    /// `"sakhra" -> ["awakening"]`). Awakening is simply the `"awakening"`
    /// stage of a transformation.
    #[serde(default)]
    pub transformed_stages: BTreeMap<String, Vec<String>>,
}

impl WorldState {
    pub fn actor_room_id<'a>(&'a self, actor_id: &str, default_room_id: &'a str) -> &'a str {
        self.actors
            .actor_room_overrides
            .get(actor_id)
            .map(String::as_str)
            .unwrap_or(default_room_id)
    }

    /// The actor's resolved current room: their override if one exists,
    /// otherwise the home room declared in content (empty for unknown actors).
    pub fn actor_current_room_id<'a>(
        &'a self,
        content: &'a ContentPack,
        actor_id: &str,
    ) -> &'a str {
        if content.is_player_actor(actor_id) {
            return &self.current_room_id;
        }
        if let Some(room_id) = self.actors.actor_room_overrides.get(actor_id) {
            return room_id;
        }
        self.actor(content, actor_id)
            .map(|actor| actor.room_id.as_str())
            .unwrap_or_default()
    }

    /// Sets the actor's current room location override.
    pub fn set_actor_room(&mut self, actor_id: &str, room_id: &str) {
        self.actors
            .actor_room_overrides
            .insert(actor_id.to_string(), room_id.to_string());
    }

    /// Whether `actor_id` is physically present in `room_id` right now.
    /// The single presence predicate: resolves the actor's current room and
    /// returns `false` for offstage actors, so no caller relies on the
    /// sentinel empty room id "never matching" a real room.
    pub fn actor_is_in_room(&self, content: &ContentPack, actor_id: &str, room_id: &str) -> bool {
        let Some(actor) = self.actor(content, actor_id) else {
            return false;
        };
        if actor.is_offstage() {
            return false;
        }
        if self.actor_is_defeated(actor_id, &content.settings.combat.health_stat_id) {
            return false;
        }
        self.actor_room_id(actor_id, &actor.room_id) == room_id
    }

    /// Whether `actor_id` is currently hostile to the player.
    pub fn is_hostile_actor(&self, content: &ContentPack, actor_id: &str) -> bool {
        let stance = self.stance(actor_id);
        stance == ActorStance::Hostile
            || (stance != ActorStance::Allied
                && self
                    .actor(content, actor_id)
                    .is_some_and(|a| a.tags.iter().any(|t| t == "enemy" || t == "alien")))
    }

    /// IDs of all living, onstage hostile actors currently in `room_id`.
    pub fn living_hostiles_in_room(&self, content: &ContentPack, room_id: &str) -> Vec<String> {
        let health_stat = &content.settings.combat.health_stat_id;
        self.actors(content)
            .filter(|actor| {
                !self.actor_is_defeated(&actor.id, health_stat)
                    && !self.actor_is_offstage(content, &actor.id)
                    && self.actor_room_id(&actor.id, &actor.room_id) == room_id
                    && self.is_hostile_actor(content, &actor.id)
            })
            .map(|actor| actor.id.clone())
            .collect()
    }

    /// Whether an actor is currently locked in a cell or cage and unable to
    /// move, be converted by charm encirclement, or follow the player.
    pub fn actor_is_imprisoned(&self, content: &ContentPack, actor_id: &str) -> bool {
        let Some(actor) = self.actor(content, actor_id) else {
            return false;
        };
        !actor.unlocked_when.is_empty()
            && !crate::engine::conditions::all_hold(
                &actor.unlocked_when,
                &crate::engine::conditions::ConditionContext::new(content, self, &actor.room_id),
            )
            && (actor.room_id.is_empty()
                || self.actor_is_in_room(content, actor_id, &actor.room_id))
    }

    pub fn actor_has_visited_room(&self, actor_id: &str, room_id: &str) -> bool {
        self.actors
            .actor_known_room_ids
            .get(actor_id)
            .is_some_and(|rooms| rooms.contains(room_id))
    }

    pub fn mark_actor_room_visited(&mut self, actor_id: &str, room_id: &str) {
        self.actors
            .actor_known_room_ids
            .entry(actor_id.to_string())
            .or_default()
            .insert(room_id.to_string());
        if actor_id == "player" || actor_id == self.player_actor_id {
            self.record_player_recent_room(room_id);
        }
    }

    pub fn record_player_recent_room(&mut self, room_id: &str) {
        if room_id.is_empty() {
            return;
        }
        self.player_recent_room_ids.retain(|r| r != room_id);
        self.player_recent_room_ids.insert(0, room_id.to_string());
        self.player_recent_room_ids.truncate(4);
    }

    pub fn actor_has_seen_feature(&self, actor_id: &str, room_id: &str, feature_id: &str) -> bool {
        self.actors
            .actor_known_feature_ids
            .get(actor_id)
            .is_some_and(|features| features.contains(&feature_key(room_id, feature_id)))
    }

    pub fn mark_actor_feature_seen(&mut self, actor_id: &str, room_id: &str, feature_id: &str) {
        self.actors
            .actor_known_feature_ids
            .entry(actor_id.to_string())
            .or_default()
            .insert(feature_key(room_id, feature_id));
    }

    pub fn actor_has_studied_actor(&self, actor_id: &str, target_actor_id: &str) -> bool {
        self.actors
            .actor_known_actor_ids
            .get(actor_id)
            .is_some_and(|actors| actors.contains(target_actor_id))
    }

    pub fn mark_actor_studied_actor(&mut self, actor_id: &str, target_actor_id: &str) {
        self.actors
            .actor_known_actor_ids
            .entry(actor_id.to_string())
            .or_default()
            .insert(target_actor_id.to_string());
    }

    pub fn push_actor_observation_note(&mut self, actor_id: &str, note: String) {
        let notes = self
            .actors
            .actor_recent_observation_notes
            .entry(actor_id.to_string())
            .or_default();
        notes.push(note);
        if notes.len() > 6 {
            notes.drain(..notes.len() - 6);
        }
    }

    pub fn actor_recent_observation_notes(&self, actor_id: &str) -> &[String] {
        self.actors
            .actor_recent_observation_notes
            .get(actor_id)
            .map(Vec::as_slice)
            .unwrap_or(&[])
    }

    pub fn mark_actor_observed_room(&mut self, actor_id: &str, room_id: &str) {
        self.actors
            .actor_observed_room_ids
            .entry(actor_id.to_string())
            .or_default()
            .insert(room_id.to_string());
    }

    /// Counts onstage, undefeated actors that match `template_id` or were spawned from it.
    pub fn active_spawned_actor_count(&self, content: &ContentPack, template_id: &str) -> usize {
        let health_stat_id = if content.settings.combat.health_stat_id.is_empty() {
            "hp"
        } else {
            &content.settings.combat.health_stat_id
        };
        let prefix = format!("{template_id}-");
        let template_tag = format!("template:{template_id}");
        self.onstage_actors(content)
            .filter(|actor| {
                (actor.id == template_id
                    || actor.id.starts_with(&prefix)
                    || actor
                        .tags
                        .iter()
                        .any(|t| t == template_id || t == &template_tag))
                    && !self.actor_is_defeated(&actor.id, health_stat_id)
            })
            .count()
    }
}
