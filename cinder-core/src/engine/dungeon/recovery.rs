//! Frictionless fallen-delver recovery and altar revival.
//!
//! When an actor with [`ActorCapability::Recoverable`] falls in combat, their
//! body becomes a carryable item in the room (backed by a persistent
//! [`FallenDelverRecord`] in `GeneratedWorld`). Carrying that body to any
//! [`ActorCapability::Reviver`] NPC surfaces a dynamic `Revive <Name>`
//! interaction that restores the delver to life with full vitals and a
//! permanent personal memory of their rescuer.

use super::types::{FallenDelverRecord, RecoveryBountyRecord};
use crate::content::types::{
    ActorCapability, ActorDefinition, Condition, ContentPack, DungeonRecoveryBountyDefinition,
    Interaction, ItemDefinition, ItemKind, ItemStorageTarget, WorldEffect,
};
use crate::engine::narrative::NarrativeLines;
use crate::engine::state::{ActorStance, PendingActorReaction, WorldState};

const FALLEN_DELVER_TAG: &str = "fallen_delver";
const REVIVE_INTERACTION_PREFIX: &str = "revive_";
const CLAIM_BOUNTY_INTERACTION_ID: &str = "claim_recovery_bounty";

pub fn corpse_item_id_for_actor(actor_id: &str) -> String {
    format!("corpse_{actor_id}")
}

pub fn corpse_item_definition_for_actor(actor: &ActorDefinition) -> ItemDefinition {
    build_corpse_item_definition(&corpse_item_id_for_actor(&actor.id), &actor.name)
}

pub(super) fn corpse_item_definition_for_record(record: &FallenDelverRecord) -> ItemDefinition {
    build_corpse_item_definition(&record.corpse_item_id, &record.actor_name)
}

fn build_corpse_item_definition(item_id: &str, actor_name: &str) -> ItemDefinition {
    let lower_name = actor_name.to_ascii_lowercase();
    let mut aliases = vec![
        "corpse".to_string(),
        "body".to_string(),
        "fallen delver".to_string(),
        lower_name.clone(),
        format!("{lower_name}'s body"),
    ];
    if let Some(first_word) = lower_name.split_whitespace().next()
        && first_word != lower_name
    {
        aliases.push(first_word.to_string());
    }
    ItemDefinition {
        id: item_id.to_string(),
        label: format!("Fallen Delver: {actor_name}"),
        aliases,
        description: format!(
            "The still form of {actor_name}, gear intact. Bring them back to a reviver's altar so they can be called back to life."
        ),
        kind: ItemKind::Misc,
        tags: vec![FALLEN_DELVER_TAG.to_string()],
        value: None,
        ..Default::default()
    }
}

/// Records a fallen `Recoverable` delver and places their carryable corpse
/// item in `death_room`.
pub(crate) fn record_fallen_delver_corpse(
    state: &mut WorldState,
    content: &ContentPack,
    actor_id: &str,
    actor_name: &str,
    death_room: &str,
    lines: &mut NarrativeLines,
) {
    if !place_fallen_delver(
        state,
        actor_id,
        actor_name,
        death_room,
        infer_floor_number(content, state, death_room),
    ) {
        return;
    }
    if death_room == state.current_room_id {
        let line = content
            .render_message(
                "combat.delver_corpse_left",
                &[("actor", actor_name)],
            )
            .unwrap_or_else(|| {
                format!(
                    "{actor_name} lies still on the stone—you can carry their body back to the altar to be revived."
                )
            });
        lines.narration(line);
    }
}

pub(super) fn place_fallen_delver(
    state: &mut WorldState,
    actor_id: &str,
    actor_name: &str,
    death_room: &str,
    floor_number: u32,
) -> bool {
    let corpse_item_id = corpse_item_id_for_actor(actor_id);
    if state
        .generated_world
        .fallen_delvers
        .contains_key(&corpse_item_id)
    {
        return false;
    }
    let was_allied = state.stance(actor_id) == ActorStance::Allied;
    state.generated_world.fallen_delvers.insert(
        corpse_item_id.clone(),
        FallenDelverRecord {
            actor_id: actor_id.to_string(),
            actor_name: actor_name.to_string(),
            corpse_item_id: corpse_item_id.clone(),
            floor_number,
            death_room_id: death_room.to_string(),
            was_allied,
        },
    );
    state.add_item_to_storage(&corpse_item_id, ItemStorageTarget::CurrentRoom, death_room);
    true
}

