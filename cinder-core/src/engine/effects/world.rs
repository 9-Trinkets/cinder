use super::EffectContext;
use super::narrative::push_effect_message;
use crate::content::types::{
    ContentPack, ItemStorageTarget, SurvivorRewardDefinition, WorldEffect,
};
use crate::engine::hooks::{apply_narrating_world_hook_effects, apply_world_hook_effects};
use crate::engine::narrative::{NarrativeLine, NarrativeLines};
use crate::engine::reducer::beat_advance::advance_objective_for_signal;
use crate::engine::reducer::handlers::{
    handle_item_transferred, push_message, push_rendered_key_text, rendered_message_line,
};
use crate::engine::state::WorldState;
use std::collections::BTreeMap;

pub(super) fn try_apply_world_effect(
    state: &mut WorldState,
    content: &ContentPack,
    effect: &WorldEffect,
    ctx: EffectContext<'_>,
    mut lines: Option<&mut NarrativeLines>,
) -> Result<bool, String> {
    if try_apply_item_effect(state, content, effect, lines.as_deref_mut()) {
        return Ok(true);
    }
    if try_apply_dungeon_effect(state, content, effect, lines.as_deref_mut()) {
        return Ok(true);
    }
    if let Some(res) = try_apply_feature_effect(state, content, effect) {
        return res.map(|()| true);
    }
    match effect {
        WorldEffect::SetStoryVar {
            key,
            value,
            messages,
        } => {
            apply_set_story_var(state, content, key, value, messages, ctx, lines);
        }
        WorldEffect::RunHook { hook_id } => {
            apply_run_hook(state, content, hook_id, lines)?;
        }
        WorldEffect::EmitSignal { signal } => {
            let emitted = advance_objective_for_signal(state, content, signal);
            if let Some(lines) = lines {
                lines.extend_lines(emitted);
            }
        }
        WorldEffect::ActivateStage { stage_id } => {
            apply_activate_stage(state, content, stage_id, lines);
        }
        WorldEffect::QueueSequence {
            sequence_id,
            immediate,
        } => {
            apply_queue_sequence(state, content, sequence_id, *immediate, lines)?;
        }
        WorldEffect::ResolveSurvivorRewards {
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
                lines,
            );
        }
        _ => return Ok(false),
    }
    Ok(true)
}

fn try_apply_dungeon_effect(
    state: &mut WorldState,
    content: &ContentPack,
    effect: &WorldEffect,
    lines: Option<&mut NarrativeLines>,
) -> bool {
    match effect {
        WorldEffect::DescendToFloor { floor_number } => {
            crate::engine::dungeon::descend_to_floor(state, content, *floor_number, lines);
        }
        WorldEffect::RespawnDungeonFloors => {
            crate::engine::dungeon::respawn_dungeon_floors(state, content);
        }
        WorldEffect::ReviveFallenDelver { corpse_item_id } => {
            crate::engine::dungeon::recovery::revive_fallen_delver(
                state,
                content,
                corpse_item_id,
                lines,
            );
        }
        WorldEffect::ClaimRecoveryBounties => {
            crate::engine::dungeon::recovery::claim_recovery_bounties(state, content, lines);
        }
        WorldEffect::ReadQuestBoard { quest_id } => {
            crate::engine::dungeon::quests::read_quest_board(
                state,
                content,
                quest_id.as_deref(),
                lines,
            );
        }
        WorldEffect::AcceptQuest { quest_id } => {
            crate::engine::dungeon::quests::accept_quest(state, content, quest_id, lines);
        }
        WorldEffect::CompleteQuest { quest_id } => {
            crate::engine::dungeon::quests::complete_quest(state, content, quest_id, true, lines);
        }
        WorldEffect::StudyQuestSite { quest_id, site_id } => {
            crate::engine::dungeon::quests::study_quest_site(
                state, content, quest_id, site_id, lines,
            );
        }
        _ => return false,
    }
    true
}

fn try_apply_item_effect(
    state: &mut WorldState,
    content: &ContentPack,
    effect: &WorldEffect,
    lines: Option<&mut NarrativeLines>,
) -> bool {
    match effect {
        WorldEffect::GrantItem {
            item_id,
            count,
            message,
        } => {
            for _ in 0..*count {
                state.add_item(item_id);
            }
            push_effect_message(content, message, lines);
            true
        }
        WorldEffect::RemoveItem {
            item_id,
            count,
            message,
        } => {
            apply_remove_item(state, content, item_id, *count, message, lines);
            true
        }
        WorldEffect::ConsumeItem { item_id } => {
            apply_consume_item(state, content, item_id, lines);
            true
        }
        WorldEffect::AcquireItem {
            item_id,
            from_actor_id,
        } => {
            apply_acquire_item(state, content, item_id, from_actor_id.as_deref(), lines);
            true
        }
        _ => false,
    }
}

fn try_apply_feature_effect(
    state: &mut WorldState,
    content: &ContentPack,
    effect: &WorldEffect,
) -> Option<Result<(), String>> {
    match effect {
        WorldEffect::SetFeatureState {
            feature,
            state: new_state,
        } => Some(apply_set_feature_state(state, content, feature, new_state)),
        WorldEffect::AdjustFeatureIntegrity { feature, delta } => {
            let (room_id, feature_id) = resolve_feature_id(state, feature);
            state.adjust_feature_integrity(content, &room_id, &feature_id, *delta);
            Some(Ok(()))
        }
        WorldEffect::SetFeatureItems { feature, items } => {
            Some(apply_set_feature_items(state, content, feature, items))
        }
        _ => None,
    }
}

