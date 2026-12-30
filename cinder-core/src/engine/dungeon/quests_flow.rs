//! Commission acceptance and completion handlers (`AcceptQuest`, `CompleteQuest`).

use super::chronicle_facts::{WorldFactKind, WorldFactUpdate, WorldFactVisibility};
use super::quests::{
    GeneratedQuest, QuestObjective, QuestStatus, is_quest_ready_to_turn_in,
    posted_quests_deepest_first, quest_objective_summary, quest_reward_summary,
};
use crate::content::types::{ActorCapability, ContentPack};
use crate::engine::narrative::{NarrativeLine, NarrativeLines};
use crate::engine::state::{PendingActorReaction, WorldState};

/// Resolves [`WorldEffect::ReadQuestBoard`], rendering either a single posted
/// commission slip (when `quest_id` is given) or an empty-board notice.
pub(crate) fn read_quest_board(
    state: &WorldState,
    content: &ContentPack,
    quest_id: Option<&str>,
    lines: Option<&mut NarrativeLines>,
) {
    let Some(lines) = lines else {
        return;
    };
    if let Some(target_id) = quest_id
        && let Some(quest) = state
            .generated_world
            .quests
            .iter()
            .find(|q| q.id == target_id && q.status == QuestStatus::Posted)
    {
        let reward_text = quest_reward_summary(content, &quest.reward);
        let objective = quest_objective_summary(quest);
        let body = format!(
            "Floor {} · Patron: {}\n\n{}\n\nTask: {}\nReward: {}",
            quest.target_floor, quest.patron_name, quest.story, objective, reward_text
        );
        lines
            .0
            .push(NarrativeLine::note(Some(quest.title.clone()), body));
        return;
    }
    let posted = posted_quests_deepest_first(state);
    if posted.is_empty() {
        let fallback = content
            .render_message("quest.board_empty", &[])
            .unwrap_or_else(|| {
                "The Commission Board holds no unclaimed slips right now. Check back after delving deeper into the Labyrinth."
                    .to_string()
            });
        lines.0.push(NarrativeLine::note(
            Some("Guild Commission Board".to_string()),
            fallback,
        ));
        return;
    }
    let listing = posted
        .iter()
        .map(|q| {
            format!(
                "• {} (Floor {} · {})",
                q.title, q.target_floor, q.patron_name
            )
        })
        .collect::<Vec<_>>()
        .join("\n");
    lines.0.push(NarrativeLine::note(
        Some("Guild Commission Board".to_string()),
        format!(
            "{listing}\n\nSelect a commission on the board to read its full notice or accept it."
        ),
    ));
}

/// Resolves [`WorldEffect::AcceptQuest`]: activates a posted commission and
/// cues any `QuestRegistrar` NPC in the room to speak spontaneously about it.
pub(crate) fn accept_quest(
    state: &mut WorldState,
    content: &ContentPack,
    quest_id: &str,
    lines: Option<&mut NarrativeLines>,
) {
    let Some(quest_idx) = state
        .generated_world
        .quests
        .iter()
        .position(|q| q.id == quest_id && q.status == QuestStatus::Posted)
    else {
        return;
    };
    state.generated_world.quests[quest_idx].status = QuestStatus::Active;
    let quest = state.generated_world.quests[quest_idx].clone();
    let objective = quest_objective_summary(&quest);

    if let Some(lines) = lines {
        let floor_str = quest.target_floor.to_string();
        let vars = [
            ("title", quest.title.as_str()),
            ("patron", quest.patron_name.as_str()),
            ("floor", floor_str.as_str()),
        ];
        let text = content
            .render_message("quest.accepted", &vars)
            .unwrap_or_else(|| {
                format!(
                    "You pull \"{}\" from the Commission Board and tuck the parchment slip into your satchel.",
                    quest.title
                )
            });
        lines.narration(text);
    }

    let room_id = state.current_room_id.clone();
    if let Some((registrar_id, _)) = find_quest_registrar_in_room(content, state, &room_id) {
        let canonical_id = content.actor_memory_id(&registrar_id).to_string();
        state.generated_world.chronicle.record_personal_memory(
            &canonical_id,
            format!(
                "This adventurer took the Guild commission '{}' for {} (Floor {}).",
                quest.title, quest.patron_name, quest.target_floor
            ),
        );
        state.pending_actor_reactions.push(PendingActorReaction {
            actor_id: registrar_id,
            room_id,
            situation_note: format!(
                "The adventurer standing in front of you just pulled the commission \"{}\" (posted by {}, targeting Floor {}) off the Guild Commission Board. Context: {} Task: {} Speak spontaneously in 1 to 2 warm, practical sentences in your own voice, acknowledging that you have logged the commission for them and sharing a brief detail about the patron or what to look for.",
                quest.title, quest.patron_name, quest.target_floor, quest.story, objective
            ),
        });
    }
}

