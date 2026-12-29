use super::ContentPack;
use crate::content::types::{
    ActorCapability, ActorCombatRole, ActorDefinition, ActorProfileDefinition,
    ActorProfileSkillDefinition, ActorSkillAssignment, ActorSkillConfig,
};

impl ContentPack {
    pub fn actor_profile(&self, profile_id: &str) -> Option<&ActorProfileDefinition> {
        self.actor_profiles
            .iter()
            .find(|profile| profile.id == profile_id)
    }

    pub fn actor_profiles_with_capability(
        &self,
        capability: ActorCapability,
    ) -> Vec<&ActorProfileDefinition> {
        self.actor_profiles
            .iter()
            .filter(|profile| profile.capabilities.contains(&capability))
            .collect()
    }

    pub fn actor_profile_for_combat_role(
        &self,
        role: ActorCombatRole,
    ) -> Option<&ActorProfileDefinition> {
        self.actor_profiles.iter().find(|profile| {
            profile
                .combat
                .as_ref()
                .is_some_and(|combat| combat.role == role)
        })
    }

    pub fn default_combat_actor_profile(&self) -> Option<&ActorProfileDefinition> {
        self.actor_profile_for_combat_role(ActorCombatRole::Skirmisher)
            .or_else(|| {
                self.actor_profiles
                    .iter()
                    .find(|profile| profile.combat.is_some())
            })
    }

    pub fn apply_actor_profiles(&self, actor: &mut ActorDefinition) {
        for profile_id in actor.profiles.clone() {
            let Some(profile) = self.actor_profile(&profile_id) else {
                continue;
            };
            apply_profile(self, actor, profile);
        }
    }
}

fn apply_profile(
    content: &ContentPack,
    actor: &mut ActorDefinition,
    profile: &ActorProfileDefinition,
) {
    append_unique(&mut actor.tags, &profile.tags);
    for capability in &profile.capabilities {
        actor.add_capability(*capability);
    }
    for profile_skill in &profile.skills {
        if let Some(skill) = resolve_profile_skill(content, actor.level, profile_skill)
            && actor.skill(skill.id()).is_none()
        {
            actor.skills.push(skill);
        }
    }
    prepend_unique(
        &mut actor.prompt_context.character_notes,
        &profile.prompt_context.character_notes,
    );
    prepend_unique(
        &mut actor.prompt_context.subtext_notes,
        &profile.prompt_context.subtext_notes,
    );
    prepend_unique(
        &mut actor.prompt_context.response_notes,
        &profile.prompt_context.response_notes,
    );
    prepend_unique(
        &mut actor.prompt_context.behavior_examples,
        &profile.prompt_context.behavior_examples,
    );
    for interaction in &profile.interactions {
        if !actor
            .interactions
            .iter()
            .any(|existing| existing.id == interaction.id)
        {
            actor.interactions.push(interaction.clone());
        }
    }
    for listing in &profile.shop_inventory {
        if !actor
            .shop_inventory
            .iter()
            .any(|existing| existing.item_id == listing.item_id)
        {
            actor.shop_inventory.push(listing.clone());
        }
    }
    apply_profile_stats_and_loadout(actor, profile);
    if let Some(combat) = &profile.combat {
        let settings = &content.settings.combat;
        actor
            .initial_stats
            .entry(settings.health_stat_id.clone())
            .or_insert_with(|| combat.health.resolve(actor.level));
        actor
            .initial_stats
            .entry(settings.attack_stat_id.clone())
            .or_insert_with(|| combat.attack.resolve(actor.level));
        actor
            .initial_stats
            .entry(settings.defense_stat_id.clone())
            .or_insert_with(|| combat.defense.resolve(actor.level));
        if actor.xp_drop == 0 {
            actor.xp_drop = combat.xp.resolve(actor.level).max(0) as u32;
        }
        actor.attackable |= combat.attackable;
        actor.initial_hostile |= combat.initially_hostile;
    }
}

fn apply_profile_stats_and_loadout(actor: &mut ActorDefinition, profile: &ActorProfileDefinition) {
    for (stat_id, scaled) in &profile.stats {
        actor
            .initial_stats
            .entry(stat_id.clone())
            .or_insert_with(|| scaled.resolve(actor.level));
    }
    let active_tier = profile
        .loadout_tiers
        .iter()
        .filter(|tier| tier.min_level <= actor.level)
        .max_by_key(|tier| tier.min_level);
    if let Some(tier) = active_tier {
        for (slot, item_id) in &tier.equipment {
            actor
                .initial_equipment
                .entry(slot.clone())
                .or_insert_with(|| item_id.clone());
        }
        for (item_id, spec) in &tier.inventory {
            actor
                .initial_inventory
                .entry(item_id.clone())
                .or_insert_with(|| spec.clone());
        }
    }
    for (slot, item_id) in &profile.equipment {
        actor
            .initial_equipment
            .entry(slot.clone())
            .or_insert_with(|| item_id.clone());
    }
    for (item_id, spec) in &profile.inventory {
        actor
            .initial_inventory
            .entry(item_id.clone())
            .or_insert_with(|| spec.clone());
    }
}