/// Builds dynamic `Revive <Name>` interactions offered by any `Reviver` NPC
/// whenever the player carries one or more fallen delver corpses.
pub(crate) fn reviver_interactions_for_actor(
    state: &WorldState,
    actor: &ActorDefinition,
) -> Vec<Interaction> {
    if !actor.has_capability(ActorCapability::Reviver)
        || state.generated_world.fallen_delvers.is_empty()
    {
        return Vec::new();
    }
    state
        .generated_world
        .fallen_delvers
        .values()
        .filter(|record| state.has_item(&record.corpse_item_id))
        .map(|record| {
            let lower_name = record.actor_name.to_ascii_lowercase();
            Interaction {
                id: format!("{REVIVE_INTERACTION_PREFIX}{}", record.actor_id),
                label: format!("Revive {}", record.actor_name),
                aliases: vec![format!("revive {lower_name}"), "revive".to_string()],
                when: vec![Condition::Carries(record.corpse_item_id.clone())],
                lines: Vec::new(),
                effects: vec![WorldEffect::ReviveFallenDelver {
                    corpse_item_id: record.corpse_item_id.clone(),
                }],
                repeatable: true,
            }
        })
        .collect()
}

/// Resolves [`WorldEffect::ReviveFallenDelver`]: consumes the carried corpse,
/// restores the delver to full vitals in the reviver's room, records their
/// personal memory of rescue, and narrates their return.
pub(crate) fn revive_fallen_delver(
    state: &mut WorldState,
    content: &ContentPack,
    corpse_item_id: &str,
    lines: Option<&mut NarrativeLines>,
) {
    if !state.has_item(corpse_item_id) {
        return;
    }
    let Some(record) = state.generated_world.fallen_delvers.remove(corpse_item_id) else {
        return;
    };
    state.remove_item(corpse_item_id);

    let health_stat = &content.settings.combat.health_stat_id;
    let max_hp = state
        .effective_actor_stat_maximum(content, &record.actor_id, health_stat)
        .max(1);
    let _ = state.adjust_actor_stat(content, &record.actor_id, health_stat, max_hp);
    for (stat_id, _) in &content.stats.actor {
        if stat_id != health_stat && state.actor_stat(&record.actor_id, stat_id) >= 0 {
            let max_val = state.effective_actor_stat_maximum(content, &record.actor_id, stat_id);
            let current = state.actor_stat(&record.actor_id, stat_id);
            if max_val > current && stat_id == "mp" {
                let _ = state.adjust_actor_stat(content, &record.actor_id, stat_id, max_val);
            }
        }
    }

    let revive_room = state.current_room_id.clone();
    state.set_actor_room(&record.actor_id, &revive_room);
    state.combat.next_hostile_strike_at.remove(&record.actor_id);
    state.combat.telegraphed_attacks.remove(&record.actor_id);

    if record.was_allied {
        state.set_actor_stance(content, &record.actor_id, ActorStance::Allied, true);
        let _ = state.assign_party_order(content, &record.actor_id, "follow".to_string());
    } else if let Some(actor) = state.actor(content, &record.actor_id) {
        let pause_ticks = content
            .movement_rules_for_actor(actor)
            .engagement_pause_ticks
            .max(3);
        state.engage_actor(
            &record.actor_id,
            pause_ticks.saturating_mul(content.settings.tick_minutes_per_turn.max(1)),
        );
    }

    let canonical_id = content.actor_memory_id(&record.actor_id).to_string();
    let count_entry = state
        .generated_world
        .delver_revival_counts
        .entry(canonical_id.clone())
        .or_insert(0);
    *count_entry = count_entry.saturating_add(1);
    let revival_count = *count_entry;

    let memory_note = if revival_count == 1 {
        format!(
            "This adventurer recovered my body from Floor {} and carried me back to the altar to be revived; I owe them my life.",
            record.floor_number
        )
    } else {
        format!(
            "This adventurer saved me again (rescue #{revival_count}), recovering my body from Floor {} and carrying me back to the altar.",
            record.floor_number
        )
    };
    state
        .generated_world
        .chronicle
        .record_personal_memory(&canonical_id, memory_note);

    enqueue_recovery_bounty_and_rumor(state, content, &record);

    let situation_note = if revival_count == 1 {
        format!(
            "You have just woken up alive on the altar stone after being revived from death. The adventurer standing beside you recovered your body from Floor {} and carried you back here. Speak spontaneously in 1 to 2 sentences in your own voice, reacting to waking up alive and realizing they saved you.",
            record.floor_number
        )
    } else {
        format!(
            "You have just woken up alive on the altar stone after being revived from death yet again. The adventurer standing beside you recovered your body from Floor {}—this is now rescue #{revival_count} by them! Speak spontaneously in 1 to 2 sentences in your own voice, acknowledging that they have hauled you back from death {revival_count} times now.",
            record.floor_number
        )
    };
    if !super::quests_rescue::has_scripted_revival(state, &record.actor_id) {
        state.pending_actor_reactions.push(PendingActorReaction {
            actor_id: record.actor_id.clone(),
            room_id: revive_room.clone(),
            situation_note,
        });
    }

    if let Some(lines) = lines {
        let reviver_name = find_reviver_name_in_room(content, state, &revive_room);
        let floor_str = record.floor_number.to_string();
        let vars = [
            ("actor", record.actor_name.as_str()),
            ("reviver", reviver_name.as_str()),
            ("floor", floor_str.as_str()),
        ];
        let narration = content
            .render_message("combat.delver_revived", &vars)
            .unwrap_or_else(|| {
                format!(
                    "{reviver_name} calls {}'s thread back across the dark. Color returns to their face, and they draw a sharp breath upon the altar stone.",
                    record.actor_name
                )
            });
        lines.narration(narration);
    }
}

