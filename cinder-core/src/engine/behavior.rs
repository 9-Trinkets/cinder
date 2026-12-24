//! Actor combat-hold and autonomous skill-rule evaluation during background ticks.

use crate::content::types::ContentPack;
use crate::engine::combat_targets::select_hostile_target;
use crate::engine::neuron::evaluate_symbolic_value;
use crate::engine::state::{ActorStance, WorldState};
use serde_json::{Value, json};

fn build_input(content: &ContentPack, state: &WorldState, actor_id: &str) -> Value {
    let stance = state.stance(actor_id);
    let hp = state.actor_stat(actor_id, &content.settings.combat.health_stat_id);
    let default_room_id = content
        .actor(actor_id)
        .map(|actor| actor.room_id.as_str())
        .unwrap_or("");
    let room_id = state.actor_room_id(actor_id, default_room_id);
    let current_time_minutes = state.clock.current_time_minutes;
    let cooldown_elapsed = state
        .combat
        .next_hostile_strike_at
        .get(actor_id)
        .is_none_or(|next_strike| current_time_minutes >= *next_strike);
    let opposing_party_actor_in_room = select_hostile_target(content, state, actor_id).is_some();

    json!({
        "actor": {
            "id": actor_id,
            "stance": match stance { ActorStance::Hostile => "hostile", _ => "neutral" },
            "alive": hp > 0,
            "hp": hp,
            "in_player_room": room_id == state.current_room_id,
            "room_id": room_id,
        },
        "world": {
            "in_player_room": room_id == state.current_room_id,
            "opposing_party_actor_in_room": opposing_party_actor_in_room,
            "cooldown_elapsed": cooldown_elapsed,
            "time": state.clock.current_time_minutes,
        }
    })
}

/// Evaluates an autonomous skill `effect_table` rule and reports whether it
/// emitted an effect of kind `effect_kind`.
pub(crate) fn skill_rule_emits(
    rule: &Value,
    effect_kind: &str,
    content: &ContentPack,
    state: &WorldState,
    actor_id: &str,
) -> bool {
    let input = build_input(content, state, actor_id);
    let Ok(payload) = evaluate_symbolic_value(rule, &input) else {
        return false;
    };
    payload
        .get("effects")
        .and_then(Value::as_array)
        .is_some_and(|effects| {
            effects
                .iter()
                .any(|effect| effect.get("kind").and_then(Value::as_str) == Some(effect_kind))
        })
}

/// Living hostile actors currently engaged in the player's room hold still
/// instead of wandering away mid-fight.
pub(crate) fn should_hold(content: &ContentPack, state: &WorldState, actor_id: &str) -> bool {
    if state.stance(actor_id) != ActorStance::Hostile {
        return false;
    }
    if state.actor_stat(actor_id, &content.settings.combat.health_stat_id) <= 0 {
        return false;
    }
    let default_room_id = content
        .actor(actor_id)
        .map(|actor| actor.room_id.as_str())
        .unwrap_or("");
    state.actor_room_id(actor_id, default_room_id) == state.current_room_id
}
