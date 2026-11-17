use crate::content::types::AdvanceEffect;
use crate::content::types::ContentPack;
use crate::engine::events::ObservationMode;
use crate::engine::interactions::{find_interaction, interaction_used_var};
use crate::engine::narrative::NarrativeLines;
use crate::engine::reducer::beat_advance::advance_objective_for_signal;
use crate::engine::reducer::beat_advance::apply_stage_effects;
use crate::engine::reducer::context::ReduceCtx;
use crate::engine::reducer::observation::{
    render_feature_items_line, render_room_observation, render_story_text,
};
use crate::engine::state::WorldState;

pub(crate) fn handle_current_room_observed(
    state: &mut WorldState,
    content: &ContentPack,
    room_id: &str,
    mode: ObservationMode,
    lines: &mut NarrativeLines,
    insert_at: Option<usize>,
) {
    if let Some(observation) = render_room_observation(content, state, room_id, mode.clone()) {
        if mode == ObservationMode::Summary
            && let Some(idx) = insert_at
            && idx <= lines.0.len()
        {
            lines.0.splice(idx..idx, observation.0);
        } else {
            lines.extend(observation.0);
        }
    } else {
        lines.error(content.presentation.error_text.room_missing.clone());
    }
}

pub(crate) fn handle_feature_observed(ctx: &mut ReduceCtx<'_>, room_id: &str, feature_id: &str) {
    let state = &mut *ctx.state;
    let content = ctx.content;
    let lines = &mut *ctx.lines;
    if let Some(feature) = content.feature(room_id, feature_id) {
        let mut text = content.feature_inspect_text(state, room_id, feature);
        if feature.attackable
            || !feature.shared_integrity_feature.is_empty()
            || feature.integrity.is_some()
        {
            let integrity = state.feature_integrity(content, room_id, feature_id);
            let label = if feature.label.to_lowercase().contains("gate") {
                "Gate Integrity"
            } else {
                "Integrity"
            };
            text = format!("{text} ({label}: {integrity}%)");
        }
        lines.narration(text);
        if let Some(consumables_line) =
            render_feature_items_line(content, state, room_id, feature_id)
        {
            lines.narration(consumables_line.trim_start().to_string());
        }
    } else {
        lines.narration(content.presentation.error_text.room_missing.clone());
    }
    lines.extend_lines(advance_objective_for_signal(
        state,
        content,
        &format!("feature_observed:{room_id}:{feature_id}"),
    ));
    lines.extend_lines(advance_objective_for_signal(
        state,
        content,
        &format!("feature_observed:{feature_id}"),
    ));
}

pub(crate) fn handle_actor_observed(ctx: &mut ReduceCtx<'_>, actor_id: &str) {
    let state = &mut *ctx.state;
    let content = ctx.content;
    let lines = &mut *ctx.lines;
    if let Some(actor) = content.actor(actor_id) {
        let inspect = if let Some(rename) = content
            .applied_transformation(state, actor_id)
            .and_then(|transformation| transformation.rename.as_ref())
            && let Some(transformed_inspect) = &rename.inspect_text
        {
            transformed_inspect.as_str()
        } else {
            actor.inspect_text.as_str()
        };
        lines.narration(render_story_text(inspect, state));
    } else {
        lines.narration(content.presentation.error_text.actor_unknown.clone());
    }
    lines.extend_lines(advance_objective_for_signal(
        state,
        content,
        &format!("actor_observed:{actor_id}"),
    ));
}

pub(crate) fn handle_actor_observed_room(
    ctx: &mut ReduceCtx<'_>,
    actor_id: &str,
    actor_name: &str,
    room_id: &str,
) {
    let state = &mut *ctx.state;
    let content = ctx.content;
    let lines = &mut *ctx.lines;
    if let Some(room) = content.room(room_id) {
        state.mark_actor_observed_room(actor_id, room_id);
        state.push_actor_observation_note(actor_id, room.inspect_text.clone());
        if state.current_room_id == room_id
            && let Some(line) = content.render_message(
                "observation.actor_inspects_room",
                &[
                    ("actor_name", actor_name),
                    ("room_title", room.title.as_str()),
                ],
            )
        {
            lines.narration(line);
        }
    } else {
        lines.narration(content.presentation.error_text.room_missing.clone());
    }
}

