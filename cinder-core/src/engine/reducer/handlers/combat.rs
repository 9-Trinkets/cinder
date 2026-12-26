use crate::content::types::{CombatSettingsDefinition, ContentPack, RoomFeatureDefinition};
use crate::engine::combat_cooldowns::{CombatCooldownKind, actor_combat_cooldown_minutes};
use crate::engine::combat_targets::{HostileCombatTarget, select_hostile_target};
use crate::engine::narrative::NarrativeLines;
use crate::engine::reducer::combat::{defeat_actor, resisted_damage};
use crate::engine::reducer::command_effects::{actor_display_name, defeat_player_if_dead};
use crate::engine::state::{ActorStance, GamePhase, WorldState};

use super::super::context::ReduceCtx;
use super::combat_reactions::resolve_post_damage_reactions;

pub(crate) fn handle_hostile_strike(ctx: &mut ReduceCtx<'_>, actor_id: &str) {
    if !can_hostile_strike(ctx.state, ctx.content, actor_id) {
        return;
    }
    let Some(target) = select_hostile_target(ctx.content, ctx.state, actor_id) else {
        return;
    };
    match target {
        HostileCombatTarget::Actor(target_id) => {
            strike_actor(ctx, actor_id, &target_id);
        }
        HostileCombatTarget::Feature {
            room_id,
            feature_id,
        } => {
            strike_feature(ctx, actor_id, &room_id, &feature_id);
        }
    }
}