fn resolve_profile_skill(
    content: &ContentPack,
    actor_level: u32,
    profile_skill: &ActorProfileSkillDefinition,
) -> Option<ActorSkillAssignment> {
    let skill = profile_skill
        .skill_id
        .as_deref()
        .and_then(|skill_id| content.skill(skill_id))
        .or_else(|| {
            profile_skill
                .skill_capability
                .and_then(|capability| content.skill_with_capability(capability))
        })?;
    let power = profile_skill.power.map(|value| value.resolve(actor_level));
    if power.is_none() && profile_skill.narration_key.is_none() {
        Some(ActorSkillAssignment::Id(skill.id.clone()))
    } else {
        Some(ActorSkillAssignment::Configured(ActorSkillConfig {
            id: skill.id.clone(),
            power,
            narration_key: profile_skill.narration_key.clone(),
            ..Default::default()
        }))
    }
}

fn append_unique(target: &mut Vec<String>, incoming: &[String]) {
    for value in incoming {
        if !target.iter().any(|existing| existing == value) {
            target.push(value.clone());
        }
    }
}

fn prepend_unique(target: &mut Vec<String>, incoming: &[String]) {
    let mut merged = incoming.to_vec();
    append_unique(&mut merged, target);
    *target = merged;
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::content::types::ActorCapability;
    use crate::engine::test_fixtures::{load_test_pack_with_files, minimal_test_pack};

    #[test]
    fn profile_application_preserves_concrete_actor_overrides() {
        let pack = minimal_test_pack();
        let health_stat = pack.settings.combat.health_stat_id.clone();
        let attack_stat = pack.settings.combat.attack_stat_id.clone();
        let mut actor = ActorDefinition {
            id: "test-mob".to_string(),
            level: 2,
            profiles: vec!["combat_skirmisher".to_string()],
            initial_stats: [(health_stat.clone(), 99)].into(),
            ..Default::default()
        };

        pack.apply_actor_profiles(&mut actor);

        assert_eq!(actor.initial_stats[&health_stat], 99);
        assert_eq!(actor.initial_stats[&attack_stat], 9);
        assert_eq!(actor.xp_drop, 34);
        assert!(actor.attackable);
        assert!(actor.initial_hostile);
        assert!(actor.has_capability(ActorCapability::DungeonCombatant));
    }

    #[test]
    fn loader_hydrates_authored_actor_profiles() {
        let pack = load_test_pack_with_files(&[
            (
                "actor_profiles.json",
                r#"[
                  {
                    "id": "informant",
                    "description": "Shares public knowledge.",
                    "tags": ["npc"],
                    "capabilities": ["public_rumor_listener"],
                    "prompt_context": {
                      "response_notes": ["Answer from established public facts."]
                    }
                  }
                ]"#,
            ),
            (
                "locales/en/actors.json",
                r#"[
                  {
                    "id": "blair",
                    "name": "Blair",
                    "room_id": "lounge",
                    "profiles": ["informant"],
                    "prompt_context": {}
                  }
                ]"#,
            ),
        ]);

        let actor = pack.actor("blair").expect("hydrated actor");
        assert!(actor.tags.iter().any(|tag| tag == "npc"));
        assert!(actor.has_capability(ActorCapability::PublicRumorListener));
        assert_eq!(
            actor.prompt_context.response_notes,
            ["Answer from established public facts."]
        );
    }

    #[test]
    fn loader_hydrates_actor_interactions_from_profiles() {
        let pack = load_test_pack_with_files(&[
            (
                "actor_profiles.json",
                r#"[
                  {
                    "id": "healer",
                    "description": "Restores wounded visitors.",
                    "capabilities": ["healer"],
                    "interactions": [
                      {
                        "id": "treatment",
                        "label": "Receive treatment",
                        "when": [
                          {
                            "actor_stat_below_maximum": {
                              "actor_id": "blair",
                              "stat": "stamina"
                            }
                          }
                        ],
                        "repeatable": true
                      }
                    ]
                  }
                ]"#,
            ),
            (
                "locales/en/actors.json",
                r#"[
                  {
                    "id": "blair",
                    "name": "Blair",
                    "room_id": "lounge",
                    "profiles": ["healer"],
                    "prompt_context": {}
                  }
                ]"#,
            ),
        ]);

        let actor = pack.actor("blair").expect("hydrated actor");
        assert!(actor.has_capability(ActorCapability::Healer));
        assert_eq!(actor.interactions.len(), 1);
        assert_eq!(actor.interactions[0].id, "treatment");
    }
}
