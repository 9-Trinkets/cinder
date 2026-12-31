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
pub(super) use defeat::{defeat_actor, defeat_actor_with_xp, defeat_player_if_dead};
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

pub(super) fn spawn_defeat_drops(
    state: &mut WorldState,
    content: &ContentPack,
    actor_id: &str,
    room_id: &str,
    lines: &mut crate::engine::narrative::NarrativeLines,
) {
    let resolved = state.drain_actor_inventory(actor_id);
    if resolved.is_empty() {
        return;
    }
    let mut dropped_labels = Vec::new();
    for (item_id, count) in &resolved {
        for _ in 0..*count {
            state.add_item_to_storage(
                item_id,
                crate::content::types::ItemStorageTarget::CurrentRoom,
                room_id,
            );
        }
        if let Some(item) = content.item(item_id) {
            dropped_labels.push(if *count > 1 {
                format!("{} x{count}", item.label)
            } else {
                item.label.clone()
            });
        }
    }
    if dropped_labels.is_empty() {
        return;
    }
    if room_id == state.current_room_id {
        let actor_name = actor_display_name(state, content, actor_id);
        if let Some(line) = content.render_message(
            "combat.defeat_drop",
            &[
                ("actor", actor_name.as_str()),
                ("items", content.join_list(&dropped_labels).as_str()),
                ("room", room_id),
            ],
        ) {
            lines.narration(line);
        }
    }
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
        .combat
        .actor_resistance_overrides
        .get(target_actor_id)
        .and_then(|overrides| overrides.get(kind).copied())
        .unwrap_or_else(|| {
            state
                .actor(content, target_actor_id)
                .map(|actor| actor.resistances.get(kind).copied().unwrap_or(0))
                .unwrap_or(0)
        });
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

/// Resolves player death when `rescue_room_id` is configured:
/// 1. Narrates the pack's `death_experience_message` (if any).
/// 2. If `rescue_fee` is set and the player cannot afford it, narrates
///    `rescue_unaffordable_message` and transitions to `GamePhase::GameEnded`.
/// 3. Otherwise deducts the revival fee, restores HP/MP, relocates the player
///    to `rescue_room_id` with all gear intact, respawns regular dungeon floors,
///    narrates the revival + optional reviver NPC speech, and renders the room.
pub(super) fn apply_knockout_rescue(
    state: &mut WorldState,
    content: &ContentPack,
    rescue_room_id: &str,
    lines: &mut crate::engine::narrative::NarrativeLines,
) {
    let combat = &content.settings.combat;
    let player_id = combat.player_actor_id.clone();
    let reviver_name = combat
        .rescue_npc_id
        .as_deref()
        .map(|id| actor_display_name(state, content, id))
        .unwrap_or_else(|| "the Keeper".to_string());

    if combat.rescue_paced || combat.death_experience_message.is_some() {
        state.pending_paced_reveal = true;
    }

    if let Some(death_line) = combat
        .death_experience_message
        .as_deref()
        .and_then(|key| content.render_message(key, &[("reviver", reviver_name.as_str())]))
    {
        lines.narration(death_line);
    }

    let (fee_paid, remaining_balance, currency_label) =
        match charge_rescue_fee(state, content, &player_id, &reviver_name, lines) {
            Some(paid) => paid,
            None => return,
        };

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
    record_rescue_chronicle(state, content, &reviver_name, fee_paid, &currency_label);
    crate::engine::dungeon::respawn_dungeon_floors(state, content);

    let fee_str = fee_paid.to_string();
    let balance_str = remaining_balance.to_string();
    let vars = [
        ("reviver", reviver_name.as_str()),
        ("fee", fee_str.as_str()),
        ("balance", balance_str.as_str()),
        ("currency", currency_label.as_str()),
    ];
    let line = combat
        .rescue_message
        .as_deref()
        .and_then(|key| content.render_message(key, &vars))
        .unwrap_or_else(|| {
            crate::engine::reducer::observation::render_story_text(
                &combat.player_defeat_text,
                state,
            )
        });
    lines.narration(line);

    if let Some(speech) = combat
        .rescue_npc_speech_message
        .as_deref()
        .and_then(|key| content.render_message(key, &vars))
    {
        lines
            .0
            .push(crate::engine::narrative::NarrativeLine::speech(
                reviver_name,
                None,
                speech,
            ));
    }

    if let Some(obs) = crate::engine::reducer::render_room_observation(
        content,
        state,
        rescue_room_id,
        crate::engine::events::ObservationMode::Summary,
    ) {
        lines.extend_lines(obs.0);
    }
}

/// Checks and deducts `combat.rescue_fee` if configured. Returns `None` and sets
/// `GamePhase::GameEnded` when the player cannot afford revival.
fn charge_rescue_fee(
    state: &mut WorldState,
    content: &ContentPack,
    player_id: &str,
    reviver_name: &str,
    lines: &mut crate::engine::narrative::NarrativeLines,
) -> Option<(u32, u32, String)> {
    let combat = &content.settings.combat;
    let Some(fee) = combat.rescue_fee.filter(|&f| f > 0) else {
        return Some((0, 0, String::new()));
    };
    let Some(currency) = content.settings.currency.as_ref() else {
        return Some((0, 0, String::new()));
    };
    let balance = state
        .effective_actor_stat(content, player_id, &currency.stat_id)
        .max(0) as u32;
    if balance < fee {
        let fee_str = fee.to_string();
        let balance_str = balance.to_string();
        let line = combat
            .rescue_unaffordable_message
            .as_deref()
            .and_then(|key| {
                content.render_message(
                    key,
                    &[
                        ("reviver", reviver_name),
                        ("fee", fee_str.as_str()),
                        ("balance", balance_str.as_str()),
                        ("currency", currency.label.as_str()),
                    ],
                )
            })
            .unwrap_or_else(|| {
                crate::engine::reducer::observation::render_story_text(
                    &combat.player_defeat_text,
                    state,
                )
            });
        lines.narration(line);
        state.phase = crate::engine::state::GamePhase::GameEnded;
        return None;
    }
    let _ = state.adjust_actor_stat(content, player_id, &currency.stat_id, -(fee as i32));
    let remaining = state
        .effective_actor_stat(content, player_id, &currency.stat_id)
        .max(0) as u32;
    Some((fee, remaining, currency.label.clone()))
}

fn record_rescue_chronicle(
    state: &mut WorldState,
    content: &ContentPack,
    reviver_name: &str,
    fee_paid: u32,
    currency_label: &str,
) {
    if content.settings.dungeon.is_none() {
        return;
    }
    state.generated_world.telemetry.record_knockout();
    let deed = if fee_paid > 0 && !currency_label.is_empty() {
        format!(
            "Died in the Labyrinth; Guild scouts retrieved the body and {reviver_name} revived the adventurer at the altar for {fee_paid} {currency_label}."
        )
    } else {
        "Was knocked out in the Labyrinth and rescued by Guild scouts.".to_string()
    };
    state.generated_world.chronicle.record_deed(deed);
    if let Some(reviver_id) = content.settings.combat.rescue_npc_id.as_deref() {
        let mem_id = content.actor_memory_id(reviver_id);
        let personal = if fee_paid > 0 && !currency_label.is_empty() {
            format!(
                "Guild scouts brought this adventurer's body to your altar and you revived them for {fee_paid} {currency_label}."
            )
        } else {
            "Guild scouts brought this adventurer to you after they fell in the Labyrinth."
                .to_string()
        };
        state
            .generated_world
            .chronicle
            .record_personal_memory(mem_id, personal);
    }
}

pub(super) fn record_dungeon_defeat(
    state: &mut WorldState,
    content: &ContentPack,
    actor_id: &str,
    actor_name: &str,
    is_allied: bool,
    is_civilian: bool,
) {
    if content.settings.dungeon.is_none() || is_allied || is_civilian {
        return;
    }
    let is_guardian = state.actor(content, actor_id).is_some_and(|actor| {
        actor.has_capability(crate::content::types::ActorCapability::MajorEnemy)
    });
    state
        .generated_world
        .telemetry
        .record_enemy_defeated(is_guardian);
    if is_guardian {
        state
            .generated_world
            .chronicle
            .record_deed(format!("Defeated Floor Guardian {actor_name}."));
        state.generated_world.chronicle.record_rumor(format!(
            "Word reached the Guild Hall that a lone adventurer defeated {actor_name}."
        ));
        if let Some(source_floor) = state
            .generated_world
            .floors
            .values()
            .find(|f| f.guardian_actor_id.as_deref() == Some(actor_id))
            .map(|f| f.floor_number)
        {
            state
                .pending_quest_posts
                .push(crate::engine::dungeon::PendingQuestPost::Standalone {
                    target_floor: source_floor.saturating_add(1),
                    source_floor: Some(source_floor),
                });
        }
    }
}
