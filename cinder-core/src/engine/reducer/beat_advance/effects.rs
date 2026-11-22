use crate::content::types::{AdvanceEffect, ContentPack, SurvivorRewardDefinition};
use crate::engine::hooks::apply_narrating_world_hook_effects;
use crate::engine::narrative::{NarrativeLine, NarrativeLines};
use crate::engine::reducer::handlers::{handle_item_transferred, rendered_message_line};
use crate::engine::state::WorldState;
use crate::engine::world_mutation::{WorldMutation, WorldMutationApplier};

pub(crate) fn apply_stage_effects(
    state: &mut WorldState,
    content: &ContentPack,
    effects: &[AdvanceEffect],
    messages: &mut Vec<NarrativeLine>,
) {
    for effect in effects {
        if let Err(error) = apply_stage_effect(state, content, effect, messages) {
            eprintln!("[cinder] stage effect error: {error}");
        }
    }
}

pub(crate) fn apply_stage_effect(
    state: &mut WorldState,
    content: &ContentPack,
    effect: &AdvanceEffect,
    messages: &mut Vec<NarrativeLine>,
) -> Result<(), String> {
    if let Some(mutation) = effect_as_world_mutation(effect) {
        return WorldMutationApplier::new(state, content).apply(&mutation);
    }
    if apply_item_effect(state, content, effect, messages) {
        return Ok(());
    }
    if let Some(res) = apply_feature_effect(state, content, effect) {
        return res;
    }

    match effect {
        AdvanceEffect::AwardXp { actor_id, amount } => {
            apply_award_xp_effect(state, content, actor_id, *amount, messages);
            Ok(())
        }
        AdvanceEffect::RunHook { hook_id } => {
            apply_run_hook_effect(state, content, hook_id, messages)
        }
        AdvanceEffect::EmitSignal { signal } => {
            messages.extend(super::advance_objective_for_signal(state, content, signal));
            Ok(())
        }
        AdvanceEffect::ActivateStage { stage_id } => {
            apply_activate_stage_effect(state, content, stage_id, messages);
            Ok(())
        }
        AdvanceEffect::QueueSequence {
            sequence_id,
            immediate,
        } => apply_queue_sequence_effect(state, content, sequence_id, *immediate, messages),
        AdvanceEffect::SetFollowsPlayer { actor_id, follows } => {
            state.set_follows_player(actor_id, *follows);
            Ok(())
        }
        AdvanceEffect::SetPartyOrder { actor_id, order } => {
            state.set_authored_party_order(actor_id, order.clone());
            Ok(())
        }
        AdvanceEffect::ResolveSurvivorRewards {
            rewards,
            survivor_count_story_var,
            all_survived_story_var,
            all_survived_message,
        } => {
            resolve_survivor_rewards(
                state,
                content,
                rewards,
                survivor_count_story_var,
                all_survived_story_var,
                all_survived_message,
                messages,
            );
            Ok(())
        }
        _ => Ok(()),
    }
}

fn apply_item_effect(
    state: &mut WorldState,
    content: &ContentPack,
    effect: &AdvanceEffect,
    messages: &mut Vec<NarrativeLine>,
) -> bool {
    match effect {
        AdvanceEffect::GrantItem {
            item_id,
            count,
            message,
        } => {
            for _ in 0..*count {
                state.add_item(item_id);
            }
            push_effect_message(content, message, messages);
            true
        }
        AdvanceEffect::RemoveItem {
            item_id,
            count,
            message,
        } => {
            apply_remove_item_effect(state, content, item_id, *count, message, messages);
            true
        }
        AdvanceEffect::ConsumeItem { item_id } => {
            apply_consume_item_effect(state, content, item_id, messages);
            true
        }
        _ => false,
    }
}

fn apply_feature_effect(
    state: &mut WorldState,
    content: &ContentPack,
    effect: &AdvanceEffect,
) -> Option<Result<(), String>> {
    match effect {
        AdvanceEffect::SetFeatureState {
            feature,
            state: new_state,
        } => Some(apply_set_feature_state_effect(
            state, content, feature, new_state,
        )),
        AdvanceEffect::AdjustFeatureIntegrity { feature, delta } => {
            let (room_id, feature_id) = resolve_feature_id(state, feature);
            state.adjust_feature_integrity(content, &room_id, &feature_id, *delta);
            Some(Ok(()))
        }
        AdvanceEffect::SetFeatureItems { feature, items } => Some(apply_set_feature_items_effect(
            state, content, feature, items,
        )),
        _ => None,
    }
}

