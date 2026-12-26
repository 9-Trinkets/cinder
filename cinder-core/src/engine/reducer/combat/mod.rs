mod attacks;
mod cast;
mod defeat;
mod intercept;
pub mod offscreen_comms;

use crate::content::types::ContentPack;
use crate::engine::state::WorldState;

pub(crate) static VEC_EMPTY_TAGS: Vec<String> = Vec::new();

pub(super) use attacks::apply_attack_target;
pub(super) use cast::apply_skill_cast;
pub use defeat::apply_actor_xp_award;
pub(super) use defeat::{defeat_actor, defeat_player_if_dead};
pub(super) use intercept::apply_leader_intercept;
pub use offscreen_comms::evaluate_offscreen_combat_dispatches;

pub(super) fn actor_display_name(
    state: &WorldState,
    content: &ContentPack,
    actor_id: &str,
) -> String {
    state
        .actor_display_name(content, actor_id)
        .map(|name| name.to_string())
        .unwrap_or_else(|| actor_id.to_string())
}

/// Applies a target actor's content-declared resistance to `damage` dealt in
/// `kind`. Each point of resistance removes that much damage; the result is
/// floored at zero so a fully-resisted hit yields true immunity (no minimum
/// damage floor survives resistance). Negative resistance amplifies damage.
pub(super) fn resisted_damage(
    state: &WorldState,
    content: &ContentPack,
    target_actor_id: &str,
    kind: &str,
    damage: i32,
) -> i32 {
    let resistance = state
        .actor(content, target_actor_id)
        .map(|actor| actor.resistances.get(kind).copied().unwrap_or(0))
        .unwrap_or(0);
    (damage - resistance).max(0)
}

fn adjust_actor_stat(
    state: &mut WorldState,
    content: &ContentPack,
    actor_id: &str,
    stat: &str,
    delta: i32,
) -> i32 {
    state
        .adjust_actor_stat(content, actor_id, stat, delta)
        .unwrap_or_else(|error| eprintln!("[cinder] combat stat error: {error}"));
    state.actor_stat(actor_id, stat)
}

/// Rescues a knocked-out player to `rescue_room_id`, restoring HP and MP,
/// respawning regular dungeon monsters, and keeping the session active.
pub(super) fn apply_knockout_rescue(
    state: &mut WorldState,
    content: &ContentPack,
    rescue_room_id: &str,
    lines: &mut crate::engine::narrative::NarrativeLines,
) {
    let combat = &content.settings.combat;
    let player_id = combat.player_actor_id.clone();
    let max_hp = state.effective_actor_stat_maximum(content, &player_id, &combat.health_stat_id);
    let _ = state.adjust_actor_stat(content, &player_id, &combat.health_stat_id, max_hp);
    if content.stats.actor.contains_key("mp") {
        let max_mp = state.effective_actor_stat_maximum(content, &player_id, "mp");
        let _ = state.adjust_actor_stat(content, &player_id, "mp", max_mp);
    }
    state.current_room_id = rescue_room_id.to_string();
    state.mark_actor_room_visited(&player_id, rescue_room_id);
    state.set_actor_room(&player_id, rescue_room_id);
    state.pending_floor_generation = None;
    crate::engine::dungeon::respawn_dungeon_floors(state, content);
    let line = combat
        .rescue_message
        .as_deref()
        .and_then(|key| content.render_message(key, &[]))
        .unwrap_or_else(|| {
            crate::engine::reducer::observation::render_story_text(
                &combat.player_defeat_text,
                state,
            )
        });
    lines.narration(line);
    if let Some(obs) = crate::engine::reducer::render_room_observation(
        content,
        state,
        rescue_room_id,
        crate::engine::events::ObservationMode::Summary,
    ) {
        lines.extend_lines(obs.0);
    }
}
