//! Batch recycling and reclamation mechanics for incinerators, scrap heaps, and recyclers.

use crate::content::types::{ContentPack, FeatureRecyclerDefinition, ItemDefinition};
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

    let feature_id = owner.strip_prefix("feature:").unwrap_or(owner);
    let feature = content.feature(&state.current_room_id, feature_id);
    let recycler = feature.and_then(|f| f.recycler.as_ref());

    let (items_to_recycle, total_xp, has_morning_husk) =
        collect_carried_recyclables(state, content, recycler);
    let total_count: u32 = items_to_recycle.iter().map(|(_, c)| *c).sum();
    if total_count == 0 {
        let no_items_msg = content
            .render_message("soma.furnace.no_husks", &[])
            .unwrap_or_else(|| "You do not have any recyclable items.".to_string());
        lines.narration(no_items_msg);
        return;
    }

    for (item_id, count) in &items_to_recycle {
        for _ in 0..*count {
            state.remove_item(item_id);
        }
    }

    if has_morning_husk {
        advance_morning_husk_chore(state, content, lines);
    }

    record_recycler_signals(
        state,
        content,
        owner,
        feature_id,
        base_interaction_id,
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
) -> (Vec<(String, u32)>, u32, bool) {
    let accepted_tags = recycler.map(|r| r.accepted_tags.as_slice()).unwrap_or(&[]);
    let mut items_to_recycle = Vec::new();
    let mut total_xp = 0;
    let mut has_morning_husk = false;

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

        let xp_per_unit = calculate_recycle_xp(state, item, &mut has_morning_husk);
        items_to_recycle.push((item_id.clone(), *count));
        total_xp += xp_per_unit * *count;
    }

    (items_to_recycle, total_xp, has_morning_husk)
}

fn is_recyclable_item(item: &ItemDefinition, accepted_tags: &[String]) -> bool {
    item.recycle_xp.is_some()
        || item.tags.iter().any(|t| {
            accepted_tags.iter().any(|at| at == t)
                || t == "husk"
                || t == "burnable"
                || t == "bio_waste"
        })
        || item.id.starts_with("husk")
        || item.id.contains("husk")
        || item.label.to_ascii_lowercase().contains("husk")
}

fn calculate_recycle_xp(
    state: &WorldState,
    item: &ItemDefinition,
    has_morning_husk: &mut bool,
) -> u32 {
    if item.id == "slime_mite_husk"
        && state.story_vars.get("mission_0_completed") != Some(&"true".to_string())
    {
        *has_morning_husk = true;
        return 25;
    }
    item.recycle_xp.unwrap_or_else(|| match_fallback_xp(item))
}

fn match_fallback_xp(item: &ItemDefinition) -> u32 {
    if item.tags.iter().any(|t| t == "spore_hulk_husk") || item.id.contains("hulk") {
        200
    } else if item
        .tags
        .iter()
        .any(|t| t == "chitin_burrower_husk" || t == "thorn_strider_husk")
        || item.id.contains("burrower")
        || item.id.contains("strider")
    {
        150
    } else if item
        .tags
        .iter()
        .any(|t| t == "slime_stalker_husk" || t == "frost_crawler_husk")
        || item.id.contains("stalker")
        || item.id.contains("crawler")
    {
        100
    } else {
        50
    }
}

fn advance_morning_husk_chore(
    state: &mut WorldState,
    content: &ContentPack,
    lines: &mut NarrativeLines,
) {
    state
        .story_vars
        .set_unchecked("mission_0_first_husk_burned", "true");
    state
        .story_vars
        .set_unchecked("mission_0_completed", "true");
    lines.extend_lines(advance_objective_for_signal(
        state,
        content,
        "interaction_done:reclamation_furnace:burn_morning_mite_husk_1",
    ));
    lines.extend_lines(advance_objective_for_signal(
        state,
        content,
        "interaction_done:reclamation_furnace:burn_morning_mite_husk_2",
    ));
}

fn record_recycler_signals(
    state: &mut WorldState,
    content: &ContentPack,
    owner: &str,
    feature_id: &str,
    base_interaction_id: &str,
    lines: &mut NarrativeLines,
) {
    state.story_vars.set_unchecked(
        &format!("interaction_used:{feature_id}:burn_mite_husk"),
        "true",
    );
    let owner_key = format!("interaction_used:{owner}:{base_interaction_id}");
    state.story_vars.set_unchecked(&owner_key, "true");
    lines.extend_lines(advance_objective_for_signal(
        state,
        content,
        &format!("interaction_done:{feature_id}:burn_mite_husk"),
    ));
    lines.extend_lines(advance_objective_for_signal(
        state,
        content,
        &format!("interaction_done:{feature_id}:{base_interaction_id}"),
    ));
}

fn narrate_batch_recycling(
    content: &ContentPack,
    recycler: Option<&FeatureRecyclerDefinition>,
    lines: &mut NarrativeLines,
    total_count: u32,
    total_xp: u32,
) {
    let narration_key = recycler
        .and_then(|r| r.batch_narration_key.as_deref())
        .unwrap_or("soma.furnace.burn_all");

    let burn_msg = content
        .render_message(narration_key, &[("count", &total_count.to_string())])
        .unwrap_or_else(|| format!("You recycle {total_count} items in the facility."));
    lines.narration(burn_msg);

    let speaker_id = recycler
        .and_then(|r| r.reward_speaker.as_deref())
        .unwrap_or("loudspeaker_klaxon");
    let speaker_name = content
        .actor(speaker_id)
        .map(|a| a.name.as_str())
        .unwrap_or(speaker_id);

    let speech_key = recycler
        .and_then(|r| r.reward_speech_key.as_deref())
        .unwrap_or("soma.furnace.klaxon_xp");

    let klaxon_msg = content
        .render_message(speech_key, &[("xp", &total_xp.to_string())])
        .unwrap_or_else(|| format!("+{total_xp} Star Points!"));
    lines.speech(speaker_name, None, klaxon_msg);
}
