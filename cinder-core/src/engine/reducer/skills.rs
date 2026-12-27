use crate::content::types::{ContentPack, SkillCapability};
use crate::engine::narrative::NarrativeLines;
use crate::engine::state::WorldState;

/// Awards SP to an actor's skill and dispatches the `actor.skill_used` hook.
/// Returns true if the skill leveled up.
pub fn award_actor_skill_sp(
    state: &mut WorldState,
    content: &ContentPack,
    actor_id: &str,
    skill_id: &str,
    sp_delta: u32,
    lines: &mut NarrativeLines,
) -> bool {
    let leveled_up = state.award_skill_sp(actor_id, skill_id, sp_delta);
    if let Err(error) = crate::engine::hooks::apply_narrating_world_hook_effects(
        state,
        content,
        crate::engine::hook_ids::ACTOR_SKILL_USED,
        serde_json::json!({
            "actor_id": actor_id,
            "skill_id": skill_id,
            "sp": sp_delta,
            "leveled_up": leveled_up,
            "story_vars": state.story_vars.to_map(),
        }),
        lines,
    ) {
        eprintln!("[cinder] hook warning (actor.skill_used): {error}");
    }
    leveled_up
}

pub fn award_actor_capability_sp(
    state: &mut WorldState,
    content: &ContentPack,
    actor_id: &str,
    capability: SkillCapability,
    sp_delta: u32,
    lines: &mut NarrativeLines,
) -> bool {
    let Some(skill_id) = state
        .actor_skill_with_capability(content, actor_id, capability)
        .map(|skill| skill.id.clone())
    else {
        return false;
    };
    award_actor_skill_sp(state, content, actor_id, &skill_id, sp_delta, lines)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::content::types::{ActorSkillAssignment, SkillDefinition, SkillKind};

    #[test]
    fn capability_sp_award_uses_authored_skill_id() {
        let mut content = crate::engine::test_fixtures::minimal_test_pack();
        let actor_id = content.actors[0].id.clone();
        content.skills.skills = vec![SkillDefinition {
            id: "blade_mastery".to_string(),
            kind: Some(SkillKind::Attack),
            capabilities: vec![SkillCapability::PrimaryAttack],
            ..SkillDefinition::default()
        }];
        content.actors[0].skills = vec![ActorSkillAssignment::Id("blade_mastery".to_string())];
        crate::engine::test_fixtures::rebuild_test_pack_indexes(&mut content);
        let mut state = WorldState::new(&content);
        let before = state.actor_skill_sp(&actor_id, "blade_mastery");
        let mut lines = NarrativeLines::default();

        award_actor_capability_sp(
            &mut state,
            &content,
            &actor_id,
            SkillCapability::PrimaryAttack,
            2,
            &mut lines,
        );

        assert_eq!(state.actor_skill_sp(&actor_id, "blade_mastery"), before + 2);
        assert_eq!(state.actor_skill_sp(&actor_id, "strike"), 0);
    }
}
