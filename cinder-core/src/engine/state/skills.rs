use super::WorldState;
use crate::content::types::{ContentPack, SkillCapability, SkillDefinition, SkillKind};

impl WorldState {
    pub fn is_actor_awakened(&self, actor_id: &str) -> bool {
        self.actors
            .transformed_stages
            .get(actor_id)
            .is_some_and(|stages| !stages.is_empty())
    }

    /// Whether the actor has applied the given transformation stage.
    pub fn is_actor_transformed(&self, actor_id: &str, stage_id: &str) -> bool {
        self.actors
            .transformed_stages
            .get(actor_id)
            .is_some_and(|stages| stages.iter().any(|stage| stage == stage_id))
    }

    /// Whether an actor possesses a given skill.
    pub fn actor_has_skill(&self, actor_id: &str, skill_id: &str) -> bool {
        self.combat
            .actor_skills
            .get(actor_id)
            .is_some_and(|skills| skills.contains(skill_id))
    }

    /// Grants a skill to an actor. Returns true if the skill was newly acquired.
    pub fn grant_actor_skill(&mut self, actor_id: &str, skill_id: &str) -> bool {
        let is_new = self
            .combat
            .actor_skills
            .entry(actor_id.to_string())
            .or_default()
            .insert(skill_id.to_string());
        if is_new {
            let char_level = self.actor_level(actor_id);
            let skill_level = if actor_id == self.player_actor_id {
                1
            } else {
                char_level.clamp(1, 10)
            };
            self.combat
                .actor_skill_levels
                .entry(actor_id.to_string())
                .or_default()
                .entry(skill_id.to_string())
                .or_insert(skill_level);
            self.combat
                .actor_skill_sp
                .entry(actor_id.to_string())
                .or_default()
                .entry(skill_id.to_string())
                .or_insert(if actor_id == self.player_actor_id {
                    0
                } else {
                    crate::engine::skills::skill_sp_for_level(skill_level)
                });
        }
        is_new
    }

    /// Backfills authored starting skills into a restored save. Acquired skills
    /// remain untouched, while saves created before actor skill persistence
    /// gain the capabilities their current content definitions require.
    pub fn reconcile_authored_actor_skills(&mut self, content: &ContentPack) {
        let authored = content
            .actors
            .iter()
            .chain(self.actors.spawned_actors.values())
            .map(|actor| {
                (
                    actor.id.clone(),
                    actor
                        .skills
                        .iter()
                        .map(|skill| skill.id().to_string())
                        .collect::<Vec<_>>(),
                )
            })
            .collect::<Vec<_>>();
        for (actor_id, skills) in authored {
            self.combat
                .actor_skills
                .entry(actor_id)
                .or_default()
                .extend(skills);
        }

        let player_id = content.settings.combat.player_actor_id.clone();
        let story_unlocked_skills = content
            .actions
            .iter()
            .filter(|action| {
                !action.skill_id.is_empty()
                    && !action.available.when.is_empty()
                    && crate::engine::conditions::all_hold(
                        &action.available.when,
                        &crate::engine::conditions::ConditionContext::new(
                            content,
                            self,
                            &self.current_room_id,
                        ),
                    )
            })
            .map(|action| action.skill_id.clone())
            .collect::<Vec<_>>();
        self.combat
            .actor_skills
            .entry(player_id.clone())
            .or_default()
            .extend(story_unlocked_skills);

        let condition_unlocked_skills = content
            .skills
            .skills
            .iter()
            .filter(|skill| {
                !skill.unlock_when.is_empty()
                    && crate::engine::conditions::all_hold(
                        &skill.unlock_when,
                        &crate::engine::conditions::ConditionContext::new(
                            content,
                            self,
                            &self.current_room_id,
                        ),
                    )
            })
            .map(|skill| skill.id.clone())
            .collect::<Vec<_>>();
        for skill_id in condition_unlocked_skills {
            self.grant_actor_skill(&player_id, &skill_id);
        }

        // Ensure awakened actors possess any pack-declared awakening skills (e.g. comms)
        let awakening_skills = content
            .skills
            .skills
            .iter()
            .filter(|skill| skill.granted_on_awakening)
            .map(|skill| skill.id.clone())
            .collect::<Vec<_>>();
        let awakened_ids = self
            .actors
            .transformed_stages
            .keys()
            .cloned()
            .collect::<Vec<_>>();
        for actor_id in awakened_ids {
            if self.is_actor_awakened(&actor_id) {
                for skill_id in &awakening_skills {
                    self.grant_actor_skill(&actor_id, skill_id);
                }
            }
        }

        // Ensure all registered actor skills have skill levels and SP initialized
        let all_skills = self.combat.actor_skills.clone();
        for (actor_id, skills) in all_skills {
            let char_level = self.actor_level(&actor_id);
            for skill_id in skills {
                let default_lvl = if actor_id == player_id {
                    1
                } else {
                    char_level.clamp(1, 10)
                };
                self.combat
                    .actor_skill_levels
                    .entry(actor_id.clone())
                    .or_default()
                    .entry(skill_id.clone())
                    .or_insert(default_lvl);
                self.combat
                    .actor_skill_sp
                    .entry(actor_id.clone())
                    .or_default()
                    .entry(skill_id)
                    .or_insert(if actor_id == player_id {
                        0
                    } else {
                        crate::engine::skills::skill_sp_for_level(default_lvl)
                    });
            }
        }
    }

    /// The first skill of `kind` this actor owns, resolved through the content
    /// pack. Skills are stored in a `BTreeSet`, so a given kind resolves
    /// deterministically by skill id.
    pub fn actor_skill_of_kind<'a>(
        &self,
        content: &'a ContentPack,
        actor_id: &str,
        kind: SkillKind,
    ) -> Option<&'a SkillDefinition> {
        self.combat
            .actor_skills
            .get(actor_id)?
            .iter()
            .filter_map(|skill_id| content.skill(skill_id))
            .find(|skill| skill.kind == Some(kind))
    }

    pub fn actor_skill_with_capability<'a>(
        &self,
        content: &'a ContentPack,
        actor_id: &str,
        capability: SkillCapability,
    ) -> Option<&'a SkillDefinition> {
        self.combat
            .actor_skills
            .get(actor_id)?
            .iter()
            .filter_map(|skill_id| content.skill(skill_id))
            .find(|skill| skill.has_capability(capability))
    }

    /// Transformation stages applied to an actor, in application order.
    pub fn transformed_stages(&self, actor_id: &str) -> &[String] {
        self.actors
            .transformed_stages
            .get(actor_id)
            .map(|stages| stages.as_slice())
            .unwrap_or(&[])
    }

    /// Records that a transformation stage has been applied, also mirroring
    /// it as a truthy `transformed:{actor}:{stage}` story variable.
    pub fn set_transformation_applied(&mut self, actor_id: &str, stage_id: &str) {
        let stages = self
            .actors
            .transformed_stages
            .entry(actor_id.to_string())
            .or_default();
        if !stages.iter().any(|stage| stage == stage_id) {
            stages.push(stage_id.to_string());
        }
        let _ = self
            .story_vars
            .set(&format!("transformed:{actor_id}:{stage_id}"), "true");
    }
}
