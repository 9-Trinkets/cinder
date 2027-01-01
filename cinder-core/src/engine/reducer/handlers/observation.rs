use crate::content::types::ContentPack;
use crate::content::types::WorldEffect;
use crate::engine::dungeon::quests::QuestStatus;
use crate::engine::effects::apply_stage_effects;
use crate::engine::events::ObservationMode;
use crate::engine::interactions::{RoomInteraction, find_interaction, interaction_used_var};
use crate::engine::narrative::NarrativeLines;
use crate::engine::opportunities::{Milestone, choice_options, choices::Decision};
use crate::engine::reducer::beat_advance::advance_objective_for_signal;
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
        let inspect = content.feature_inspect_text(state, room_id, feature);
        let mut text = render_story_text(&inspect, state);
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
    if let Some(actor) = state.actor(content, actor_id).cloned() {
        let inspect = if let Some(rename) = content
            .applied_transformation(state, actor_id)
            .and_then(|transformation| transformation.rename.as_ref())
            && let Some(transformed_inspect) = &rename.inspect_text
        {
            transformed_inspect.as_str()
        } else {
            actor.inspect_text.as_str()
        };
        let mut text = render_story_text(inspect, state);
        if let Some(title) = actor
            .title
            .as_deref()
            .map(str::trim)
            .filter(|title| !title.is_empty())
        {
            let title_lower = title.to_ascii_lowercase();
            if !text.to_ascii_lowercase().contains(&title_lower) {
                let actor_name = crate::engine::reducer::command_effects::actor_display_name(
                    state, content, actor_id,
                );
                let intro = format!("{actor_name}, {title}.");
                text = append_sentence(intro, text);
            }
        }
        if let Some(gear_line) = format_actor_equipment_line(content, state, actor_id) {
            text = append_sentence(text, gear_line);
        }
        if actor.attackable
            || actor.has_capability(crate::content::types::ActorCapability::DungeonDelver)
        {
            let health_stat = &content.settings.combat.health_stat_id;
            let hp = state.effective_actor_stat(content, actor_id, health_stat);
            let max_hp = state.effective_actor_stat_maximum(content, actor_id, health_stat);
            if max_hp > 0 {
                let condition =
                    crate::engine::combat_prose::describe_health_condition(content, hp, max_hp);
                let actor_name = crate::engine::reducer::command_effects::actor_display_name(
                    state, content, actor_id,
                );
                let status = content
                    .render_message(
                        "observation.actor_condition",
                        &[
                            ("actor", actor_name.as_str()),
                            ("condition", condition.as_str()),
                        ],
                    )
                    .unwrap_or_else(|| format!("{actor_name} {condition}."));
                text = append_sentence(text, status);
            }
        }
        lines.narration(text);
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

    let Some(found) = find_interaction(content, state, owner, base_interaction_id) else {
        return;
    };

    let owner_feature = owner.strip_prefix("feature:");
    let raw_feature = owner_feature.unwrap_or(owner);
    let (target_room, feature_id) = if let Some((r, f)) = raw_feature.split_once('/') {
        (r, f)
    } else {
        (state.current_room_id.as_str(), raw_feature)
    };
    let is_batch_recycle = base_interaction_id == "recycle_all"
        || content
            .feature(target_room, feature_id)
            .and_then(|f| f.recycler.as_ref())
            .map(|r| r.batch_interaction_id == base_interaction_id)
            .unwrap_or(false);

    if is_batch_recycle {
        super::recycler::handle_batch_recycling(ctx, owner, base_interaction_id);
        return;
    }

    let interaction = &found.interaction;
    let inviting = is_pending_recruitment(state, content, &found);
    if found.is_actor()
        && let Some(actor) = state.actor(content, found.owner_id())
    {
        let pause_ticks = content
            .movement_rules_for_actor(actor)
            .engagement_pause_ticks;
        state.engage_actor(
            found.owner_id(),
            pause_ticks.saturating_mul(content.settings.tick_minutes_per_turn.max(1)),
        );
    }
    for msg in &interaction.lines {
        let rendered = render_story_text(msg.text(), state);
        super::feedback::push_pack_message(lines, content, Some(state), msg, rendered);
    }
    state
        .story_vars
        .set_unchecked(&interaction_used_var(owner, base_interaction_id), "true");
    // An effect that names no feature acts on the one that owns the interaction.
    let effects: Vec<_> = interaction
        .effects
        .iter()
        .cloned()
        .map(|effect| match (effect, owner_feature) {
            (
                WorldEffect::RemoveItem {
                    item_id: _,
                    count,
                    message,
                },
                _,
            ) if specific_item_id.is_some() => WorldEffect::RemoveItem {
                item_id: specific_item_id.unwrap().to_string(),
                count,
                message,
            },
            (WorldEffect::SetFeatureState { feature, state }, Some(owner_feature))
                if feature.is_empty() =>
            {
                WorldEffect::SetFeatureState {
                    feature: owner_feature.to_string(),
                    state,
                }
            }
            (effect, _) => effect,
        })
        .collect();
    apply_interaction_effects(state, content, &effects, lines);
    record_recruitment(state, content, &found, inviting);
    lines.extend_lines(advance_objective_for_signal(
        state,
        content,
        &format!(
            "interaction_done:{}:{base_interaction_id}",
            found.owner_id()
        ),
    ));
}

