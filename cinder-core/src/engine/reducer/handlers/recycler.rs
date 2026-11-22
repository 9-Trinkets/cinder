//! Batch recycling and reclamation mechanics for incinerators, scrap heaps, and recyclers.

use crate::content::types::{ContentPack, FeatureRecyclerDefinition, ItemDefinition};
use crate::engine::conditions::{ConditionContext, all_hold};
use crate::engine::narrative::NarrativeLines;
use crate::engine::reducer::beat_advance::advance_objective_for_signal;
use crate::engine::reducer::context::ReduceCtx;
use crate::engine::state::WorldState;

pub(crate) fn handle_batch_recycling(
    ctx: &mut ReduceCtx<'_>,
    owner: &str,
    base_interaction_id: &str,
) {
    let state = &mut *ctx.state;
    let content = ctx.content;
    let lines = &mut *ctx.lines;

    let raw_feature = owner.strip_prefix("feature:").unwrap_or(owner);
    let (target_room, feature_id) = if let Some((r, f)) = raw_feature.split_once('/') {
        (r, f)
    } else {
        (state.current_room_id.as_str(), raw_feature)
    };
    let feature = content.feature(target_room, feature_id);
    let recycler = feature.and_then(|f| f.recycler.as_ref());

    let (items_to_recycle, total_xp) = collect_carried_recyclables(state, content, recycler);
    let total_count: u32 = items_to_recycle.iter().map(|(_, c)| *c).sum();
    if total_count == 0 {
        let no_items_msg = recycler
            .and_then(|r| r.empty_narration_key.as_deref())
            .and_then(|k| content.render_message(k, &[]))
            .or_else(|| content.render_message("recycler.empty", &[]))
            .unwrap_or_else(|| "You do not have any recyclable items.".to_string());
        lines.narration(no_items_msg);
        return;
    }

    for (item_id, count) in &items_to_recycle {
        for _ in 0..*count {
            state.remove_item(item_id);
        }
    }

    record_recycler_signals(
        state,
        content,
        owner,
        feature_id,
        base_interaction_id,
        recycler,
        lines,
    );

    let player_id = content.settings.combat.player_actor_id.clone();
    crate::engine::reducer::combat::apply_actor_xp_award(
        state, content, &player_id, total_xp, &player_id, lines,
    );

    narrate_batch_recycling(content, recycler, lines, total_count, total_xp);
}

fn collect_carried_recyclables(
    state: &WorldState,
    content: &ContentPack,
    recycler: Option<&FeatureRecyclerDefinition>,
) -> (Vec<(String, u32)>, u32) {
    let accepted_tags = recycler.map(|r| r.accepted_tags.as_slice()).unwrap_or(&[]);
    let mut items_to_recycle = Vec::new();
    let mut total_xp = 0;

    for (item_id, count) in &state.inventory.player_inventory {
        if *count == 0 {
            continue;
        }
        let Some(item) = content.item(item_id) else {
            continue;
        };
        if !is_recyclable_item(item, accepted_tags) {
            continue;
        }

        let xp_per_unit = calculate_recycle_xp(state, content, item);
        items_to_recycle.push((item_id.clone(), *count));
        total_xp += xp_per_unit * *count;
    }

    (items_to_recycle, total_xp)
}

fn is_recyclable_item(item: &ItemDefinition, accepted_tags: &[String]) -> bool {
    item.recycle_xp.is_some()
        || !item.conditional_recycle_xp.is_empty()
        || item
            .tags
            .iter()
            .any(|t| accepted_tags.iter().any(|at| at == t))
}

fn calculate_recycle_xp(state: &WorldState, content: &ContentPack, item: &ItemDefinition) -> u32 {
    let ctx = ConditionContext::new(content, state, &state.current_room_id);
    for override_entry in &item.conditional_recycle_xp {
        if all_hold(&override_entry.when, &ctx) {
            return override_entry.xp;
        }
    }
    item.recycle_xp.unwrap_or(0)
}

fn record_recycler_signals(
    state: &mut WorldState,
    content: &ContentPack,
    owner: &str,
    feature_id: &str,
    base_interaction_id: &str,
    recycler: Option<&FeatureRecyclerDefinition>,
    lines: &mut NarrativeLines,
) {
    let owner_key = format!("interaction_used:{owner}:{base_interaction_id}");
    state.story_vars.set_unchecked(&owner_key, "true");
    lines.extend_lines(advance_objective_for_signal(
        state,
        content,
        &format!("interaction_done:{feature_id}:{base_interaction_id}"),
    ));

    if let Some(recycler) = recycler {
        for signal in &recycler.completion_signals {
            if let Some(stripped) = signal.strip_prefix("interaction_done:") {
                state
                    .story_vars
                    .set_unchecked(&format!("interaction_used:{stripped}"), "true");
            }
            lines.extend_lines(advance_objective_for_signal(state, content, signal));
        }
    }
}

fn narrate_batch_recycling(
    content: &ContentPack,
    recycler: Option<&FeatureRecyclerDefinition>,
    lines: &mut NarrativeLines,
    total_count: u32,
    total_xp: u32,
) {
    let narration_msg = recycler
        .and_then(|r| r.batch_narration_key.as_deref())
        .and_then(|key| content.render_message(key, &[("count", &total_count.to_string())]))
        .unwrap_or_else(|| format!("You recycle {total_count} items in the facility."));
    lines.narration(narration_msg);

    if let Some(recycler) = recycler {
        if let Some(speech_key) = &recycler.reward_speech_key {
            let speaker_id = recycler.reward_speaker.as_deref().unwrap_or("speaker");
            let speaker_name = content
                .actor(speaker_id)
                .map(|a| a.name.as_str())
                .unwrap_or(speaker_id);
            let speech_msg = content
                .render_message(speech_key, &[("xp", &total_xp.to_string())])
                .unwrap_or_else(|| format!("+{total_xp} XP!"));
            lines.speech(speaker_name, None, speech_msg);
        }
    }
}