/// Resolves [`WorldEffect::CompleteQuest`]: consumes required items, grants
/// rewards, records lore, deeds, and rumors, and cues the registrar's thank-you.
pub(crate) fn complete_quest(
    state: &mut WorldState,
    content: &ContentPack,
    quest_id: &str,
    mut lines: Option<&mut NarrativeLines>,
) {
    let Some(quest_idx) = state
        .generated_world
        .quests
        .iter()
        .position(|q| q.id == quest_id && is_quest_ready_to_turn_in(state, q))
    else {
        return;
    };
    let quest = state.generated_world.quests[quest_idx].clone();
    consume_quest_items(state, &quest);
    state.generated_world.quests[quest_idx].status = QuestStatus::Completed;

    let player_id = content.settings.combat.player_actor_id.clone();
    let (currency_stat, currency_label) = content
        .settings
        .currency
        .as_ref()
        .map(|c| (c.stat_id.as_str(), c.label.as_str()))
        .unwrap_or(("gold", "Gold"));
    grant_quest_rewards(state, content, &player_id, currency_stat, &quest);
    record_quest_chronicle_effects(state, &quest);

    let room_id = state.current_room_id.clone();
    let registrar = find_quest_registrar_in_room(content, state, &room_id);
    let registrar_name = registrar
        .as_ref()
        .map(|(_, name)| name.clone())
        .unwrap_or_else(|| "The Guild".to_string());
    let reward_text = quest_reward_summary(content, &quest.reward);

    if let Some((registrar_id, _)) = registrar {
        let canonical_id = content.actor_memory_id(&registrar_id).to_string();
        state.generated_world.chronicle.record_personal_memory(
            &canonical_id,
            format!(
                "This adventurer completed the Guild commission '{}' for {}.",
                quest.title, quest.patron_name
            ),
        );
        state.pending_actor_reactions.push(PendingActorReaction {
            actor_id: registrar_id,
            room_id,
            situation_note: format!(
                "The adventurer standing before you just turned in the completed Guild commission \"{}\" for {} and received {}. Speak warmly in 1 to 2 sentences in your own voice, thanking them and noting how glad {} will be.",
                quest.title, quest.patron_name, reward_text, quest.patron_name
            ),
        });
    }

    if let Some(lines) = lines.as_deref_mut() {
        let gold_str = quest.reward.gold.to_string();
        let vars = [
            ("registrar", registrar_name.as_str()),
            ("title", quest.title.as_str()),
            ("patron", quest.patron_name.as_str()),
            ("reward", reward_text.as_str()),
            ("gold", gold_str.as_str()),
            ("currency", currency_label),
        ];
        let text = content
            .render_message("quest.completed", &vars)
            .unwrap_or_else(|| {
                format!(
                    "{registrar_name} stamps \"{}\" complete in the Guild ledger and hands over your reward: {reward_text}.",
                    quest.title
                )
            });
        lines.narration(text);
    }

    if quest.reward.xp > 0 {
        let mut fallback = NarrativeLines::default();
        let out = lines.unwrap_or(&mut fallback);
        crate::engine::reducer::combat::apply_actor_xp_award(
            state,
            content,
            &player_id,
            quest.reward.xp,
            &player_id,
            out,
        );
    }
}

fn consume_quest_items(state: &mut WorldState, quest: &GeneratedQuest) {
    match &quest.objective {
        QuestObjective::GatherItems {
            item_id,
            required_count,
            ..
        } => {
            for _ in 0..*required_count {
                state.remove_item(item_id);
            }
        }
        QuestObjective::RetrieveMemento { item_id, .. } => {
            state.remove_item(item_id);
        }
        QuestObjective::AvengeFoe { trophy_item_id, .. } => {
            state.remove_item(trophy_item_id);
        }
    }
}

fn grant_quest_rewards(
    state: &mut WorldState,
    content: &ContentPack,
    player_id: &str,
    currency_stat: &str,
    quest: &GeneratedQuest,
) {
    if quest.reward.gold > 0 && content.stats.actor.contains_key(currency_stat) {
        let _ = state.adjust_actor_stat(content, player_id, currency_stat, quest.reward.gold);
    }
    if let Some(reward_item_id) = quest.reward.reward_item_id.as_deref() {
        state.add_item(reward_item_id);
    }
}

fn record_quest_chronicle_effects(state: &mut WorldState, quest: &GeneratedQuest) {
    if let Some(lore) = &quest.lore {
        state.generated_world.chronicle.record_fact(
            quest.target_floor,
            WorldFactUpdate {
                id: lore.fact_id.clone(),
                topics: lore.topics.clone(),
                statement: lore.statement.clone(),
                kind: WorldFactKind::Culture,
                visibility: WorldFactVisibility::Public,
            },
        );
    }
    state.generated_world.chronicle.record_deed(format!(
        "Completed Guild commission '{}' for {} on Floor {}.",
        quest.title, quest.patron_name, quest.target_floor
    ));
    state.generated_world.chronicle.record_rumor(format!(
        "Word around the Guild is an adventurer completed '{}' for {} on Floor {}.",
        quest.title, quest.patron_name, quest.target_floor
    ));
}

fn find_quest_registrar_in_room(
    content: &ContentPack,
    state: &WorldState,
    room_id: &str,
) -> Option<(String, String)> {
    state
        .onstage_actors(content)
        .find(|actor| {
            actor.has_capability(ActorCapability::QuestRegistrar)
                && state.actor_is_in_room(content, &actor.id, room_id)
        })
        .map(|actor| (actor.id.clone(), actor.name.clone()))
}