fn effect_as_world_mutation(effect: &AdvanceEffect) -> Option<WorldMutation> {
    match effect {
        AdvanceEffect::AdjustActorStat {
            actor_id,
            stat,
            delta,
        } => Some(WorldMutation::AdjustActorStat {
            actor_id: actor_id.clone(),
            stat: stat.clone(),
            delta: *delta,
        }),
        AdvanceEffect::AdjustPairStat {
            participant_a_id,
            participant_b_id,
            stat,
            delta,
        } => Some(WorldMutation::AdjustPairStat {
            participant_a_id: participant_a_id.clone(),
            participant_b_id: participant_b_id.clone(),
            stat: stat.clone(),
            delta: *delta,
        }),
        AdvanceEffect::SetStoryVar { key, value } => Some(WorldMutation::SetStoryVar {
            key: key.clone(),
            value: value.clone(),
        }),
        _ => None,
    }
}

fn resolve_feature_id(state: &WorldState, feature: &str) -> (String, String) {
    feature
        .split_once('/')
        .map(|(room, feat)| (room.to_string(), feat.to_string()))
        .unwrap_or_else(|| (state.current_room_id.clone(), feature.to_string()))
}

fn apply_remove_item_effect(
    state: &mut WorldState,
    content: &ContentPack,
    item_id: &str,
    count: u32,
    message: &str,
    messages: &mut Vec<NarrativeLine>,
) {
    let mut removed = false;
    for _ in 0..count {
        if state.remove_item(item_id) {
            removed = true;
        } else if let Some(matching_id) = state
            .inventory
            .player_inventory
            .keys()
            .find(|id| {
                content
                    .item(id)
                    .is_some_and(|item| item.tags.iter().any(|t| t == item_id))
            })
            .cloned()
        {
            if state.remove_item(&matching_id) {
                removed = true;
            }
        }
    }
    if removed {
        push_effect_message(content, message, messages);
    }
}

fn apply_activate_stage_effect(
    state: &mut WorldState,
    content: &ContentPack,
    stage_id: &str,
    messages: &mut Vec<NarrativeLine>,
) {
    if state
        .active_objective_stage_ids
        .iter()
        .any(|id| id == stage_id)
        || state.completed_stage_ids.contains(stage_id)
    {
        return;
    }
    let Some(stage) = content.beats.stages.iter().find(|s| s.id == stage_id) else {
        eprintln!("[cinder] activate_stage error: stage '{stage_id}' not found");
        return;
    };
    state.active_objective_stage_ids.push(stage_id.to_string());
    state
        .stage_started_minutes
        .insert(stage_id.to_string(), state.clock.current_time_minutes);

    if !stage.update_message.is_empty() {
        let msg = super::super::observation::render_story_text(&stage.update_message, state);
        messages.push(NarrativeLine::from_authored_text(msg));
    }
    apply_stage_effects(state, content, &stage.on_advance_effects, messages);
}

fn apply_consume_item_effect(
    state: &mut WorldState,
    content: &ContentPack,
    item_id: &str,
    messages: &mut Vec<NarrativeLine>,
) {
    let room_id = state.current_room_id.clone();
    if state.remove_item_from_storage(
        item_id,
        crate::content::types::ItemStorageTarget::PlayerInventory,
        &room_id,
    ) && let Some(line) = rendered_message_line(
        content,
        "item.consumed_use",
        &[("label", content.item_label(item_id))],
    ) {
        messages.push(line);
    }
}

fn apply_set_feature_state_effect(
    state: &mut WorldState,
    content: &ContentPack,
    feature: &str,
    new_state: &str,
) -> Result<(), String> {
    let (room_id, feature_id) = resolve_feature_id(state, feature);
    if state.set_feature_state(content, &room_id, &feature_id, new_state) {
        Ok(())
    } else {
        Err(format!(
            "feature '{room_id}/{feature_id}' cannot be put in state '{new_state}'"
        ))
    }
}

