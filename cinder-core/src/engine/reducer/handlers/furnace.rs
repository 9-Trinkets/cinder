//! Batch incineration and biomass reclamation mechanics for furnaces and recyclers.

use crate::content::types::{ContentPack, ItemDefinition};
use crate::engine::narrative::NarrativeLines;
use crate::engine::reducer::beat_advance::advance_objective_for_signal;
use crate::engine::reducer::context::ReduceCtx;
use crate::engine::state::WorldState;

pub(crate) fn burn_all_furnace_husks(
    ctx: &mut ReduceCtx<'_>,
    owner: &str,
    base_interaction_id: &str,
) {
    let state = &mut *ctx.state;
    let content = ctx.content;
    let lines = &mut *ctx.lines;

    let (husks_to_burn, total_xp, has_morning_husk) = collect_carried_husks_to_burn(state, content);
    let total_count: u32 = husks_to_burn.iter().map(|(_, c)| *c).sum();
    if total_count == 0 {
        let no_husks = content
            .render_message("soma.furnace.no_husks", &[])
            .unwrap_or_else(|| "You do not have any husks to feed into the furnace.".to_string());
        lines.narration(no_husks);
        return;
    }

    for (item_id, count) in &husks_to_burn {
        for _ in 0..*count {
            state.remove_item(item_id);
        }
    }

    if has_morning_husk {
        advance_morning_husk_chore(state, content, lines);
    }

    record_furnace_signals(state, content, owner, base_interaction_id, lines);

    let player_id = content.settings.combat.player_actor_id.clone();
    crate::engine::reducer::combat::apply_actor_xp_award(
        state, content, &player_id, total_xp, &player_id, lines,
    );

    narrate_furnace_burn_all(content, lines, total_count, total_xp);
}

fn collect_carried_husks_to_burn(
    state: &WorldState,
    content: &ContentPack,
) -> (Vec<(String, u32)>, u32, bool) {
    let mut husks_to_burn = Vec::new();
    let mut total_xp = 0;
    let mut has_morning_husk = false;

    for (item_id, count) in &state.inventory.player_inventory {
        if *count == 0 {
            continue;
        }
        let Some(item) = content.item(item_id) else {
            continue;
        };
        if !is_burnable_husk(item) {
            continue;
        }

        let xp_per_unit = calculate_item_recycle_xp(state, item, &mut has_morning_husk);
        husks_to_burn.push((item_id.clone(), *count));
        total_xp += xp_per_unit * *count;
    }

    (husks_to_burn, total_xp, has_morning_husk)
}

fn is_burnable_husk(item: &ItemDefinition) -> bool {
    item.recycle_xp.is_some()
        || item.tags.iter().any(|t| {
            t == "husk"
                || t == "slime_mite_husk"
                || t == "slime_stalker_husk"
                || t == "burnable"
                || t == "bio_waste"
        })
        || item.id.starts_with("husk")
        || item.id.contains("husk")
        || item.label.to_ascii_lowercase().contains("husk")
}

fn calculate_item_recycle_xp(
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
    item.recycle_xp.unwrap_or_else(|| match_archetype_xp(item))
}

fn match_archetype_xp(item: &ItemDefinition) -> u32 {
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

fn record_furnace_signals(
    state: &mut WorldState,
    content: &ContentPack,
    owner: &str,
    base_interaction_id: &str,
    lines: &mut NarrativeLines,
) {
    state.story_vars.set_unchecked(
        "interaction_used:reclamation_furnace:burn_mite_husk",
        "true",
    );
    let owner_key = format!("interaction_used:{owner}:{base_interaction_id}");
    state.story_vars.set_unchecked(&owner_key, "true");
    lines.extend_lines(advance_objective_for_signal(
        state,
        content,
        "interaction_done:reclamation_furnace:burn_mite_husk",
    ));
    lines.extend_lines(advance_objective_for_signal(
        state,
        content,
        "interaction_done:reclamation_furnace:burn_all_husks",
    ));
}

fn narrate_furnace_burn_all(
    content: &ContentPack,
    lines: &mut NarrativeLines,
    total_count: u32,
    total_xp: u32,
) {
    let burn_msg = content
        .render_message(
            "soma.furnace.burn_all",
            &[("count", &total_count.to_string())],
        )
        .unwrap_or_else(|| {
            format!(
                "You heave all {total_count} frozen husks into the roaring furnace hopper. Flames flare bright orange as the biomass incinerates with a loud hiss, sending a surge of pleasant warmth through the gatehouse vents."
            )
        });
    lines.narration(burn_msg);

    let speaker_name = content
        .actor("loudspeaker_klaxon")
        .map(|a| a.name.as_str())
        .unwrap_or("Loudspeaker Klaxon");
    let klaxon_msg = content
        .render_message("soma.furnace.klaxon_xp", &[("xp", &total_xp.to_string())])
        .unwrap_or_else(|| {
            format!(
                "+{total_xp} Star Points! The Solar Dawn thanks you for keeping the wall clean and operational."
            )
        });
    lines.speech(speaker_name, None, klaxon_msg);
}
