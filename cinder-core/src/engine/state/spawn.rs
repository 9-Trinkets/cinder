use super::{ActorStance, WorldState};
use crate::content::types::ContentPack;
use uuid::Uuid;

#[derive(Debug, Clone)]
pub struct SpawnActorConfig<'a> {
    pub template_id: &'a str,
    pub room_id: Option<&'a str>,
    pub stance: Option<ActorStance>,
    pub follows_player: bool,
    pub scale_with_actor_id: Option<&'a str>,
    pub scale_stat: Option<&'a str>,
    pub max_active_instances: Option<usize>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SpawnedActorInfo {
    pub instance_id: String,
    pub template_id: String,
    pub actor_name: String,
    pub target_room_id: String,
    pub scaled_hp: i32,
    pub scaled_str: i32,
    pub scaled_intel: i32,
    pub scaler_val: i32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SpawnActorOutcome {
    Success(SpawnedActorInfo),
    CapacityExceeded { max: usize, template_name: String },
    TemplateNotFound,
}

impl WorldState {
    /// Removes every runtime instance created from `template_id` that is not allied to the player.
    pub fn despawn_template_instances(&mut self, template_id: &str) -> usize {
        let prefix = format!("{template_id}-");
        let template_tag = format!("template:{template_id}");
        let actor_ids = self
            .actors
            .spawned_actors
            .iter()
            .filter(|(actor_id, actor)| {
                actor_id.as_str() == template_id
                    || actor_id.starts_with(&prefix)
                    || actor
                        .tags
                        .iter()
                        .any(|t| t == template_id || t == &template_tag)
            })
            .filter(|(actor_id, _)| {
                let rel = self.relationship(actor_id);
                rel.stance != ActorStance::Allied && !rel.follows_player
            })
            .map(|(actor_id, _)| actor_id.clone())
            .collect::<Vec<_>>();
        for actor_id in &actor_ids {
            self.remove_spawned_actor(actor_id);
        }
        actor_ids.len()
    }

    /// Whether `actor_id` was conjured at runtime (by a spawn effect) rather than
    /// authored in the pack. Only conjured actors can be dismissed.
    pub fn is_spawned_actor(&self, actor_id: &str) -> bool {
        self.actors.spawned_actors.contains_key(actor_id)
    }

    /// Sends a conjured actor away, removing every trace of it. Returns whether
    /// there was one to remove.
    pub fn dismiss_spawned_actor(&mut self, actor_id: &str) -> bool {
        if !self.is_spawned_actor(actor_id) {
            return false;
        }
        self.remove_spawned_actor(actor_id);
        true
    }

    fn remove_spawned_actor(&mut self, actor_id: &str) {
        self.actors.spawned_actors.remove(actor_id);
        self.actors.actor_room_overrides.remove(actor_id);
        self.combat.actor_stats.remove(actor_id);
        self.inventory.actor_inventories.remove(actor_id);
        self.inventory.actor_equipment.remove(actor_id);
        self.relations.relationships.remove(actor_id);
        self.relations.party_orders.remove(actor_id);
        self.relations.followed_actors.remove(actor_id);
        self.combat.next_hostile_strike_at.remove(actor_id);
        self.combat.actor_level.remove(actor_id);
        self.combat.actor_skills.remove(actor_id);
        self.combat.actor_skill_levels.remove(actor_id);
        self.combat.actor_skill_sp.remove(actor_id);
    }

    pub fn spawn_actor(
        &mut self,
        content: &ContentPack,
        config: SpawnActorConfig<'_>,
    ) -> SpawnActorOutcome {
        let Some(template) = self.actor(content, config.template_id).cloned() else {
            eprintln!(
                "[cinder] spawn actor: template '{}' not found",
                config.template_id
            );
            return SpawnActorOutcome::TemplateNotFound;
        };

        if let Some(max) = config.max_active_instances {
            let active_count = self.active_spawned_actor_count(content, config.template_id);
            if active_count >= max {
                return SpawnActorOutcome::CapacityExceeded {
                    max,
                    template_name: template.name.clone(),
                };
            }
        }

        let template_initial_hostile = template.initial_hostile;
        let target_room_id = config
            .room_id
            .filter(|r| !r.is_empty())
            .map(str::to_string)
            .unwrap_or_else(|| self.current_room_id.clone());

        self.spawn_counter += 1;
        let instance_id = Uuid::new_v4().to_string();
        let mut instance = template;
        instance.id = instance_id.clone();
        instance.room_id = target_room_id.clone();
        if !instance.tags.iter().any(|t| t == config.template_id) {
            instance.tags.push(config.template_id.to_string());
        }
        let template_tag = format!("template:{}", config.template_id);
        if !instance.tags.iter().any(|t| t == &template_tag) {
            instance.tags.push(template_tag);
        }
        if !instance.aliases.iter().any(|a| a == config.template_id) {
            instance.aliases.push(config.template_id.to_string());
        }
        let spaced = config.template_id.replace('_', " ");
        if !instance.aliases.iter().any(|a| a == &spaced) {
            instance.aliases.push(spaced);
        }

        let health_stat_id = if content.settings.combat.health_stat_id.is_empty() {
            "hp"
        } else {
            &content.settings.combat.health_stat_id
        };

        let (scaled_hp, scaled_str, scaled_intel, scaler_val) =
            if let Some(scaler_id) = config.scale_with_actor_id {
                let stat_name = config.scale_stat.unwrap_or("intelligence");
                let scaler = self.effective_actor_stat(content, scaler_id, stat_name);
                let base_hp = instance
                    .initial_stats
                    .get(health_stat_id)
                    .copied()
                    .unwrap_or(4);
                let base_str = instance.initial_stats.get("strength").copied().unwrap_or(2);
                let base_intel = instance
                    .initial_stats
                    .get("intelligence")
                    .copied()
                    .unwrap_or(2);
                let hp = (base_hp + scaler).max(1);
                let str_val = (base_str + scaler / 3).max(1);
                let intel_val = (base_intel + scaler / 2).max(1);
                instance
                    .initial_stats
                    .insert(health_stat_id.to_string(), hp);
                instance
                    .initial_stats
                    .insert("strength".to_string(), str_val);
                instance
                    .initial_stats
                    .insert("intelligence".to_string(), intel_val);
                (hp, str_val, intel_val, scaler)
            } else {
                let hp = instance
                    .initial_stats
                    .get(health_stat_id)
                    .copied()
                    .unwrap_or(4);
                let str_val = instance.initial_stats.get("strength").copied().unwrap_or(2);
                let intel_val = instance
                    .initial_stats
                    .get("intelligence")
                    .copied()
                    .unwrap_or(2);
                (hp, str_val, intel_val, 0)
            };

        let actor_name = instance.name.clone();
        self.combat
            .actor_stats
            .insert(instance_id.clone(), instance.initial_stats.clone());
        self.combat
            .initial_actor_stats
            .insert(instance_id.clone(), instance.initial_stats.clone());
        self.actors
            .actor_room_overrides
            .insert(instance_id.clone(), target_room_id.clone());
        self.combat.actor_skills.insert(
            instance_id.clone(),
            instance
                .skills
                .iter()
                .map(|skill| skill.id().to_string())
                .collect(),
        );
        let char_level = instance.level.max(1).min(10);
        self.combat
            .actor_level
            .insert(instance_id.clone(), char_level);
        let mut skill_levels = std::collections::BTreeMap::new();
        let mut skill_sps = std::collections::BTreeMap::new();
        for skill in &instance.skills {
            let skill_id = skill.id().to_string();
            let lvl = skill.level().unwrap_or(char_level).clamp(1, 10);
            let sp = crate::engine::skills::skill_sp_for_level(lvl);
            skill_levels.insert(skill_id.clone(), lvl);
            skill_sps.insert(skill_id, sp);
        }
        self.combat
            .actor_skill_levels
            .insert(instance_id.clone(), skill_levels);
        self.combat
            .actor_skill_sp
            .insert(instance_id.clone(), skill_sps);
        let specs = if !instance.initial_inventory.is_empty() {
            &instance.initial_inventory
        } else {
            &instance.drops
        };
        if !specs.is_empty() {
            let resolved = super::seeding::resolve_inventory_specs(specs);
            if !resolved.is_empty() {
                self.inventory
                    .actor_inventories
                    .insert(instance_id.clone(), resolved);
            }
        }
        if !instance.initial_equipment.is_empty() {
            self.inventory
                .actor_equipment
                .insert(instance_id.clone(), instance.initial_equipment.clone());
        }
        self.mark_actor_room_visited(&instance_id, &target_room_id);
        self.actors
            .spawned_actors
            .insert(instance_id.clone(), instance);

        let stance = config.stance.unwrap_or(if template_initial_hostile {
            ActorStance::Hostile
        } else {
            ActorStance::Allied
        });
        self.set_actor_stance(content, &instance_id, stance, config.follows_player);

        SpawnActorOutcome::Success(SpawnedActorInfo {
            instance_id,
            template_id: config.template_id.to_string(),
            actor_name,
            target_room_id,
            scaled_hp,
            scaled_str,
            scaled_intel,
            scaler_val,
        })
    }
}
