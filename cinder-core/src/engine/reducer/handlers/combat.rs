use crate::engine::combat_cooldowns::{CombatCooldownKind, actor_combat_cooldown_minutes};
use crate::engine::combat_targets::{HostileCombatTarget, select_hostile_target};
use crate::engine::reducer::combat::{defeat_actor, resisted_damage};
use crate::engine::reducer::command_effects::{actor_display_name, defeat_player_if_dead};
use crate::engine::state::{ActorStance, GamePhase};

use super::super::context::ReduceCtx;
use super::combat_reactions::resolve_post_damage_reactions;

pub(crate) fn handle_hostile_strike(ctx: &mut ReduceCtx<'_>, actor_id: &str) {
    let state = &mut *ctx.state;
    let content = ctx.content;
    let lines = &mut *ctx.lines;
    let combat = &content.settings.combat;
    if state.phase != GamePhase::Active
        || state.stance(actor_id) != ActorStance::Hostile
        || state.actor_stat(actor_id, &combat.health_stat_id) <= 0
    {
        return;
    }
    if state.clock.current_time_minutes
        < *state
            .combat
            .next_hostile_strike_at
            .get(actor_id)
            .unwrap_or(&0)
    {
        return;
    }
    let Some(target) = select_hostile_target(content, state, actor_id) else {
        return;
    };
    match target {
        HostileCombatTarget::Actor(target_id) => {
            let room_id = state.actor_current_room_id(content, actor_id).to_string();
            let raw_damage = (state.actor_combat_attack(content, actor_id)
                - state.actor_combat_defense(content, &target_id))
            .max(combat.minimum_damage);
            let attack_kind = state
                .actor(content, actor_id)
                .map(|actor| actor.attack_kind().to_string())
                .unwrap_or_else(|| "physical".to_string());
            let actor_name = actor_display_name(state, content, actor_id);
            let target_name = actor_display_name(state, content, &target_id);
            // A guarding party member intercepts the blow aimed at its leader (the
            // player, for the player party). The guard soaks the raw strike.
            let incoming_attack = state.actor_combat_attack(content, actor_id);
            let intercepted = crate::engine::reducer::combat::apply_leader_intercept(
                state,
                content,
                actor_id,
                incoming_attack,
                &attack_kind,
                &target_id,
                &room_id,
                lines,
            );
            if !intercepted {
                let damage = resisted_damage(content, &target_id, &attack_kind, raw_damage);
                let is_current_room = room_id == state.current_room_id;
                if raw_damage > 0 && damage == 0 {
                    if is_current_room
                        && let Some(line) = content.render_message(
                            "combat.no_effect",
                            &[("actor", target_name.as_str()), ("kind", &attack_kind)],
                        )
                    {
                        lines.narration(line);
                    }
                } else {
                    crate::engine::reducer::award_actor_skill_sp(
                        state, content, actor_id, "strike", 1, lines,
                    );
                    state
                        .adjust_actor_stat(content, &target_id, &combat.health_stat_id, -damage)
                        .unwrap_or_else(|error| eprintln!("[cinder] combat stat error: {error}"));
                    let remaining =
                        state.effective_actor_stat(content, &target_id, &combat.health_stat_id);
                    let is_civilian = state.actor(content, &target_id).is_some_and(|actor| {
                        actor
                            .tags
                            .iter()
                            .any(|tag| tag == "civilian" || tag == "offering")
                    });
                    let is_guard = state
                        .party_order(content, &target_id)
                        .is_some_and(|order| crate::engine::orders::is_hold(&order));
                    if is_current_room {
                        let damage = damage.to_string();
                        let remaining_text = remaining.to_string();
                        let replacements = [
                            ("actor", actor_name.as_str()),
                            ("target", target_name.as_str()),
                            ("damage", damage.as_str()),
                            ("remaining", remaining_text.as_str()),
                        ];
                        let message = if target_id == combat.player_actor_id {
                            "combat.hostile_strike"
                        } else {
                            "combat.hostile_strike_actor"
                        };
                        if let Some(line) = content.render_message(message, &replacements) {
                            lines.narration(line);
                        } else if target_id != combat.player_actor_id {
                            lines.narration(format!(
                        "{actor_name} strikes {target_name}! {target_name} takes {damage} damage. ({remaining_text} HP remaining)"
                    ));
                        }
                        if target_id != combat.player_actor_id && remaining <= 0 {
                            if is_guard {
                                if let Some(line) = content.render_message(
                                    "combat.guard_falls",
                                    &[("guard", target_name.as_str())],
                                ) {
                                    lines.narration(line);
                                }
                            } else if !is_civilian
                                && let Some(line) = content.render_message(
                                    "combat.party_member_falls",
                                    &[("actor", target_name.as_str())],
                                )
                            {
                                lines.narration(line);
                            }
                        }
                    } else {
                        let offscreen_state = state
                            .offscreen_combat_states
                            .entry(room_id.clone())
                            .or_default();
                        if target_id != combat.player_actor_id && remaining <= 0 {
                            if !offscreen_state.reported_fallen_allies.contains(&target_id) {
                                offscreen_state
                                    .reported_fallen_allies
                                    .insert(target_id.clone());
                                offscreen_state
                                    .newly_fallen_allies
                                    .push(target_name.clone());
                            }
                        }
                    }
                    if target_id != combat.player_actor_id && remaining <= 0 {
                        defeat_actor(state, content, &target_id, &room_id, lines);
                    }
                }
            }
            let interval = actor_combat_cooldown_minutes(
                content,
                state,
                actor_id,
                CombatCooldownKind::Physical,
            );
            state.combat.next_hostile_strike_at.insert(
                actor_id.to_string(),
                state.clock.current_time_minutes + interval,
            );
            if target_id == combat.player_actor_id {
                defeat_player_if_dead(state, content, lines);
            }
            if state.phase == GamePhase::Active {
                resolve_post_damage_reactions(
                    state, content, actor_id, &room_id, &target_id, lines,
                );
            }
        }
        HostileCombatTarget::Feature {
            room_id,
            feature_id,
        } => {
            let Some(feature) = content.feature(&room_id, &feature_id).cloned() else {
                return;
            };
            let actor_name = actor_display_name(state, content, actor_id);
            let defense = feature.defense.unwrap_or(0);
            let raw_damage =
                (state.actor_combat_attack(content, actor_id) - defense).max(combat.minimum_damage);
            let remaining =
                state.adjust_feature_integrity(content, &room_id, &feature_id, -raw_damage);
            let damage_str = raw_damage.to_string();
            let remaining_str = remaining.to_string();

            if remaining > 0 {
                let replacements = [
                    ("actor", actor_name.as_str()),
                    ("feature", feature.label.as_str()),
                    ("damage", damage_str.as_str()),
                    ("integrity", remaining_str.as_str()),
                    ("gate", remaining_str.as_str()),
                ];
                if let Some(line) = content
                    .render_message("combat.feature_battered", &replacements)
                    .or_else(|| content.render_message("combat.gate_battered", &replacements))
                {
                    lines.narration(line);
                } else {
                    lines.narration(format!(
                        "A heavy shudder rattles the {} as {} attacks! (Integrity: {}%)",
                        feature.label, actor_name, remaining
                    ));
                }
            } else {
                let replacements = [
                    ("actor", actor_name.as_str()),
                    ("feature", feature.label.as_str()),
                    ("damage", damage_str.as_str()),
                ];
                if let Some(line) = content
                    .render_message("combat.feature_destroyed", &replacements)
                    .or_else(|| content.render_message("combat.gate_destroyed", &replacements))
                {
                    lines.narration(line);
                } else {
                    lines.narration(format!("CRUNCH! The {} is destroyed!", feature.label));
                }
                for effect in &feature.on_destroyed {
                    if let Err(err) = crate::engine::reducer::beat_advance::apply_stage_effect(
                        state,
                        content,
                        effect,
                        &mut lines.0,
                    ) {
                        eprintln!("[cinder] feature on_destroyed effect error: {err}");
                    }
                }
            }
            let interval = actor_combat_cooldown_minutes(
                content,
                state,
                actor_id,
                CombatCooldownKind::Physical,
            );
            state.combat.next_hostile_strike_at.insert(
                actor_id.to_string(),
                state.clock.current_time_minutes + interval,
            );
        }
    }
}

