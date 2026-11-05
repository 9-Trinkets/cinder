use std::collections::BTreeSet;

use crate::content::types::ContentPack;
use crate::engine::narrative::NarrativeLines;
use crate::engine::state::{ActorStance, GamePhase, WorldState};

pub fn evaluate_gate_defense(
    state: &mut WorldState,
    content: &ContentPack,
    lines: &mut NarrativeLines,
) {
    if state.phase != GamePhase::Active {
        return;
    }
    if !content.stats.actor.contains_key("gate") {
        return;
    }
    if content.room("exterior_gate").is_none() {
        return;
    }

    let is_gate_closed = state
        .feature_state(content, "exterior_gate", "outer_gate_lever")
        .as_deref()
        == Some("closed")
        || state
            .feature_state(content, "exterior_gate", "gate_lever")
            .as_deref()
            == Some("closed")
        || state
            .feature_state(content, "gatehouse_lower", "gate_lever")
            .as_deref()
            == Some("closed");
    if !is_gate_closed {
        return;
    }

    let health_stat = &content.settings.combat.health_stat_id;
    let hostiles_at_gate: Vec<String> = content
        .actors
        .iter()
        .chain(state.actors.spawned_actors.values())
        .map(|a| a.id.clone())
        .collect::<BTreeSet<_>>()
        .into_iter()
        .filter(|id| {
            state.stance(id) == ActorStance::Hostile
                && state.actor_stat(id, health_stat) > 0
                && !state.actor_is_offstage(content, id)
                && state.actor_current_room_id(content, id) == "exterior_gate"
        })
        .collect();

    if hostiles_at_gate.is_empty() {
        return;
    }

    let player_id = &content.settings.combat.player_actor_id;
    let gate_hp = state.actor_stat(player_id, "gate");
    if gate_hp <= 0 {
        return;
    }

    let total_damage: i32 = hostiles_at_gate
        .iter()
        .map(|id| state.effective_actor_stat(content, id, "strength").max(2))
        .sum();

    let _ = state.adjust_actor_stat(content, player_id, "gate", -total_damage);
    let new_gate = state.actor_stat(player_id, "gate");

    if new_gate > 0 {
        if let Some(msg) = content.render_message(
            "combat.gate_battered",
            &[
                ("damage", &total_damage.to_string()),
                ("gate", &new_gate.to_string()),
            ],
        ) {
            lines.narration(msg);
        }
    } else {
        state.set_feature_state(content, "exterior_gate", "outer_gate_lever", "open");
        state.set_feature_state(content, "exterior_gate", "gate_lever", "open");
        state.set_feature_state(content, "gatehouse_lower", "gate_lever", "open");
        if let Some(msg) = content.render_message("combat.gate_destroyed", &[]) {
            lines.narration(msg);
        }
    }
}