pub(crate) fn handle_actor_observed_feature(
    ctx: &mut ReduceCtx<'_>,
    actor_id: &str,
    actor_name: &str,
    room_id: &str,
    feature_id: &str,
) {
    let state = &mut *ctx.state;
    let content = ctx.content;
    let lines = &mut *ctx.lines;
    if let Some(feature) = content.feature(room_id, feature_id) {
        state.mark_actor_feature_seen(actor_id, room_id, feature_id);
        state.push_actor_observation_note(actor_id, feature.inspect_text.clone());
        if state.current_room_id == room_id
            && let Some(line) = content.render_message(
                "observation.actor_inspects_feature",
                &[
                    ("actor_name", actor_name),
                    ("feature_label", feature.label.as_str()),
                ],
            )
        {
            lines.narration(line);
        }
    } else {
        lines.narration(content.presentation.error_text.room_missing.clone());
    }
}

pub(crate) struct ActorObservationContext<'a> {
    pub(crate) actor_id: &'a str,
    pub(crate) actor_name: &'a str,
    pub(crate) target_actor_id: &'a str,
    pub(crate) target_actor_name: &'a str,
}

pub(crate) fn handle_actor_observed_actor(
    ctx: &mut ReduceCtx<'_>,
    room_id: &str,
    aoc: ActorObservationContext<'_>,
) {
    let state = &mut *ctx.state;
    let content = ctx.content;
    let lines = &mut *ctx.lines;
    let actor_id = aoc.actor_id;
    let actor_name = aoc.actor_name;
    let target_actor_id = aoc.target_actor_id;
    let target_actor_name = aoc.target_actor_name;
    if let Some(target_actor) = content.actor(target_actor_id) {
        state.mark_actor_studied_actor(actor_id, target_actor_id);
        state.push_actor_observation_note(actor_id, target_actor.inspect_text.clone());
        if state.current_room_id == room_id
            && let Some(line) = content.render_message(
                "observation.actor_studies_actor",
                &[
                    ("actor_name", actor_name),
                    ("target_actor_name", target_actor_name),
                ],
            )
        {
            lines.narration(line);
        }
    } else {
        lines.narration(content.presentation.error_text.actor_unknown.clone());
    }
}

pub(crate) fn handle_interaction_used(ctx: &mut ReduceCtx<'_>, owner: &str, interaction_id: &str) {
    let state = &mut *ctx.state;
    let content = ctx.content;
    let lines = &mut *ctx.lines;

    let (base_interaction_id, specific_item_id) =
        if let Some((base, item)) = interaction_id.split_once(':') {
            (base, Some(item))
        } else {
            (interaction_id, None)
        };

    let Some(found) = find_interaction(content, owner, base_interaction_id) else {
        return;
    };

    if base_interaction_id == "burn_all_husks" {
        burn_all_furnace_husks(ctx, owner, base_interaction_id);
        return;
    }

    let interaction = found.interaction;
    for msg in &interaction.lines {
        match msg {
            crate::content::types::PackMessage::Narration(text) => {
                lines.narration(render_story_text(text, state));
            }
            crate::content::types::PackMessage::Voiced {
                voice,
                text,
                speaker,
                target,
            } => {
                let rendered = render_story_text(text, state);
                match voice {
                    crate::content::types::PackMessageVoice::Speaker => {
                        let speaker_name = speaker
                            .as_deref()
                            .and_then(|id| content.actor(id))
                            .map(|a| a.name.as_str())
                            .or(speaker.as_deref())
                            .unwrap_or("Speaker");
                        let target_name = target
                            .as_deref()
                            .and_then(|id| content.actor(id))
                            .map(|a| a.name.clone())
                            .or_else(|| target.clone());
                        lines.speech(speaker_name, target_name, rendered);
                    }
                    crate::content::types::PackMessageVoice::System => {
                        lines.system(rendered);
                    }
                    crate::content::types::PackMessageVoice::Handler
                    | crate::content::types::PackMessageVoice::Narration => {
                        lines.narration(rendered);
                    }
                }
            }
        }
    }
    state
        .story_vars
        .set_unchecked(&interaction_used_var(owner, base_interaction_id), "true");
    // An effect that names no feature acts on the one that owns the interaction.
    let owner_feature = owner.strip_prefix("feature:");
    let effects: Vec<_> = interaction
        .effects
        .iter()
        .cloned()
        .map(|effect| match (effect, owner_feature) {
            (
                AdvanceEffect::RemoveItem {
                    item_id: _,
                    count,
                    message,
                },
                _,
            ) if specific_item_id.is_some() => AdvanceEffect::RemoveItem {
                item_id: specific_item_id.unwrap().to_string(),
                count,
                message,
            },
            (AdvanceEffect::SetFeatureState { feature, state }, Some(owner_feature))
                if feature.is_empty() =>
            {
                AdvanceEffect::SetFeatureState {
                    feature: owner_feature.to_string(),
                    state,
                }
            }
            (effect, _) => effect,
        })
        .collect();
    let mut effect_lines = Vec::new();
    apply_stage_effects(state, content, &effects, &mut effect_lines);
    lines.extend_lines(effect_lines);
    lines.extend_lines(advance_objective_for_signal(
        state,
        content,
        &format!(
            "interaction_done:{}:{base_interaction_id}",
            found.owner_id()
        ),
    ));
}