pub(crate) fn handle_pair_stat_adjusted(
    ctx: &mut ReduceCtx<'_>,
    participant_a_id: &str,
    participant_b_id: &str,
    stat: &str,
    delta: i32,
) {
    let state = &mut *ctx.state;
    let _ = state.adjust_pair_stat(participant_a_id, participant_b_id, stat, delta);
}

pub(crate) fn handle_hostile_heal(
    ctx: &mut ReduceCtx<'_>,
    actor_id: &str,
    target_id: &str,
    amount: i32,
    message: &str,
) {
    let state = &mut *ctx.state;
    let content = ctx.content;
    let lines = &mut *ctx.lines;
    let combat = &content.settings.combat;
    if state.phase != GamePhase::Active
        || state.stance(actor_id) != ActorStance::Hostile
        || state.actor_stat(actor_id, &combat.health_stat_id) <= 0
    {
        return;
    }
    if state.clock.current_time_minutes
        < *state
            .combat
            .next_hostile_strike_at
            .get(actor_id)
            .unwrap_or(&0)
    {
        return;
    }
    let room_id = state.actor_current_room_id(content, actor_id).to_string();
    if state.actor_current_room_id(content, actor_id) != state.current_room_id {
        return;
    }
    if state.stance(target_id) != ActorStance::Hostile
        || state.actor_stat(target_id, &combat.health_stat_id) <= 0
        || state.actor_current_room_id(content, target_id) != state.current_room_id
    {
        return;
    }

    let before = state.actor_stat(target_id, &combat.health_stat_id);
    crate::engine::reducer::award_actor_skill_sp(state, content, actor_id, "heal", 2, lines);
    state
        .adjust_actor_stat(content, target_id, &combat.health_stat_id, amount.max(0))
        .unwrap_or_else(|error| eprintln!("[cinder] hostile heal stat error: {error}"));
    let remaining = state.actor_stat(target_id, &combat.health_stat_id);
    let actual_healed = remaining.saturating_sub(before);
    let amount_str = if actual_healed > 0 {
        actual_healed.to_string()
    } else {
        amount.to_string()
    };
    let remaining_str = remaining.to_string();

    let actor_name = actor_display_name(state, content, actor_id);
    let is_self = actor_id == target_id;
    let target_name = if is_self {
        "itself".to_string()
    } else {
        actor_display_name(state, content, target_id)
    };

    let replacements = [
        ("actor", actor_name.as_str()),
        ("target", target_name.as_str()),
        ("amount", amount_str.as_str()),
        ("remaining", remaining_str.as_str()),
        ("stat", combat.health_stat_id.as_str()),
    ];

    let line = if !message.is_empty() {
        if is_self {
            content
                .render_message(&format!("{message}_self"), &replacements)
                .or_else(|| content.render_message(message, &replacements))
        } else {
            content.render_message(message, &replacements)
        }
    } else {
        None
    };

    let line = line
        .or_else(|| {
            if is_self {
                content
                    .render_message("combat.hostile_heal_self", &replacements)
                    .or_else(|| content.render_message("combat.hostile_heal", &replacements))
            } else {
                content.render_message("combat.hostile_heal", &replacements)
            }
        })
        .unwrap_or_else(|| {
            if is_self {
                format!("{actor_name} restores {amount_str} health to itself. ({remaining_str} HP remaining)")
            } else {
                format!("{actor_name} restores {amount_str} health to {target_name}. ({remaining_str} HP remaining)")
            }
        });

    if room_id == state.current_room_id {
        lines.narration(line);
    }

    let interval =
        actor_combat_cooldown_minutes(content, state, actor_id, CombatCooldownKind::Spell);
    state.combat.next_hostile_strike_at.insert(
        actor_id.to_string(),
        state.clock.current_time_minutes + interval,
    );
}
