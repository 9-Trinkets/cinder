use super::super::WorldState;

impl WorldState {
    /// Current level for an actor; absent entries read as level 1.
    pub fn actor_level(&self, actor_id: &str) -> u32 {
        self.combat
            .actor_level
            .get(actor_id)
            .copied()
            .unwrap_or(1)
            .max(1)
    }

    /// Current level for an actor's skill; absent entries read as level 1.
    pub fn actor_skill_level(&self, actor_id: &str, skill_id: &str) -> u32 {
        self.combat
            .actor_skill_levels
            .get(actor_id)
            .and_then(|skills| skills.get(skill_id))
            .copied()
            .unwrap_or(1)
            .clamp(1, 10)
    }

    /// Current skill proficiency (SP) for an actor's skill.
    pub fn actor_skill_sp(&self, actor_id: &str, skill_id: &str) -> u32 {
        self.combat
            .actor_skill_sp
            .get(actor_id)
            .and_then(|skills| skills.get(skill_id))
            .copied()
            .unwrap_or(0)
    }

    /// Sets the character level for an actor (1..=10).
    pub fn set_actor_level(&mut self, actor_id: &str, level: u32) {
        self.combat
            .actor_level
            .insert(actor_id.to_string(), level.clamp(1, 10));
    }

    /// Sets the skill level for an actor (1..=10).
    pub fn set_actor_skill_level(&mut self, actor_id: &str, skill_id: &str, level: u32) {
        let clamped = level.clamp(1, 10);
        self.combat
            .actor_skill_levels
            .entry(actor_id.to_string())
            .or_default()
            .insert(skill_id.to_string(), clamped);
        let sp = crate::engine::skills::skill_sp_for_level(clamped);
        self.combat
            .actor_skill_sp
            .entry(actor_id.to_string())
            .or_default()
            .insert(skill_id.to_string(), sp);
    }

    /// Awards SP to an actor's skill (1..=10).
    /// Returns true if the skill level increased.
    pub fn award_skill_sp(&mut self, actor_id: &str, skill_id: &str, sp_delta: u32) -> bool {
        let current_sp = self.actor_skill_sp(actor_id, skill_id);
        let new_sp = current_sp.saturating_add(sp_delta);
        self.combat
            .actor_skill_sp
            .entry(actor_id.to_string())
            .or_default()
            .insert(skill_id.to_string(), new_sp);

        let old_level = self.actor_skill_level(actor_id, skill_id);
        let new_level = crate::engine::skills::skill_level_from_sp(new_sp).clamp(1, 10);
        if new_level > old_level {
            self.combat
                .actor_skill_levels
                .entry(actor_id.to_string())
                .or_default()
                .insert(skill_id.to_string(), new_level);
            true
        } else {
            false
        }
    }

    /// Re-evaluates all skills against SP.
    pub fn recheck_actor_skill_levels(&mut self, actor_id: &str) {
        if let Some(skill_sps) = self.combat.actor_skill_sp.get(actor_id).cloned() {
            for (skill_id, sp) in skill_sps {
                let target_level = crate::engine::skills::skill_level_from_sp(sp).clamp(1, 10);
                let current_level = self.actor_skill_level(actor_id, &skill_id);
                if target_level > current_level {
                    self.set_actor_skill_level(actor_id, &skill_id, target_level);
                }
            }
        }
    }

    /// Experience an actor holds toward their next level.
    pub fn actor_xp(&self, actor_id: &str) -> u32 {
        self.combat.actor_xp.get(actor_id).copied().unwrap_or(0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn skill_level_is_not_capped_by_character_level() {
        let content = crate::engine::test_fixtures::minimal_test_pack();
        let mut state = WorldState::new(&content);
        state.set_actor_level("player", 1);
        assert_eq!(state.actor_level("player"), 1);

        // Can set skill level above character level
        state.set_actor_skill_level("player", "strike", 5);
        assert_eq!(state.actor_skill_level("player", "strike"), 5);

        // SP progression advances skill level regardless of character level
        state.set_actor_skill_level("player", "heal", 1);
        assert_eq!(state.actor_skill_level("player", "heal"), 1);
        // 25 SP reaches level 3
        state.award_skill_sp("player", "heal", 25);
        assert_eq!(state.actor_skill_level("player", "heal"), 3);
        assert_eq!(state.actor_level("player"), 1);
    }
}
