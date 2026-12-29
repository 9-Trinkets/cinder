use crate::content::types::ContentPack;
use crate::engine::combat_cooldowns::{CombatCooldownKind, actor_combat_cooldown_minutes};
use crate::engine::combat_targets::{HostileCombatTarget, select_hostile_target};
use crate::engine::reducer::combat::{actor_display_name, defeat_actor, resisted_damage};
use crate::engine::reducer::command_effects::defeat_player_if_dead;
use crate::engine::state::{
    ActorStance, GamePhase, SpawnActorConfig, SpawnActorOutcome, WorldState,
};

use super::super::context::ReduceCtx;
use super::combat_reactions::resolve_post_damage_reactions;

pub(super) fn actor_attack_kind(
    state: &WorldState,
    content: &ContentPack,
    actor_id: &str,
) -> String {
    state
        .combat
        .actor_attack_kind_overrides
        .get(actor_id)
        .cloned()
        .or_else(|| {
            state
                .actor(content, actor_id)
                .map(|actor| actor.attack_kind().to_string())
        })
        .unwrap_or_else(|| "physical".to_string())
}

pub(super) fn hostile_can_act(state: &WorldState, content: &ContentPack, actor_id: &str) -> bool {
    let combat = &content.settings.combat;
    if state.phase != GamePhase::Active
        || state.stance(actor_id) != ActorStance::Hostile
        || state.actor_stat(actor_id, &combat.health_stat_id) <= 0
    {
        return false;
    }
    let next_strike = state
        .combat
        .next_hostile_strike_at
        .get(actor_id)
        .copied()
        .unwrap_or(0);
    state.clock.current_time_minutes >= next_strike
}

fn set_cooldown(
    state: &mut WorldState,
    content: &ContentPack,
    actor_id: &str,
    kind: CombatCooldownKind,
) {
    let interval = actor_combat_cooldown_minutes(content, state, actor_id, kind);
    state.combat.next_hostile_strike_at.insert(
        actor_id.to_string(),
        state.clock.current_time_minutes + interval,
    );
}

/// Resolves `WorldEvent::HostileStatDrain`: drains a resource stat (typically
/// `"mp"`) from the target while dealing light residual pressure.
pub(crate) fn handle_hostile_stat_drain(
    ctx: &mut ReduceCtx<'_>,
    actor_id: &str,
    target_id: &str,
    stat: &str,
    amount: i32,
    message: &str,
) {
    let state = &mut *ctx.state;
    let content = ctx.content;
    let lines = &mut *ctx.lines;
    if !hostile_can_act(state, content, actor_id) || amount <= 0 {
        return;
    }
    let room_id = state.actor_current_room_id(content, actor_id).to_string();
    if !crate::engine::combat_targets::party_actor_is_in_room(content, state, target_id, &room_id) {
        return;
    }
    if !content.stats.actor.contains_key(stat) {
        return;
    }

    let before = state.effective_actor_stat(content, target_id, stat);
    let _ = state.adjust_actor_stat(content, target_id, stat, -amount);
    let remaining = state.effective_actor_stat(content, target_id, stat);
    let drained = before.saturating_sub(remaining);

    if room_id == state.current_room_id {
        let actor_name = actor_display_name(state, content, actor_id);
        let target_name = actor_display_name(state, content, target_id);
        let drained_str = drained.to_string();
        let remaining_str = remaining.to_string();
        let stat_upper = stat.to_ascii_uppercase();
        let target_max = state.effective_actor_stat_maximum(content, target_id, stat);
        let drain =
            crate::engine::combat_prose::describe_drain_magnitude(content, drained, target_max);
        let replacements = [
            ("actor", actor_name.as_str()),
            ("target", target_name.as_str()),
            ("amount", drained_str.as_str()),
            ("remaining", remaining_str.as_str()),
            ("drain", drain.as_str()),
            ("stat", stat_upper.as_str()),
        ];
        let key = if message.is_empty() {
            "combat.hostile_drain"
        } else {
            message
        };
        let line = content
            .render_message(key, &replacements)
            .or_else(|| content.render_message("combat.hostile_drain", &replacements))
            .unwrap_or_else(|| format!("{actor_name} siphons {drain} from your focus."));
        lines.narration(line);
    }

    set_cooldown(state, content, actor_id, CombatCooldownKind::Spell);
    if stat == content.settings.combat.health_stat_id
        && target_id == content.settings.combat.player_actor_id
    {
        defeat_player_if_dead(state, content, lines);
    }
}