fn apply_set_story_var(
    state: &mut WorldState,
    content: &ContentPack,
    key: &str,
    value: &str,
    messages: &[String],
    ctx: EffectContext<'_>,
    lines: Option<&mut NarrativeLines>,
) {
    state.story_vars.set_unchecked(key, value);
    if let Some(lines) = lines {
        if ctx.dispatch_story_var_signals {
            lines.extend_lines(advance_objective_for_signal(state, content, key));
        }
        for msg_key in messages {
            push_message(lines, content, msg_key, &[]);
        }
    }
}

fn apply_remove_item(
    state: &mut WorldState,
    content: &ContentPack,
    item_id: &str,
    count: u32,
    message: &str,
    lines: Option<&mut NarrativeLines>,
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
            && state.remove_item(&matching_id)
        {
            removed = true;
        }
    }
    if removed {
        push_effect_message(content, message, lines);
    }
}

fn apply_consume_item(
    state: &mut WorldState,
    content: &ContentPack,
    item_id: &str,
    lines: Option<&mut NarrativeLines>,
) {
    let room_id = state.current_room_id.clone();
    if state.remove_item_from_storage(item_id, ItemStorageTarget::PlayerInventory, &room_id)
        && let Some(lines) = lines
        && let Some(line) = rendered_message_line(
            content,
            "item.consumed_use",
            &[("label", content.item_label(item_id))],
        )
    {
        lines.0.push(line);
    }
}

fn apply_acquire_item(
    state: &mut WorldState,
    content: &ContentPack,
    item_id: &str,
    from_actor_id: Option<&str>,
    lines: Option<&mut NarrativeLines>,
) {
    if let Some(actor_id) = from_actor_id {
        state.actor_remove_item(actor_id, item_id);
    }
    state.acquire_player_item(content, item_id);
    if let Some(lines) = lines {
        let label = content.item_label(item_id);
        let line = content
            .render_message(
                "item.acquired_inventory",
                &[("label", label), ("item", label)],
            )
            .unwrap_or_else(|| format!("You received the {label}."));
        push_rendered_key_text(lines, content, Some(state), "item.acquired_inventory", line);
        lines.extend_lines(advance_objective_for_signal(
            state,
            content,
            &format!("item_acquired:{item_id}"),
        ));
        lines.extend_lines(advance_objective_for_signal(
            state,
            content,
            "item_acquired",
        ));
    }
}

fn resolve_feature_id(state: &WorldState, feature: &str) -> (String, String) {
    feature
        .split_once('/')
        .map(|(room, feat)| (room.to_string(), feat.to_string()))
        .unwrap_or_else(|| (state.current_room_id.clone(), feature.to_string()))
}

fn apply_set_feature_state(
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

fn apply_set_feature_items(
    state: &mut WorldState,
    content: &ContentPack,
    feature: &str,
    items: &BTreeMap<String, u32>,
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

fn apply_run_hook(
    state: &mut WorldState,
    content: &ContentPack,
    hook_id: &str,
    lines: Option<&mut NarrativeLines>,
) -> Result<(), String> {
    let input = serde_json::json!({
        "event_id": hook_id,
        "actor_stats": state.combat.actor_stats,
    });
    match lines {
        Some(lines) => apply_narrating_world_hook_effects(state, content, hook_id, input, lines),
        None => apply_world_hook_effects(state, content, hook_id, input),
    }
}

fn apply_activate_stage(
    state: &mut WorldState,
    content: &ContentPack,
    stage_id: &str,
    mut lines: Option<&mut NarrativeLines>,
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

    if !stage.update_message.is_empty()
        && let Some(lines) = lines.as_deref_mut()
    {
        let msg = crate::engine::reducer::render_story_text(&stage.update_message, state);
        lines.narration(msg);
    }
    super::apply_world_effects(
        state,
        content,
        &stage.on_advance_effects,
        EffectContext::stage(),
        lines,
    );
}

fn apply_queue_sequence(
    state: &mut WorldState,
    content: &ContentPack,
    sequence_id: &str,
    immediate: bool,
    lines: Option<&mut NarrativeLines>,
) -> Result<(), String> {
    if content.sequence(sequence_id).is_none() {
        return Err(format!("unknown scripted sequence '{sequence_id}'"));
    }
    state.queue_scripted_sequence(sequence_id);
    if immediate {
        let drained = crate::engine::scripted::drain_scripted_sequences(content, state).0;
        if let Some(lines) = lines {
            lines.extend_lines(drained);
        }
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
    mut lines: Option<&mut NarrativeLines>,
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
        if newly_unlocked && let Some(lines) = lines.as_deref_mut() {
            let actor_name = state
                .actor_display_name(content, &reward.actor_id)
                .unwrap_or(&reward.actor_id);
            if let Some(speech) = content.render_message(&reward.message, &[])
                && !speech.trim().is_empty()
            {
                lines
                    .0
                    .push(NarrativeLine::speech(actor_name, None, speech));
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
            if let Some(lines) = lines.as_deref_mut() {
                lines.extend_lines(transfer_lines.0);
            }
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
            push_effect_message(content, all_survived_message, lines);
        }
    }
}