fn is_pending_recruitment(
    state: &WorldState,
    content: &ContentPack,
    found: &RoomInteraction<'_>,
) -> bool {
    found.is_actor()
        && matches!(found.interaction, std::borrow::Cow::Owned(_))
        && found.interaction.id == crate::engine::dungeon::RECRUIT_INTERACTION_ID
        && !state.is_party_member(content, found.owner_id())
}

fn record_recruitment(
    state: &mut WorldState,
    content: &ContentPack,
    found: &RoomInteraction<'_>,
    inviting: bool,
) {
    if !inviting || !state.is_party_member(content, found.owner_id()) {
        return;
    }
    if let Some(actor) = state.actor(content, found.owner_id()).cloned() {
        state
            .choices
            .choose(choice_options::recruit(content, &actor), Decision::Once);
    }
    for milestone in [
        Milestone::Selected("invited"),
        Milestone::Outcome("recruited"),
    ] {
        state.opportunities.record(
            "party_recruitment",
            found.owner_id(),
            "companion",
            found.owner_label(),
            milestone,
            state.clock.turn_number,
        );
    }
}

fn apply_interaction_effects(
    state: &mut WorldState,
    content: &ContentPack,
    effects: &[WorldEffect],
    lines: &mut NarrativeLines,
) {
    let pending: Vec<_> = effects
        .iter()
        .filter_map(|effect| match effect {
            WorldEffect::AcceptQuest { quest_id } => Some(quest_id),
            _ => None,
        })
        .filter(|id| {
            state
                .generated_world
                .quests
                .iter()
                .any(|q| &q.id == *id && q.status == QuestStatus::Posted)
        })
        .collect();
    apply_stage_effects(state, content, effects, lines);
    for id in pending {
        if let Some(quest) = state
            .generated_world
            .quests
            .iter()
            .find(|q| &q.id == id && q.status != QuestStatus::Posted)
        {
            state
                .choices
                .choose(choice_options::quest(quest), Decision::Once);
        }
    }
}

fn append_sentence(base: String, addition: String) -> String {
    if base.trim().is_empty() {
        addition
    } else if addition.trim().is_empty() {
        base
    } else {
        format!("{base} {addition}")
    }
}

fn format_actor_equipment_line(
    content: &ContentPack,
    state: &WorldState,
    actor_id: &str,
) -> Option<String> {
    let equipment = state.actor_equipment(actor_id);
    if equipment.is_empty() {
        return None;
    }
    let labels: Vec<String> = equipment
        .values()
        .map(|item_id| content.item_label(item_id).to_string())
        .collect();
    if labels.is_empty() {
        return None;
    }
    let joined = match labels.as_slice() {
        [single] => single.clone(),
        [first, second] => format!("{first} and {second}"),
        many => {
            let (last, rest) = many.split_last()?;
            format!("{}, and {last}", rest.join(", "))
        }
    };
    Some(
        content
            .render_message("observation.actor_equipment", &[("items", joined.as_str())])
            .unwrap_or_else(|| format!("Equipped with {joined}.")),
    )
}
