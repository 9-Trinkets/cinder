use std::collections::BTreeSet;

use crate::content::types::{ContentPack, SkillCapability};
use crate::engine::narrative::{CommsMilestone, NarrativeLines, PendingCommsUpgrade};
use crate::engine::state::{ActorStance, WorldState};

use super::actor_display_name;

/// Whether an actor possesses the ability to transmit tactical comms dispatches.
/// This includes allies with an authored remote-communication capability and
/// any party member who has undergone awakening (transformation).
pub fn actor_can_use_comms(state: &WorldState, content: &ContentPack, actor_id: &str) -> bool {
    state
        .actor_skill_with_capability(content, actor_id, SkillCapability::RemoteCommunication)
        .is_some()
        || state.is_actor_awakened(actor_id)
}

/// Selects a single primary reporter for a room:
/// 1. The first actor among candidates possessing remote communication,
///    prioritizing authored order in the content pack.
/// 2. Any other candidate possessing remote communication.
/// 3. Fallback to the first candidate.
pub fn select_reporter<'a>(
    state: &WorldState,
    candidates: &[&'a str],
    content: &'a ContentPack,
) -> Option<&'a str> {
    if candidates.is_empty() {
        return None;
    }
    if let Some(id) = content.actors.iter().map(|a| a.id.as_str()).find(|&id| {
        candidates.contains(&id)
            && state
                .actor_skill_with_capability(content, id, SkillCapability::RemoteCommunication)
                .is_some()
    }) {
        return Some(id);
    }
    if let Some(&id) = candidates.iter().find(|&&id| {
        state
            .actor_skill_with_capability(content, id, SkillCapability::RemoteCommunication)
            .is_some()
    }) {
        return Some(id);
    }
    candidates.first().copied()
}

fn format_milestone_fallback(
    content: &ContentPack,
    reporter_id: &str,
    milestone: CommsMilestone,
    room_name: &str,
    fallen_name: Option<&str>,
    enemies_remaining: usize,
) -> String {
    let milestone_key = match milestone {
        CommsMilestone::Contact => "contact",
        CommsMilestone::LowHealth => "low_health",
        CommsMilestone::AllyDown => "ally_down",
        CommsMilestone::AreaCleared => "area_cleared",
        CommsMilestone::PeriodicStatus => "periodic_status",
    };
    let fallen = fallen_name
        .map(str::to_string)
        .or_else(|| content.render_message("comms.ally_down.unnamed", &[]))
        .unwrap_or_default();
    let remaining = enemies_remaining.to_string();
    let replacements = [
        ("room_name", room_name),
        ("fallen", fallen.as_str()),
        ("enemies_remaining", remaining.as_str()),
    ];

    if let Some(rendered) = content.render_message(
        &format!("comms.{milestone_key}.{reporter_id}"),
        &replacements,
    ) {
        return rendered;
    }
    if let Some(actor) = content.actor(reporter_id) {
        for alias in &actor.aliases {
            let alias_key = format!("comms.{milestone_key}.{}", alias.to_ascii_lowercase());
            if let Some(rendered) = content.render_message(&alias_key, &replacements) {
                return rendered;
            }
        }
    }
    content
        .render_message(&format!("comms.{milestone_key}.default"), &replacements)
        .unwrap_or_default()
}

/// Evaluates offscreen combat states across all non-player rooms where party members are stationed,
/// emitting autonomous radio dispatches for high-stakes tactical milestones.
pub fn evaluate_offscreen_combat_dispatches(
    state: &mut WorldState,
    content: &ContentPack,
    lines: &mut NarrativeLines,
) {
    let health_stat = &content.settings.combat.health_stat_id;
    let current_room_id = state.current_room_id.clone();
    let rooms_to_check =
        collect_offscreen_candidate_rooms(state, content, health_stat, &current_room_id);

    // If the player moved into an offscreen combat room, clear its tracked offscreen state
    state.offscreen_combat_states.remove(&current_room_id);

    for room_id in rooms_to_check {
        evaluate_room_offscreen_comms(state, content, &room_id, health_stat, lines);
    }
}

fn collect_offscreen_candidate_rooms(
    state: &WorldState,
    content: &ContentPack,
    health_stat: &str,
    current_room_id: &str,
) -> BTreeSet<String> {
    let mut rooms: BTreeSet<String> = state
        .relations
        .relationships
        .keys()
        .filter(|actor_id| {
            state.is_party_member(content, actor_id) && state.actor_stat(actor_id, health_stat) > 0
        })
        .map(|actor_id| state.actor_current_room_id(content, actor_id).to_string())
        .filter(|room_id| room_id != current_room_id)
        .collect();

    rooms.extend(
        state
            .offscreen_combat_states
            .keys()
            .filter(|room_id| room_id.as_str() != current_room_id)
            .cloned(),
    );
    rooms
}

struct CommsDispatchContext {
    reporter_id: String,
    reporter_name: String,
    room_id: String,
    room_name: String,
    ally_names: Vec<String>,
}

