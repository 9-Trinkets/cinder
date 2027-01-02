//! Quest acceptance, site investigation, and completion.

use super::chronicle::{ChronicleDelta, StoryArcUpdate};
use super::chronicle_facts::{WorldFactKind, WorldFactUpdate, WorldFactVisibility};
use super::quests::{
    GeneratedQuest, QuestObjective, QuestStatus, is_quest_ready_to_turn_in, quest_reward_summary,
};
use super::quests_delivery::{actor_accepts_delivery, destination_label};
use crate::content::types::{ActorCapability, ContentPack};
use crate::engine::gameplay_events::GameplayEventKind;
use crate::engine::narrative::{NarrativeLine, NarrativeLines};
use crate::engine::state::{PendingActorReaction, WorldState};

/// Resolves [`WorldEffect::AcceptQuest`]: activates a posted commission
/// immediately (and hands over the sealed parcel for `DeliverParcel`).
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
    state.emit_gameplay_event(GameplayEventKind::QuestAssigned {
        quest_id: quest.id.clone(),
        quest_type: super::quests::quest_kind_str(&quest),
        automatic: false,
    });

    let parcel_label = match &quest.objective {
        QuestObjective::DeliverParcel {
            parcel_item_id,
            parcel_label,
            ..
        } => {
            state.add_item(parcel_item_id);
            Some(parcel_label.clone())
        }
        _ => None,
    };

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
        if let Some(label) = parcel_label {
            lines.narration(format!(
                "You collect the {label} left at the Guild desk and stow it safely in your pack."
            ));
        }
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
    }
}

/// Resolves [`WorldEffect::StudyQuestSite`]: records an examined lore site and
/// displays its clue in literary prose.
pub(crate) fn study_quest_site(
    state: &mut WorldState,
    content: &ContentPack,
    quest_id: &str,
    site_id: &str,
    lines: Option<&mut NarrativeLines>,
) {
    let Some(quest) = state
        .generated_world
        .quests
        .iter_mut()
        .find(|q| q.id == quest_id)
    else {
        return;
    };
    let QuestObjective::InvestigateSite {
        sites,
        studied_site_ids,
    } = &mut quest.objective
    else {
        return;
    };
    let Some(site) = sites.iter().find(|s| s.id == site_id).cloned() else {
        return;
    };
    if !studied_site_ids.iter().any(|id| id == site_id) {
        studied_site_ids.push(site_id.to_string());
    }
    let done = studied_site_ids.len();
    let total = sites.len().max(1);
    if let Some(lines) = lines {
        lines
            .0
            .push(NarrativeLine::note(Some(site.label), site.clue));
        let narration = if done >= total {
            content
                .render_message("quest.sites_complete", &[])
                .unwrap_or_else(|| {
                    "You sketch the final details into your field notes as the full picture comes into focus."
                        .to_string()
                })
        } else if total.saturating_sub(done) == 1 {
            content
                .render_message("quest.site_studied_one_left", &[])
                .unwrap_or_else(|| {
                    "You sketch the markings into your field notes; one more site on this floor still awaits your eye."
                        .to_string()
                })
        } else {
            content
                .render_message("quest.site_studied", &[])
                .unwrap_or_else(|| {
                    "You sketch the markings into your field notes, sensing more traces waiting deeper in these chambers."
                        .to_string()
                })
        };
        lines.narration(narration);
    }
}

/// Automatically completes any active non-delivery quest whose objective is
/// now satisfied (no Guild Hall turn-in required).
pub(crate) fn auto_complete_satisfied_quests(
    state: &mut WorldState,
    content: &ContentPack,
    lines: &mut NarrativeLines,
) {
    let ready_ids: Vec<String> = state
        .generated_world
        .quests
        .iter()
        .filter(|q| {
            !matches!(q.objective, QuestObjective::DeliverParcel { .. })
                && is_quest_ready_to_turn_in(state, q)
        })
        .map(|q| q.id.clone())
        .collect();
    for quest_id in ready_ids {
        complete_quest(state, content, &quest_id, Some(lines));
    }
}