/// Resolves `WorldEvent::HostileTelegraphStrike`:
/// - Tick 1: Actor winds up and announces its heavy strike (`telegraphed_attacks` set).
/// - Tick 2: Unleashes the charged strike with `bonus_damage` if a target is still present.
pub(crate) fn handle_hostile_telegraph_strike(
    ctx: &mut ReduceCtx<'_>,
    actor_id: &str,
    bonus_damage: i32,
    message: &str,
) {
    let state = &mut *ctx.state;
    let content = ctx.content;
    let lines = &mut *ctx.lines;
    if !hostile_can_act(state, content, actor_id) {
        return;
    }
    let Some(HostileCombatTarget::Actor(target_id)) =
        select_hostile_target(content, state, actor_id)
    else {
        state.combat.telegraphed_attacks.remove(actor_id);
        return;
    };

    let room_id = state.actor_current_room_id(content, actor_id).to_string();
    let actor_name = actor_display_name(state, content, actor_id);
    let target_name = actor_display_name(state, content, &target_id);

    // Phase 1: Wind up and telegraph!
    if !state.combat.telegraphed_attacks.contains_key(actor_id) {
        state
            .combat
            .telegraphed_attacks
            .insert(actor_id.to_string(), state.clock.current_time_minutes);
        if room_id == state.current_room_id {
            let key = if message.is_empty() {
                "combat.hostile_telegraph"
            } else {
                message
            };
            let line = content
                .render_message(
                    key,
                    &[
                        ("actor", actor_name.as_str()),
                        ("target", target_name.as_str()),
                    ],
                )
                .or_else(|| {
                    content.render_message(
                        "combat.hostile_telegraph",
                        &[
                            ("actor", actor_name.as_str()),
                            ("target", target_name.as_str()),
                        ],
                    )
                })
                .unwrap_or_else(|| {
                    format!(
                        "{actor_name} draws back, gathering overwhelming force for a heavy strike!"
                    )
                });
            lines.narration(line);
        }
        set_cooldown(state, content, actor_id, CombatCooldownKind::Physical);
        return;
    }

    // Phase 2: Release the charged heavy blow!
    state.combat.telegraphed_attacks.remove(actor_id);
    let combat = &content.settings.combat;
    let incoming_attack = state
        .actor_combat_attack(content, actor_id)
        .saturating_add(bonus_damage.max(0));
    let raw_damage = (incoming_attack - state.actor_combat_defense(content, &target_id))
        .max(combat.minimum_damage);
    let attack_kind = state
        .combat
        .actor_attack_kind_overrides
        .get(actor_id)
        .cloned()
        .or_else(|| {
            state
                .actor(content, actor_id)
                .map(|actor| actor.attack_kind().to_string())
        })
        .unwrap_or_else(|| "physical".to_string());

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
        let damage = resisted_damage(state, content, &target_id, &attack_kind, raw_damage);
        if damage > 0 {
            let _ = state.adjust_actor_stat(content, &target_id, &combat.health_stat_id, -damage);
            let remaining = state.effective_actor_stat(content, &target_id, &combat.health_stat_id);
            if room_id == state.current_room_id {
                let dmg_str = damage.to_string();
                let rem_str = remaining.to_string();
                let target_max_hp =
                    state.effective_actor_stat_maximum(content, &target_id, &combat.health_stat_id);
                let impact = crate::engine::combat_prose::describe_damage_impact(
                    content,
                    damage,
                    target_max_hp,
                );
                let strike_key = if message.is_empty() {
                    "combat.hostile_telegraph_strike".to_string()
                } else {
                    format!("{message}_strike")
                };
                let replacements = [
                    ("actor", actor_name.as_str()),
                    ("target", target_name.as_str()),
                    ("damage", dmg_str.as_str()),
                    ("remaining", rem_str.as_str()),
                    ("impact", impact.as_str()),
                ];
                let line = content
                    .render_message(&strike_key, &replacements)
                    .or_else(|| {
                        content.render_message("combat.hostile_telegraph_strike", &replacements)
                    })
                    .unwrap_or_else(|| {
                        format!("{actor_name} unleashes its charged blow, landing {impact}!")
                    });
                lines.narration(line);
            }
            if target_id != combat.player_actor_id && remaining <= 0 {
                defeat_actor(state, content, &target_id, &room_id, lines);
            }
        }
    }

    set_cooldown(state, content, actor_id, CombatCooldownKind::Physical);
    if target_id == combat.player_actor_id {
        defeat_player_if_dead(state, content, lines);
    }
    if state.phase == GamePhase::Active {
        resolve_post_damage_reactions(state, content, actor_id, &room_id, &target_id, lines);
    }
}

/// Resolves `WorldEvent::HostileSummon`: instantiates a hostile minion from
/// `template_id` in the summoner's room up to `max_active` concurrent instances.
pub(crate) fn handle_hostile_summon(
    ctx: &mut ReduceCtx<'_>,
    actor_id: &str,
    template_id: &str,
    max_active: usize,
    message: &str,
) {
    let state = &mut *ctx.state;
    let content = ctx.content;
    let lines = &mut *ctx.lines;
    if !hostile_can_act(state, content, actor_id) || template_id.is_empty() {
        return;
    }
    let room_id = state.actor_current_room_id(content, actor_id).to_string();
    let outcome = state.spawn_actor(
        content,
        SpawnActorConfig {
            template_id,
            room_id: Some(&room_id),
            stance: Some(ActorStance::Hostile),
            follows_player: false,
            scale_with_actor_id: None,
            scale_stat: None,
            max_active_instances: Some(max_active.max(1)),
        },
    );
    if let SpawnActorOutcome::Success(info) = outcome {
        if room_id == state.current_room_id {
            let actor_name = actor_display_name(state, content, actor_id);
            let key = if message.is_empty() {
                "combat.hostile_summon"
            } else {
                message
            };
            let replacements = [
                ("actor", actor_name.as_str()),
                ("summon", info.actor_name.as_str()),
            ];
            let line = content
                .render_message(key, &replacements)
                .or_else(|| content.render_message("combat.hostile_summon", &replacements))
                .unwrap_or_else(|| {
                    format!(
                        "{actor_name} conjures {} into the chamber!",
                        info.actor_name
                    )
                });
            lines.narration(line);
        }
        set_cooldown(state, content, actor_id, CombatCooldownKind::Spell);
    }
}
