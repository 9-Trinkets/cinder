use super::super::super::{CinderRuntime, PanelOption};
use crate::content::types::SkillDefinition;
use crate::engine::state::{ActorStance, WorldState, display_actor_name};

impl CinderRuntime {
    pub(super) fn castable_skills_panel_options(&self, state: &WorldState) -> Vec<PanelOption> {
        let player_id = &self.content.settings.combat.player_actor_id;
        let room_id = &state.current_room_id;
        let targets = attackable_room_targets(self, state, room_id);
        let mut options = Vec::new();
        for skill in &self.content.skills.skills {
            if !skill.is_castable() || !state.actor_has_skill(player_id, &skill.id) {
                continue;
            }
            push_skill_options(state, player_id, skill, &targets, &mut options);
        }
        options
    }
}

fn attackable_room_targets(
    runtime: &CinderRuntime,
    state: &WorldState,
    room_id: &str,
) -> Vec<(String, String)> {
    let health_stat = &runtime.content.settings.combat.health_stat_id;
    state
        .actors(&runtime.content)
        .filter(|actor| {
            !runtime.content.is_player_actor(&actor.id)
                && state.actor_is_in_room(&runtime.content, &actor.id, room_id)
                && !state.actor_is_defeated(&actor.id, health_stat)
                && !state.actor_is_offstage(&runtime.content, &actor.id)
                && state.stance(&actor.id) != ActorStance::Allied
                && !state.follows_player(&actor.id)
        })
        .map(|actor| (actor.id.clone(), display_actor_name(state, actor)))
        .collect()
}

fn push_skill_options(
    state: &WorldState,
    player_id: &str,
    skill: &SkillDefinition,
    targets: &[(String, String)],
    options: &mut Vec<PanelOption>,
) {
    let Some(cast) = skill.cast.as_ref() else {
        return;
    };
    let level = state.actor_skill_level(player_id, &skill.id);
    let cost = skill.cast_cost(level);
    let stat_label = cast.cost_stat.to_ascii_uppercase();
    let summary = skill
        .format_summary(level)
        .unwrap_or_else(|| skill.description.clone());
    let menu_text = if summary.is_empty() {
        format!("Lv {level} · {cost} {stat_label}")
    } else {
        format!("Lv {level} · {cost} {stat_label} — {summary}")
    };

    if skill.cast_is_self_target() {
        options.push(PanelOption {
            id: skill.id.clone(),
            title: format!("{} ({cost} {stat_label})", skill.label),
            command: format!("cast {}", skill.id),
            menu_text,
            group: None,
        });
        return;
    }

    for (target_id, target_name) in targets {
        let title = if targets.len() == 1 {
            format!("{} ({cost} {stat_label})", skill.label)
        } else {
            format!("{} → {target_name} ({cost} {stat_label})", skill.label)
        };
        options.push(PanelOption {
            id: format!("{}::{target_id}", skill.id),
            title,
            command: format!("cast {} {target_id}", skill.id),
            menu_text: menu_text.clone(),
            group: if targets.len() > 1 {
                Some(skill.label.clone())
            } else {
                None
            },
        });
    }
}