/// Resolves [`WorldEffect::CompleteQuest`] (or automatic completion): consumes
/// required items, grants rewards, records lore, deeds, and rumors, and cues
/// the floor recipient NPC's line on `DeliverParcel`.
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
    let room_id = state.current_room_id.clone();
    let mut turn_in_actor = None;
    if let QuestObjective::DeliverParcel { parcel_label, .. } = &quest.objective {
        let Some(actor) = state.onstage_actors(content).find(|actor| {
            actor_accepts_delivery(&quest.objective, actor)
                && state.actor_is_in_room(content, &actor.id, &room_id)
        }) else {
            return;
        };
        if let Some(lines) = lines.as_deref_mut() {
            lines.narration(format!(
                "You hand over the {parcel_label} to {}.",
                actor.name
            ));
        }
        turn_in_actor = Some((actor.id.clone(), actor.name.clone()));
    }
    consume_quest_items(state, &quest);
    state.generated_world.quests[quest_idx].status = QuestStatus::Completed;
    state.emit_gameplay_event(GameplayEventKind::QuestCompleted {
        quest_id: quest.id.clone(),
        quest_type: super::quests::quest_kind_str(&quest),
    });

    let player_id = content.settings.combat.player_actor_id.clone();
    let (currency_stat, currency_label) = content
        .settings
        .currency
        .as_ref()
        .map(|c| (c.stat_id.as_str(), c.label.as_str()))
        .unwrap_or(("gold", "Gold"));
    grant_quest_rewards(state, content, &player_id, currency_stat, &quest);
    let finale_resolution =
        super::quests_finale::play_quest_finale(state, content, &quest, lines.as_deref_mut());
    record_quest_chronicle_effects(state, &quest, finale_resolution.as_deref());

    let npc_name = turn_in_actor
        .as_ref()
        .map(|(_, name)| name.clone())
        .unwrap_or_else(|| "The Guild".to_string());
    let reward_text = quest_reward_summary(content, &quest.reward);

    if let Some((actor_id, _)) = turn_in_actor {
        queue_turn_in_memory_and_reaction(
            state,
            content,
            &actor_id,
            &room_id,
            &quest,
            &reward_text,
        );
    }

    if let Some(lines) = lines.as_deref_mut() {
        narrate_quest_completion(
            content,
            &quest,
            &npc_name,
            &reward_text,
            currency_label,
            lines,
        );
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

fn queue_turn_in_memory_and_reaction(
    state: &mut WorldState,
    content: &ContentPack,
    actor_id: &str,
    room_id: &str,
    quest: &GeneratedQuest,
    reward_text: &str,
) {
    let QuestObjective::DeliverParcel {
        recipient_name,
        parcel_label,
        delivery_note,
        destination,
        ..
    } = &quest.objective
    else {
        return;
    };
    let canonical_id = content.actor_memory_id(actor_id).to_string();
    let destination = destination_label(destination.as_ref());
    let mut delivery = format!(
        "The adventurer carried {parcel_label} up from {recipient_name} on Floor {} and delivered it to you at {destination}.",
        quest.target_floor
    );
    let mut reaction_instruction = "Thank them for bringing it back safely.";
    if !delivery_note.trim().is_empty() {
        delivery.push_str(&format!(" Note from the sender: {}", delivery_note.trim()));
    }
    if let Some(lore) = quest
        .lore
        .as_ref()
        .map(|l| l.statement.trim())
        .filter(|s| !s.is_empty())
    {
        delivery.push_str(&format!(" What this reveals: {lore}"));
        reaction_instruction = "React specifically to what this dispatch reveals without claiming it has already resolved dangers below.";
    }
    state
        .generated_world
        .chronicle
        .record_personal_memory(&canonical_id, delivery.clone());
    state.pending_actor_reactions.push(PendingActorReaction {
        actor_id: actor_id.to_string(),
        room_id: room_id.to_string(),
        situation_note: format!(
            "{delivery} You just handed them {reward_text} for their trouble. {reaction_instruction} Speak in 1 to 2 sentences in your own voice."
        ),
    });
}

fn narrate_quest_completion(
    content: &ContentPack,
    quest: &GeneratedQuest,
    npc_name: &str,
    reward_text: &str,
    currency_label: &str,
    lines: &mut NarrativeLines,
) {
    let gold_str = quest.reward.gold.to_string();
    let vars = [
        ("registrar", npc_name),
        ("title", quest.title.as_str()),
        ("patron", quest.patron_name.as_str()),
        ("reward", reward_text),
        ("gold", gold_str.as_str()),
        ("currency", currency_label),
    ];
    let text = content
        .render_message("quest.auto_completed", &vars)
        .unwrap_or_else(|| format!("{}\n\nReward issued: {reward_text}", quest.title));
    let header = content
        .render_message("quest.completion_note_header", &[])
        .unwrap_or_else(|| "Quest Completed".to_string());
    lines.0.push(NarrativeLine::note(Some(header), text));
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
        QuestObjective::RetrieveMemento {
            item_id,
            equipment_template: None,
            ..
        } => {
            state.remove_item(item_id);
        }
        QuestObjective::AvengeFoe { trophy_item_id, .. } => {
            state.remove_item(trophy_item_id);
        }
        QuestObjective::DeliverParcel { parcel_item_id, .. } => {
            state.remove_item(parcel_item_id);
        }
        QuestObjective::InvestigateSite { .. }
        | QuestObjective::RetrieveMemento { .. }
        | QuestObjective::ReviveDelver { .. } => {}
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

fn record_quest_chronicle_effects(
    state: &mut WorldState,
    quest: &GeneratedQuest,
    finale_resolution: Option<&str>,
) {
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
    if let Some(arc_id) = quest.arc_id.as_deref() {
        record_quest_arc_update(state, quest, arc_id, finale_resolution);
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

fn record_quest_arc_update(
    state: &mut WorldState,
    quest: &GeneratedQuest,
    arc_id: &str,
    finale_resolution: Option<&str>,
) {
    let clue = quest
        .lore
        .as_ref()
        .map(|l| l.statement.clone())
        .unwrap_or_else(|| {
            format!(
                "Completed '{}' on Floor {}.",
                quest.title, quest.target_floor
            )
        });
    let resolves = finale_resolution.is_some()
        || matches!(quest.arc_stage.as_deref(), Some("climax" | "resolved"));
    let stage = if resolves {
        "resolved"
    } else {
        match quest.arc_stage.as_deref() {
            Some("foreshadowed") => "foreshadowed",
            Some("investigated") => "investigated",
            Some("escalated") => "escalated",
            _ => match quest.chain_step.unwrap_or(1) {
                1 => "investigated",
                2 => "escalated",
                _ => "climax",
            },
        }
    };
    let mut involved_actors = Vec::new();
    if !quest.patron_name.trim().is_empty() && quest.patron_name != "The Guild" {
        involved_actors.push(quest.patron_name.clone());
    }
    match &quest.objective {
        QuestObjective::DeliverParcel { recipient_name, .. }
            if !recipient_name.trim().is_empty() =>
        {
            involved_actors.push(recipient_name.clone());
        }
        QuestObjective::ReviveDelver { actor_name, .. } if !actor_name.trim().is_empty() => {
            involved_actors.push(actor_name.clone());
        }
        _ => {}
    }
    state.generated_world.chronicle.apply_delta(
        quest.target_floor,
        &ChronicleDelta {
            arc_updates: vec![StoryArcUpdate {
                id: arc_id.to_string(),
                title: quest
                    .arc_title
                    .clone()
                    .unwrap_or_else(|| quest.title.clone()),
                premise: quest.story.clone(),
                stage: Some(stage.to_string()),
                tension: None,
                involved_actors,
                new_clue: Some(clue.clone()),
                resolution: resolves.then(|| finale_resolution.map(str::to_string).unwrap_or(clue)),
            }],
            ..ChronicleDelta::default()
        },
    );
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