/// Builds dynamic interactions offered by `Reviver` and `BountyRegistrar` NPCs.
pub(crate) fn dynamic_recovery_interactions_for_actor(
    state: &WorldState,
    actor: &ActorDefinition,
) -> Vec<Interaction> {
    let mut interactions = reviver_interactions_for_actor(state, actor);
    interactions.extend(bounty_registrar_interactions_for_actor(state, actor));
    interactions
}

fn bounty_registrar_interactions_for_actor(
    state: &WorldState,
    actor: &ActorDefinition,
) -> Vec<Interaction> {
    if !actor.has_capability(ActorCapability::BountyRegistrar)
        || state.generated_world.pending_recovery_bounties.is_empty()
    {
        return Vec::new();
    }
    let bounties = &state.generated_world.pending_recovery_bounties;
    let label = if bounties.len() == 1 {
        format!("Claim Recovery Bounty · {}", bounties[0].actor_name)
    } else {
        format!("Claim Recovery Bounty ×{}", bounties.len())
    };
    vec![Interaction {
        id: CLAIM_BOUNTY_INTERACTION_ID.to_string(),
        label,
        aliases: vec![
            "claim bounty".to_string(),
            "claim recovery bounty".to_string(),
            "recovery bounty".to_string(),
        ],
        when: Vec::new(),
        lines: Vec::new(),
        effects: vec![WorldEffect::ClaimRecoveryBounties],
        repeatable: true,
    }]
}