fn can_hostile_strike(state: &WorldState, content: &ContentPack, actor_id: &str) -> bool {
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

fn strike_actor(ctx: &mut ReduceCtx<'_>, actor_id: &str, target_id: &str) {
    let state = &mut *ctx.state;
    let content = ctx.content;
    let lines = &mut *ctx.lines;
    let combat = &content.settings.combat;

    let room_id = state.actor_current_room_id(content, actor_id).to_string();
    let raw_damage = (state.actor_combat_attack(content, actor_id)
        - state.actor_combat_defense(content, target_id))
    .max(combat.minimum_damage);
    let attack_kind = state
        .actor(content, actor_id)
        .map(|actor| actor.attack_kind().to_string())
        .unwrap_or_else(|| "physical".to_string());
    let actor_name = actor_display_name(state, content, actor_id);
    let target_name = actor_display_name(state, content, target_id);

    // A guarding party member intercepts the blow aimed at its leader (the
    // player, for the player party). The guard soaks the raw strike.
    let incoming_attack = state.actor_combat_attack(content, actor_id);
    let intercepted = crate::engine::reducer::combat::apply_leader_intercept(
        state,
        content,
        actor_id,
        incoming_attack,
        &attack_kind,
        target_id,
        &room_id,
        lines,
    );
    if !intercepted {
        apply_unintercepted_actor_damage(
            state,
            content,
            lines,
            actor_id,
            target_id,
            &actor_name,
            &target_name,
            &room_id,
            &attack_kind,
            raw_damage,
        );
    }

    set_hostile_strike_cooldown(state, content, actor_id);

    if target_id == combat.player_actor_id {
        defeat_player_if_dead(state, content, lines);
    }
    if state.phase == GamePhase::Active {
        resolve_post_damage_reactions(state, content, actor_id, &room_id, target_id, lines);
    }
}

fn apply_unintercepted_actor_damage(
    state: &mut WorldState,
    content: &ContentPack,
    lines: &mut NarrativeLines,
    actor_id: &str,
    target_id: &str,
    actor_name: &str,
    target_name: &str,
    room_id: &str,
    attack_kind: &str,
    raw_damage: i32,
) {
    let combat = &content.settings.combat;
    let damage = resisted_damage(state, content, target_id, attack_kind, raw_damage);
    let is_current_room = room_id == state.current_room_id;

    if raw_damage > 0 && damage == 0 {
        if is_current_room
            && let Some(line) = content.render_message(
                "combat.no_effect",
                &[("actor", target_name), ("kind", attack_kind)],
            )
        {
            lines.narration(line);
        }
        return;
    }

    crate::engine::reducer::award_actor_skill_sp(state, content, actor_id, "strike", 1, lines);
    state
        .adjust_actor_stat(content, target_id, &combat.health_stat_id, -damage)
        .unwrap_or_else(|error| eprintln!("[cinder] combat stat error: {error}"));
    let remaining = state.effective_actor_stat(content, target_id, &combat.health_stat_id);

    if is_current_room {
        narrate_actor_damage_in_room(
            content,
            lines,
            target_id,
            actor_name,
            target_name,
            damage,
            remaining,
            state,
        );
    } else {
        record_offscreen_fallen_ally(state, combat, target_id, target_name, remaining, room_id);
    }

    if target_id != combat.player_actor_id && remaining <= 0 {
        defeat_actor(state, content, target_id, room_id, lines);
    }
}

fn narrate_actor_damage_in_room(
    content: &ContentPack,
    lines: &mut NarrativeLines,
    target_id: &str,
    actor_name: &str,
    target_name: &str,
    damage: i32,
    remaining: i32,
    state: &WorldState,
) {
    let combat = &content.settings.combat;
    let damage_str = damage.to_string();
    let remaining_text = remaining.to_string();
    let target_max_hp =
        state.effective_actor_stat_maximum(content, target_id, &combat.health_stat_id);
    let impact =
        crate::engine::combat_prose::describe_damage_impact(content, damage, target_max_hp);
    let condition =
        crate::engine::combat_prose::describe_health_condition(content, remaining, target_max_hp);
    let replacements = [
        ("actor", actor_name),
        ("target", target_name),
        ("damage", damage_str.as_str()),
        ("remaining", remaining_text.as_str()),
        ("impact", impact.as_str()),
        ("condition", condition.as_str()),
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
        narrate_fallen_actor(content, lines, state, target_id, target_name);
    }
}

fn narrate_fallen_actor(
    content: &ContentPack,
    lines: &mut NarrativeLines,
    state: &WorldState,
    target_id: &str,
    target_name: &str,
) {
    let is_guard = state
        .party_order(content, target_id)
        .is_some_and(|order| crate::engine::orders::is_hold(&order));
    if is_guard {
        if let Some(line) = content.render_message("combat.guard_falls", &[("guard", target_name)])
        {
            lines.narration(line);
        }
        return;
    }
    let is_civilian = state.actor(content, target_id).is_some_and(|actor| {
        actor
            .tags
            .iter()
            .any(|tag| tag == "civilian" || tag == "offering")
    });
    if !is_civilian
        && let Some(line) =
            content.render_message("combat.party_member_falls", &[("actor", target_name)])
    {
        lines.narration(line);
    }
}

fn record_offscreen_fallen_ally(
    state: &mut WorldState,
    combat: &CombatSettingsDefinition,
    target_id: &str,
    target_name: &str,
    remaining: i32,
    room_id: &str,
) {
    if target_id == combat.player_actor_id || remaining > 0 {
        return;
    }
    let offscreen_state = state
        .offscreen_combat_states
        .entry(room_id.to_string())
        .or_default();
    if !offscreen_state.reported_fallen_allies.contains(target_id) {
        offscreen_state
            .reported_fallen_allies
            .insert(target_id.to_string());
        offscreen_state
            .newly_fallen_allies
            .push(target_name.to_string());
    }
}

fn strike_feature(ctx: &mut ReduceCtx<'_>, actor_id: &str, room_id: &str, feature_id: &str) {
    let state = &mut *ctx.state;
    let content = ctx.content;
    let lines = &mut *ctx.lines;
    let combat = &content.settings.combat;

    let Some(feature) = content.feature(room_id, feature_id).cloned() else {
        return;
    };
    let actor_name = actor_display_name(state, content, actor_id);
    let defense = feature.defense.unwrap_or(0);
    let raw_damage =
        (state.actor_combat_attack(content, actor_id) - defense).max(combat.minimum_damage);
    let remaining = state.adjust_feature_integrity(content, room_id, feature_id, -raw_damage);

    narrate_feature_damage(
        state,
        content,
        lines,
        &feature,
        &actor_name,
        raw_damage,
        remaining,
    );

    set_hostile_strike_cooldown(state, content, actor_id);
}

fn narrate_feature_damage(
    state: &mut WorldState,
    content: &ContentPack,
    lines: &mut NarrativeLines,
    feature: &RoomFeatureDefinition,
    actor_name: &str,
    raw_damage: i32,
    remaining: i32,
) {
    let damage_str = raw_damage.to_string();
    let remaining_str = remaining.to_string();

    if remaining > 0 {
        let replacements = [
            ("actor", actor_name),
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
            ("actor", actor_name),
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
        crate::engine::effects::apply_stage_effects(state, content, &feature.on_destroyed, lines);
    }
}

fn set_hostile_strike_cooldown(state: &mut WorldState, content: &ContentPack, actor_id: &str) {
    let interval =
        actor_combat_cooldown_minutes(content, state, actor_id, CombatCooldownKind::Physical);
    state.combat.next_hostile_strike_at.insert(
        actor_id.to_string(),
        state.clock.current_time_minutes + interval,
    );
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
    if !can_hostile_heal(state, content, actor_id, target_id) {
        return;
    }

    let before = state.actor_stat(target_id, &combat.health_stat_id);
    crate::engine::reducer::award_actor_skill_sp(state, content, actor_id, "heal", 2, lines);
    state
        .adjust_actor_stat(content, target_id, &combat.health_stat_id, amount.max(0))
        .unwrap_or_else(|error| eprintln!("[cinder] hostile heal stat error: {error}"));
    let remaining = state.actor_stat(target_id, &combat.health_stat_id);
    let actual_healed = remaining.saturating_sub(before);

    if state.actor_current_room_id(content, actor_id) == state.current_room_id {
        let line = render_hostile_heal_message(
            content,
            state,
            actor_id,
            target_id,
            amount,
            actual_healed,
            remaining,
            message,
        );
        lines.narration(line);
    }

    let interval =
        actor_combat_cooldown_minutes(content, state, actor_id, CombatCooldownKind::Spell);
    state.combat.next_hostile_strike_at.insert(
        actor_id.to_string(),
        state.clock.current_time_minutes + interval,
    );
}

fn can_hostile_heal(
    state: &WorldState,
    content: &ContentPack,
    actor_id: &str,
    target_id: &str,
) -> bool {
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
    if state.clock.current_time_minutes < next_strike {
        return false;
    }
    if state.actor_current_room_id(content, actor_id) != state.current_room_id {
        return false;
    }
    state.stance(target_id) == ActorStance::Hostile
        && state.actor_stat(target_id, &combat.health_stat_id) > 0
        && state.actor_current_room_id(content, target_id) == state.current_room_id
}

fn render_hostile_heal_message(
    content: &ContentPack,
    state: &WorldState,
    actor_id: &str,
    target_id: &str,
    amount: i32,
    actual_healed: i32,
    remaining: i32,
    message: &str,
) -> String {
    let combat = &content.settings.combat;
    let effective_healed = if actual_healed > 0 {
        actual_healed
    } else {
        amount
    };
    let amount_str = effective_healed.to_string();
    let remaining_str = remaining.to_string();
    let target_max_hp =
        state.effective_actor_stat_maximum(content, target_id, &combat.health_stat_id);
    let recovery = crate::engine::combat_prose::describe_heal_magnitude(
        content,
        effective_healed,
        target_max_hp,
    );
    let condition =
        crate::engine::combat_prose::describe_health_condition(content, remaining, target_max_hp);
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
        ("recovery", recovery.as_str()),
        ("condition", condition.as_str()),
    ];

    let custom_line = if !message.is_empty() {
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

    custom_line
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
                format!("{actor_name} channels restorative magic into itself, {recovery}.")
            } else {
                format!("{actor_name} channels restorative magic into {target_name}, {recovery}.")
            }
        })
}