fn burn_all_furnace_husks(ctx: &mut ReduceCtx<'_>, owner: &str, base_interaction_id: &str) {
    let state = &mut *ctx.state;
    let content = ctx.content;
    let lines = &mut *ctx.lines;

    let mut husks_to_burn: Vec<(String, u32)> = Vec::new();
    let mut total_xp: u32 = 0;
    let mut has_morning_husk = false;

    for (item_id, count) in &state.inventory.player_inventory {
        if *count == 0 {
            continue;
        }
        if let Some(item) = content.item(item_id) {
            let is_husk = item.tags.iter().any(|t| {
                t == "husk"
                    || t == "slime_mite_husk"
                    || t == "slime_stalker_husk"
                    || t == "burnable"
            }) || item.id.starts_with("husk")
                || item.id.contains("husk")
                || item.label.to_ascii_lowercase().contains("husk");

            if is_husk {
                let xp_per_unit = if item
                    .tags
                    .iter()
                    .any(|t| t == "slime_stalker_husk" || t == "slime_stalker")
                    || item.id.contains("stalker")
                {
                    100
                } else if item.tags.iter().any(|t| t == "frost_crawler_husk")
                    || item.id.contains("crawler")
                {
                    100
                } else if item.tags.iter().any(|t| t == "chitin_burrower_husk")
                    || item.id.contains("burrower")
                {
                    150
                } else if item.tags.iter().any(|t| t == "spore_hulk_husk")
                    || item.id.contains("hulk")
                {
                    200
                } else if item.tags.iter().any(|t| t == "thorn_strider_husk")
                    || item.id.contains("strider")
                {
                    150
                } else if item_id == "slime_mite_husk"
                    && state.story_vars.get("mission_0_completed") != Some(&"true".to_string())
                {
                    has_morning_husk = true;
                    25
                } else {
                    50
                };

                husks_to_burn.push((item_id.clone(), *count));
                total_xp += xp_per_unit * *count;
            }
        }
    }

    let total_count: u32 = husks_to_burn.iter().map(|(_, c)| *c).sum();
    if total_count == 0 {
        lines.narration("You do not have any husks to feed into the furnace.");
        return;
    }

    for (item_id, count) in &husks_to_burn {
        for _ in 0..*count {
            state.remove_item(item_id);
        }
    }

    if has_morning_husk {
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

    state.story_vars.set_unchecked(
        "interaction_used:reclamation_furnace:burn_mite_husk",
        "true",
    );
    state
        .story_vars
        .set_unchecked(&interaction_used_var(owner, base_interaction_id), "true");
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

    let player_id = content.settings.combat.player_actor_id.clone();
    crate::engine::reducer::combat::apply_actor_xp_award(
        state, content, &player_id, total_xp, &player_id, lines,
    );

    lines.narration(format!(
        "You heave all {total_count} frozen husks into the roaring furnace hopper. Flames flare bright orange as the biomass incinerates with a loud hiss, sending a surge of pleasant warmth through the gatehouse vents."
    ));
    let speaker_name = content
        .actor("loudspeaker_klaxon")
        .map(|a| a.name.as_str())
        .unwrap_or("Loudspeaker Klaxon");
    lines.speech(
        speaker_name,
        None,
        format!(
            "+{total_xp} Star Points! The Solar Dawn thanks you for keeping the wall clean and operational."
        ),
    );
}