fn evaluate_room_offscreen_comms(
    state: &mut WorldState,
    content: &ContentPack,
    room_id: &str,
    health_stat: &str,
    lines: &mut NarrativeLines,
) {
    let living_party_ids = living_party_members_in_room(state, content, room_id, health_stat);
    if living_party_ids.is_empty() {
        state.offscreen_combat_states.remove(room_id);
        return;
    }

    let living_hostiles = living_hostiles_in_room(state, content, room_id, health_stat);
    let mut comms_candidates: Vec<&str> = living_party_ids
        .iter()
        .filter(|id| actor_can_use_comms(state, content, id))
        .map(String::as_str)
        .collect();
    comms_candidates.sort();

    if comms_candidates.is_empty() {
        if living_hostiles.is_empty() {
            state.offscreen_combat_states.remove(room_id);
        }
        return;
    }

    let reporter_id = select_reporter(state, &comms_candidates, content)
        .expect("reporter candidate")
        .to_string();
    let dispatch_ctx = CommsDispatchContext {
        reporter_name: actor_display_name(state, content, &reporter_id),
        reporter_id,
        room_name: content
            .room(room_id)
            .map(|r| r.title.clone())
            .unwrap_or_else(|| room_id.to_string()),
        room_id: room_id.to_string(),
        ally_names: living_party_ids
            .iter()
            .map(|id| actor_display_name(state, content, id))
            .collect(),
    };

    if living_hostiles.is_empty() {
        if let Some(combat_state) = state.offscreen_combat_states.get(room_id)
            && (combat_state.contact_dispatched || combat_state.engaged_at_turn > 0)
        {
            emit_comms_dispatch(
                content,
                dispatch_ctx,
                CommsMilestone::AreaCleared,
                None,
                0,
                lines,
            );
        }
        state.offscreen_combat_states.remove(room_id);
        return;
    }

    let any_critical = has_critical_party_member(state, content, &living_party_ids, health_stat);
    let turn_number = state.clock.turn_number;
    let combat_state = state
        .offscreen_combat_states
        .entry(room_id.to_string())
        .or_default();
    if combat_state.engaged_at_turn == 0 {
        combat_state.engaged_at_turn = turn_number;
    }

    if let Some((milestone, fallen_name)) =
        select_active_combat_milestone(combat_state, any_critical, turn_number)
    {
        emit_comms_dispatch(
            content,
            dispatch_ctx,
            milestone,
            fallen_name.as_deref(),
            living_hostiles.len(),
            lines,
        );
    }
}

fn living_party_members_in_room(
    state: &WorldState,
    content: &ContentPack,
    room_id: &str,
    health_stat: &str,
) -> Vec<String> {
    state
        .relations
        .relationships
        .keys()
        .filter(|id| {
            state.is_party_member(content, id)
                && state.actor_stat(id, health_stat) > 0
                && state.actor_current_room_id(content, id) == room_id
        })
        .cloned()
        .collect()
}

fn living_hostiles_in_room(
    state: &WorldState,
    content: &ContentPack,
    room_id: &str,
    health_stat: &str,
) -> Vec<String> {
    content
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
                && state.actor_current_room_id(content, id) == room_id
        })
        .collect()
}

fn has_critical_party_member(
    state: &WorldState,
    content: &ContentPack,
    living_party_ids: &[String],
    health_stat: &str,
) -> bool {
    living_party_ids.iter().any(|id| {
        let hp = state.actor_stat(id, health_stat);
        let initial_hp = content
            .actor(id)
            .and_then(|a| a.initial_stats.get(health_stat).copied())
            .unwrap_or(20);
        hp <= (initial_hp * 30 / 100).max(6)
    })
}

fn select_active_combat_milestone(
    combat_state: &mut crate::engine::state::OffscreenCombatState,
    any_critical: bool,
    turn_number: u32,
) -> Option<(CommsMilestone, Option<String>)> {
    // Milestone A: Ally Down
    if !combat_state.newly_fallen_allies.is_empty() {
        let fallen_name = combat_state.newly_fallen_allies.remove(0);
        combat_state.last_dispatch_turn = turn_number;
        combat_state.contact_dispatched = true;
        return Some((CommsMilestone::AllyDown, Some(fallen_name)));
    }
    // Milestone B: Low Health (< 30% or <= 6 HP)
    if any_critical && !combat_state.low_health_dispatched {
        combat_state.low_health_dispatched = true;
        combat_state.contact_dispatched = true;
        combat_state.last_dispatch_turn = turn_number;
        return Some((CommsMilestone::LowHealth, None));
    }
    // Milestone C: Contact
    if !combat_state.contact_dispatched {
        combat_state.contact_dispatched = true;
        combat_state.last_dispatch_turn = turn_number;
        return Some((CommsMilestone::Contact, None));
    }
    // Milestone D: Periodic Status (every 3 turns)
    if turn_number >= combat_state.last_dispatch_turn.saturating_add(3) {
        combat_state.last_dispatch_turn = turn_number;
        return Some((CommsMilestone::PeriodicStatus, None));
    }
    None
}

fn emit_comms_dispatch(
    content: &ContentPack,
    ctx: CommsDispatchContext,
    milestone: CommsMilestone,
    fallen_name: Option<&str>,
    enemies_remaining: usize,
    lines: &mut NarrativeLines,
) {
    let fallback = format_milestone_fallback(
        content,
        &ctx.reporter_id,
        milestone,
        &ctx.room_name,
        fallen_name,
        enemies_remaining,
    );
    lines.comms_dispatch(
        ctx.reporter_name.clone(),
        fallback.clone(),
        PendingCommsUpgrade {
            reporter_id: ctx.reporter_id,
            reporter_name: ctx.reporter_name,
            room_id: ctx.room_id,
            room_name: ctx.room_name,
            milestone,
            fallback_text: fallback,
            enemies_remaining,
            ally_names: ctx.ally_names,
        },
    );
}