fn apply_set_feature_items_effect(
    state: &mut WorldState,
    content: &ContentPack,
    feature: &str,
    items: &std::collections::BTreeMap<String, u32>,
) -> Result<(), String> {
    let (room_id, feature_id) = resolve_feature_id(state, feature);
    let exists = content
        .room(&room_id)
        .is_some_and(|room| room.features.iter().any(|f| f.id == feature_id));
    if exists {
        state.set_feature_items(&room_id, &feature_id, items);
        Ok(())
    } else {
        Err(format!("feature '{room_id}/{feature_id}' does not exist"))
    }
}

fn apply_award_xp_effect(
    state: &mut WorldState,
    content: &ContentPack,
    actor_id: &str,
    amount: u32,
    messages: &mut Vec<NarrativeLine>,
) {
    let target = if actor_id.is_empty() {
        &content.settings.combat.player_actor_id
    } else {
        actor_id
    };
    let mut lines = NarrativeLines(std::mem::take(messages));
    crate::engine::reducer::combat::apply_actor_xp_award(
        state,
        content,
        target,
        amount,
        &content.settings.combat.player_actor_id,
        &mut lines,
    );
    *messages = lines.0;
}

fn apply_run_hook_effect(
    state: &mut WorldState,
    content: &ContentPack,
    hook_id: &str,
    messages: &mut Vec<NarrativeLine>,
) -> Result<(), String> {
    let input = serde_json::json!({
        "event_id": hook_id,
        "actor_stats": state.combat.actor_stats,
    });
    let mut lines = NarrativeLines(std::mem::take(messages));
    let result = apply_narrating_world_hook_effects(state, content, hook_id, input, &mut lines);
    *messages = lines.0;
    result
}

fn apply_queue_sequence_effect(
    state: &mut WorldState,
    content: &ContentPack,
    sequence_id: &str,
    immediate: bool,
    messages: &mut Vec<NarrativeLine>,
) -> Result<(), String> {
    if content.sequence(sequence_id).is_none() {
        return Err(format!("unknown scripted sequence '{sequence_id}'"));
    }
    state.queue_scripted_sequence(sequence_id);
    if immediate {
        messages.extend(crate::engine::scripted::drain_scripted_sequences(content, state).0);
    }
    Ok(())
}

fn resolve_survivor_rewards(
    state: &mut WorldState,
    content: &ContentPack,
    rewards: &[SurvivorRewardDefinition],
    survivor_count_story_var: &str,
    all_survived_story_var: &str,
    all_survived_message: &str,
    messages: &mut Vec<NarrativeLine>,
) {
    let health_stat_id = &content.settings.combat.health_stat_id;
    let mut survivor_count = 0;
    for reward in rewards {
        if state.actor_is_defeated(&reward.actor_id, health_stat_id) {
            continue;
        }
        survivor_count += 1;
        let newly_unlocked = state.story_vars.get(&reward.unlock_story_var) != Some("true");
        state
            .story_vars
            .set_unchecked(&reward.unlock_story_var, "true");
        if newly_unlocked {
            let actor_name = state
                .actor_display_name(content, &reward.actor_id)
                .unwrap_or(&reward.actor_id);
            if let Some(speech) = content.render_message(&reward.message, &[])
                && !speech.trim().is_empty()
            {
                messages.push(NarrativeLine::speech(actor_name, None, speech));
            }
        }
        if !state.has_item(&reward.item_id) {
            let mut transfer_lines = NarrativeLines::default();
            state.actor_add_item(&reward.actor_id, &reward.item_id);
            let player_id = content.settings.combat.player_actor_id.clone();
            handle_item_transferred(
                state,
                content,
                &reward.item_id,
                &reward.actor_id,
                &player_id,
                Some(&reward.actor_id),
                &mut transfer_lines,
            );
            messages.extend(transfer_lines.0);
        }
    }
    state
        .story_vars
        .set_unchecked(survivor_count_story_var, &survivor_count.to_string());
    if !all_survived_story_var.is_empty() && survivor_count == rewards.len() {
        let newly_unlocked = state.story_vars.get(all_survived_story_var) != Some("true");
        state
            .story_vars
            .set_unchecked(all_survived_story_var, "true");
        if newly_unlocked {
            push_effect_message(content, all_survived_message, messages);
        }
    }
}

pub(crate) fn push_effect_message(
    content: &ContentPack,
    message: &str,
    messages: &mut Vec<NarrativeLine>,
) {
    if !message.is_empty()
        && let Some(line) = rendered_message_line(content, message, &[])
    {
        messages.push(line);
    }
}