/// Resolves [`WorldEffect::ClaimRecoveryBounties`]: pays out floor-scaled
/// currency and XP for all pending rescues, records a personal memory on the
/// registrar NPC, and queues a grounded in-character thank-you reaction.
pub(crate) fn claim_recovery_bounties(
    state: &mut WorldState,
    content: &ContentPack,
    mut lines: Option<&mut NarrativeLines>,
) {
    let bounties = std::mem::take(&mut state.generated_world.pending_recovery_bounties);
    if bounties.is_empty() {
        return;
    }
    let total_gold: i32 = bounties
        .iter()
        .map(|b| b.gold_reward)
        .fold(0, i32::saturating_add);
    let total_xp: u32 = bounties
        .iter()
        .map(|b| b.xp_reward)
        .fold(0, u32::saturating_add);
    let deepest_floor = bounties.iter().map(|b| b.floor_number).max().unwrap_or(1);
    let names: Vec<String> = bounties.iter().map(|b| b.actor_name.clone()).collect();
    let names_joined = content.join_list(&names);

    let player_id = content.settings.combat.player_actor_id.clone();
    let (currency_stat, currency_label) = content
        .settings
        .currency
        .as_ref()
        .map(|c| (c.stat_id.as_str(), c.label.as_str()))
        .unwrap_or(("gold", "Gold"));
    if total_gold > 0 && content.stats.actor.contains_key(currency_stat) {
        let _ = state.adjust_actor_stat(content, &player_id, currency_stat, total_gold);
    }

    let claim_room = state.current_room_id.clone();
    let registrar = find_registrar_in_room(content, state, &claim_room);
    let registrar_name = registrar
        .as_ref()
        .map(|(_, name)| name.clone())
        .unwrap_or_else(|| "The Guild".to_string());

    if let Some((registrar_id, _)) = registrar {
        let canonical_id = content.actor_memory_id(&registrar_id).to_string();
        state.generated_world.chronicle.record_personal_memory(
            &canonical_id,
            format!(
                "This adventurer recovered {names_joined} from the Labyrinth (deepest Floor {deepest_floor}) and claimed a Guild recovery bounty."
            ),
        );
        state.pending_actor_reactions.push(PendingActorReaction {
            actor_id: registrar_id,
            room_id: claim_room,
            situation_note: format!(
                "You just paid out a Guild recovery bounty ({total_gold} {currency_label}) to the adventurer standing before you for bringing {names_joined} back alive from the Labyrinth (Floor {deepest_floor}). Speak warmly in 1 to 2 sentences in your own voice, thanking them for bringing fellow delvers home."
            ),
        });
    }

    if let Some(lines) = lines.as_deref_mut() {
        let gold_str = total_gold.to_string();
        let vars = [
            ("registrar", registrar_name.as_str()),
            ("gold", gold_str.as_str()),
            ("currency", currency_label),
            ("names", names_joined.as_str()),
        ];
        let line = content
            .render_message("combat.recovery_bounty_claimed", &vars)
            .unwrap_or_else(|| {
                format!(
                    "{registrar_name} logs the safe return of {names_joined} in the Guild ledger and counts out {total_gold} {currency_label} as your recovery bounty."
                )
            });
        lines.narration(line);
    }

    if total_xp > 0 {
        let mut fallback = NarrativeLines::default();
        let out = lines.unwrap_or(&mut fallback);
        crate::engine::reducer::combat::apply_actor_xp_award(
            state, content, &player_id, total_xp, &player_id, out,
        );
    }
}

fn enqueue_recovery_bounty_and_rumor(
    state: &mut WorldState,
    content: &ContentPack,
    record: &FallenDelverRecord,
) {
    let formula = content
        .settings
        .dungeon
        .as_ref()
        .and_then(|d| d.recovery_bounty.clone())
        .unwrap_or_else(DungeonRecoveryBountyDefinition::default);
    state
        .generated_world
        .pending_recovery_bounties
        .push(RecoveryBountyRecord {
            actor_id: record.actor_id.clone(),
            actor_name: record.actor_name.clone(),
            floor_number: record.floor_number,
            gold_reward: formula.gold_for_floor(record.floor_number),
            xp_reward: formula.xp_for_floor(record.floor_number),
        });
    state.generated_world.chronicle.record_rumor(format!(
        "Word around the Guild is an adventurer hauled a fallen delver back from Floor {} to the Sanctum of Return.",
        record.floor_number
    ));
}

fn find_registrar_in_room(
    content: &ContentPack,
    state: &WorldState,
    room_id: &str,
) -> Option<(String, String)> {
    state
        .onstage_actors(content)
        .find(|actor| {
            actor.has_capability(ActorCapability::BountyRegistrar)
                && state.actor_is_in_room(content, &actor.id, room_id)
        })
        .map(|actor| (actor.id.clone(), actor.name.clone()))
}

pub(crate) fn is_actor_currently_fallen(state: &WorldState, actor_id: &str) -> bool {
    state
        .generated_world
        .fallen_delvers
        .values()
        .any(|record| record.actor_id == actor_id)
}

fn find_reviver_name_in_room(content: &ContentPack, state: &WorldState, room_id: &str) -> String {
    state
        .onstage_actors(content)
        .find(|actor| {
            actor.has_capability(ActorCapability::Reviver)
                && state.actor_is_in_room(content, &actor.id, room_id)
        })
        .map(|actor| actor.name.clone())
        .unwrap_or_else(|| "The Keeper".to_string())
}

fn infer_floor_number(content: &ContentPack, state: &WorldState, room_id: &str) -> u32 {
    if let Some(floor_label) = content.room(room_id).and_then(|room| room.floor.as_deref())
        && let Some(num) = floor_label
            .strip_prefix('F')
            .or_else(|| floor_label.strip_prefix('f'))
            .and_then(|rest| rest.parse::<u32>().ok())
    {
        return num;
    }
    state
        .story_vars
        .get("current_floor")
        .and_then(|v| v.parse::<u32>().ok())
        .filter(|n| *n > 0)
        .unwrap_or(1)
}
