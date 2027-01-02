//! Dynamic board, registrar, and delivery recipient interactions for quests.

use super::quests::{
    GeneratedQuest, QuestObjective, QuestStatus, is_quest_ready_to_turn_in,
    quest_objective_summary, quest_progress_text, quest_reward_summary,
};
use crate::content::types::{
    ActorCapability, ActorDefinition, ContentPack, Interaction, PackMessage, RoomFeatureDefinition,
    WorldEffect,
};
use crate::engine::narrative::{NarrativeLine, NarrativeLineKind, NarrativeLines};
use crate::engine::state::WorldState;

const READ_BOARD_INTERACTION_ID: &str = "read_commission_board";
const READ_QUEST_PREFIX: &str = "read_quest_";
const ACCEPT_QUEST_PREFIX: &str = "accept_quest_";
const COLLECT_QUEST_PREFIX: &str = "collect_quest_";
const DELIVER_QUEST_PREFIX: &str = "deliver_quest_";

fn posted_quests_deepest_first(state: &WorldState) -> Vec<&GeneratedQuest> {
    let mut posted: Vec<&GeneratedQuest> = state
        .generated_world
        .quests
        .iter()
        .filter(|q| q.status == QuestStatus::Posted)
        .collect();
    posted.sort_by(|a, b| b.target_floor.cmp(&a.target_floor));
    posted
}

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
        let arc_banner = quest
            .arc_title
            .as_deref()
            .map(|arc| match quest.chain_step {
                Some(step) => format!("Story Arc: {arc} (Part {step})\n"),
                None => format!("Story Arc: {arc}\n"),
            })
            .unwrap_or_default();
        let body = format!(
            "{arc_banner}Floor {} · Patron: {}\n\n{}\n\nTask: {}\nReward: {}",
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

/// Dynamic interactions exposed by any feature marked `quest_board: true`.
pub(crate) fn dynamic_quest_board_interactions(
    state: &WorldState,
    feature: &RoomFeatureDefinition,
) -> Vec<Interaction> {
    if !feature.quest_board {
        return Vec::new();
    }
    let posted = posted_quests_deepest_first(state);
    if posted.is_empty() {
        return vec![Interaction {
            id: READ_BOARD_INTERACTION_ID.to_string(),
            label: "Check Commission Board".to_string(),
            aliases: vec![
                "read board".to_string(),
                "check board".to_string(),
                "commissions".to_string(),
            ],
            when: Vec::new(),
            lines: Vec::new(),
            effects: vec![WorldEffect::ReadQuestBoard { quest_id: None }],
            repeatable: true,
        }];
    }
    let mut interactions = Vec::with_capacity(posted.len() * 2);
    for quest in posted {
        let lower = quest.title.to_ascii_lowercase();
        interactions.push(Interaction {
            id: format!("{READ_QUEST_PREFIX}{}", quest.id),
            label: format!("Read · {}", quest.title),
            aliases: vec![format!("read {lower}")],
            when: Vec::new(),
            lines: Vec::new(),
            effects: vec![WorldEffect::ReadQuestBoard {
                quest_id: Some(quest.id.clone()),
            }],
            repeatable: true,
        });
        interactions.push(Interaction {
            id: format!("{ACCEPT_QUEST_PREFIX}{}", quest.id),
            label: format!("Accept · {}", quest.title),
            aliases: vec![format!("accept {lower}"), lower],
            when: Vec::new(),
            lines: Vec::new(),
            effects: vec![WorldEffect::AcceptQuest {
                quest_id: quest.id.clone(),
            }],
            repeatable: true,
        });
    }
    interactions
}

/// Dynamic hand-over interactions offered by the delivery recipient.
pub(crate) fn dynamic_quest_registrar_interactions(
    state: &WorldState,
    actor: &ActorDefinition,
) -> Vec<Interaction> {
    state
        .generated_world
        .quests
        .iter()
        .filter(|quest| {
            super::quests_delivery::actor_accepts_delivery(&quest.objective, actor)
                && is_quest_ready_to_turn_in(state, quest)
        })
        .map(|quest| {
            let lower = quest.title.to_ascii_lowercase();
            Interaction {
                id: format!("{DELIVER_QUEST_PREFIX}{}", quest.id),
                label: format!("Deliver · {}", quest.title),
                aliases: vec![
                    format!("deliver {lower}"),
                    format!("turn in {lower}"),
                    "deliver".to_string(),
                ],
                when: Vec::new(),
                lines: Vec::new(),
                effects: vec![WorldEffect::CompleteQuest {
                    quest_id: quest.id.clone(),
                }],
                repeatable: true,
            }
        })
        .collect()
}

/// Dynamic parcel pick-up interactions exposed by a dungeon NPC who holds an
/// uncollected `DeliverParcel` item bound for the Guild Hall.
pub(crate) fn dynamic_quest_delivery_interactions(
    state: &WorldState,
    actor: &ActorDefinition,
) -> Vec<Interaction> {
    state
        .generated_world
        .quests
        .iter()
        .filter_map(|quest| {
            if quest.status != QuestStatus::Active || !is_delivery_recipient(quest, actor) {
                return None;
            }
            let QuestObjective::DeliverParcel {
                parcel_item_id,
                parcel_label,
                delivery_note,
                destination,
                ..
            } = &quest.objective
            else {
                return None;
            };
            if state.has_item(parcel_item_id) {
                return None;
            }
            let lower_parcel = parcel_label.to_ascii_lowercase();
            let mut lines = Vec::new();
            if !delivery_note.trim().is_empty() {
                lines.push(PackMessage::styled(
                    NarrativeLineKind::Narration,
                    delivery_note.trim(),
                ));
            }
            lines.push(PackMessage::styled(
                NarrativeLineKind::Narration,
                format!(
                    "You collect the {parcel_label} from {} and stow it safely in your pack for delivery to {}.",
                    actor.name, super::quests_delivery::destination_label(destination.as_ref())
                ),
            ));
            Some(Interaction {
                id: format!("{COLLECT_QUEST_PREFIX}{}", quest.id),
                label: format!("Collect · {parcel_label}"),
                aliases: vec![
                    format!("collect {lower_parcel}"),
                    "collect parcel".to_string(),
                    "pick up".to_string(),
                ],
                when: Vec::new(),
                lines,
                effects: vec![WorldEffect::AcquireItem {
                    item_id: parcel_item_id.clone(),
                    from_actor_id: None,
                }],
                repeatable: false,
            })
        })
        .collect()
}

pub(crate) fn is_delivery_recipient(quest: &GeneratedQuest, actor: &ActorDefinition) -> bool {
    let QuestObjective::DeliverParcel {
        recipient_actor_id,
        recipient_name,
        ..
    } = &quest.objective
    else {
        return false;
    };
    if let Some(expected_id) = recipient_actor_id.as_deref() {
        return actor.id == expected_id;
    }
    !recipient_name.trim().is_empty() && actor.name.eq_ignore_ascii_case(recipient_name.trim())
}

/// Builds grounded dialogue notes about Guild commissions for surface NPCs:
/// - `QuestRegistrar` NPCs know posted board slips, this adventurer's active
///   logged contracts (with live progress), and recently completed commissions.
/// - `PublicRumorListener` NPCs know publicly posted board slips and anonymous
///   recently completed Guild commissions (preserving epistemic privacy).
fn own_patron_quest_note(state: &WorldState, actor_id: &str) -> Option<String> {
    let own_open: Vec<String> = state
        .generated_world
        .quests
        .iter()
        .filter(|q| {
            q.patron_actor_id.as_deref() == Some(actor_id)
                && matches!(q.status, QuestStatus::Posted | QuestStatus::Active)
        })
        .take(3)
        .map(|q| format!("\"{}\" (Floor {}): {}", q.title, q.target_floor, q.story))
        .collect();
    (!own_open.is_empty()).then(|| {
        format!(
            "Guild commissions YOU personally posted on the board (you do not know who accepted them unless told): {}.",
            own_open.join("; ")
        )
    })
}

fn involved_story_thread_note(state: &WorldState, actor: &ActorDefinition) -> Option<String> {
    let threads: Vec<String> = state
        .generated_world
        .chronicle
        .arcs
        .iter()
        .filter(|arc| {
            !arc.is_resolved()
                && arc
                    .involved_actors
                    .iter()
                    .any(|name| name.eq_ignore_ascii_case(actor.name.trim()))
        })
        .take(2)
        .map(|arc| {
            let detail = if arc.tension.trim().is_empty() {
                arc.premise.as_str()
            } else {
                arc.tension.trim()
            };
            format!("{} ({}): {detail}", arc.title, arc.stage)
        })
        .collect();
    (!threads.is_empty()).then(|| {
        format!(
            "Ongoing Labyrinth threads you are personally involved in: {}.",
            threads.join("; ")
        )
    })
}

pub(crate) fn quest_grounding_notes_for_actor(
    state: &WorldState,
    actor: &ActorDefinition,
) -> Vec<String> {
    let mut notes: Vec<String> = own_patron_quest_note(state, &actor.id)
        .into_iter()
        .chain(involved_story_thread_note(state, actor))
        .collect();
    if state.generated_world.quests.is_empty() {
        return notes;
    }
    let is_registrar = actor.has_capability(ActorCapability::QuestRegistrar);
    let is_listener = actor.has_capability(ActorCapability::PublicRumorListener);
    if !is_registrar && !is_listener {
        return notes;
    }
    let posted_limit = if is_registrar { 4 } else { 3 };
    let posted: Vec<String> = posted_quests_deepest_first(state)
        .into_iter()
        .take(posted_limit)
        .map(|q| {
            let arc = q
                .arc_title
                .as_deref()
                .map(|a| format!(", arc: {a}"))
                .unwrap_or_default();
            format!(
                "\"{}\" (Floor {}, Patron: {}{arc})",
                q.title, q.target_floor, q.patron_name
            )
        })
        .collect();
    if !posted.is_empty() {
        notes.push(format!(
            "Currently posted on the Guild Commission Board: {}.",
            posted.join("; ")
        ));
    }

    if is_registrar {
        let active: Vec<String> = state
            .generated_world
            .quests
            .iter()
            .filter(|q| q.status == QuestStatus::Active)
            .take(4)
            .map(|q| {
                let progress = quest_progress_text(state, q);
                let ready = if !matches!(q.objective, QuestObjective::DeliverParcel { .. })
                    && is_quest_ready_to_turn_in(state, q)
                {
                    " — ready to turn in"
                } else {
                    ""
                };
                format!(
                    "\"{}\" (Floor {}, Patron: {}, {progress}{ready})",
                    q.title, q.target_floor, q.patron_name
                )
            })
            .collect();
        if !active.is_empty() {
            notes.push(format!(
                "Guild commissions currently logged to the adventurer before you: {}.",
                active.join("; ")
            ));
        }
    }

    let completed_limit = if is_registrar { 3 } else { 2 };
    let completed: Vec<String> = state
        .generated_world
        .quests
        .iter()
        .rev()
        .filter(|q| q.status == QuestStatus::Completed)
        .take(completed_limit)
        .map(|q| {
            let lore = q
                .lore
                .as_ref()
                .map(|l| format!(" — {}", l.statement))
                .unwrap_or_default();
            format!(
                "\"{}\" for {} (Floor {}){lore}",
                q.title, q.patron_name, q.target_floor
            )
        })
        .collect();
    if !completed.is_empty() {
        let prefix = if is_registrar {
            "Recently completed Guild commissions on your ledger"
        } else {
            "Recent public Guild commission news (you do not automatically know which adventurer completed them unless told)"
        };
        notes.push(format!("{prefix}: {}.", completed.join("; ")));
    }

    notes
}
