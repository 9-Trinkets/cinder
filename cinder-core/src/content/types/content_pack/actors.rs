use super::ContentPack;
use crate::content::types::{
    ActorDefinition, ActorMovementRulesDefinition, ActorTransformation, WaveDefinition,
};
use crate::engine::state::WorldState;

impl ContentPack {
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

    /// Whether `actor_id` is the player-controlled actor. Packs may declare
    /// the player as an ordinary actor entry (id matching
    /// `combat.player_actor_id`); every NPC-oriented loop must skip it.
    pub fn is_player_actor(&self, actor_id: &str) -> bool {
        (!self.settings.combat.player_actor_id.is_empty()
            && actor_id == self.settings.combat.player_actor_id)
            || actor_id == "player"
            || actor_id.starts_with("viewer:")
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

    /// Gets movement rules for a concrete actor instance, checking specific actor ID first,
    /// then any matching tags (such as `template:<template_id>` or `<archetype>`), then prefix fallbacks.
    pub fn movement_rules_for_actor(
        &self,
        actor: &ActorDefinition,
    ) -> ActorMovementRulesDefinition {
        if let Some(rules) = self.movement.actors.get(&actor.id) {
            return rules.clone();
        }
        if let Some(rules) = self.movement_rules_from_tags(&actor.tags) {
            return rules;
        }
        self.movement_rules(&actor.id)
    }

    /// An actor with no entry in movement.json simply has no target rules -- it still
    /// gets NPC turns like any other actor. Never returns None.
    pub fn movement_rules(&self, actor_id: &str) -> ActorMovementRulesDefinition {
        if let Some(rules) = self.movement.actors.get(actor_id) {
            return rules.clone();
        }
        if let Some(actor) = self.actor(actor_id)
            && let Some(rules) = self.movement_rules_from_tags(&actor.tags)
        {
            return rules;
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

    fn movement_rules_from_tags(&self, tags: &[String]) -> Option<ActorMovementRulesDefinition> {
        for tag in tags {
            if let Some(rules) = self.movement.actors.get(tag.as_str()) {
                return Some(rules.clone());
            }
            if let Some(stripped) = tag.strip_prefix("template:")
                && let Some(rules) = self.movement.actors.get(stripped)
            {
                return Some(rules.clone());
            }
        }
        None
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
}
