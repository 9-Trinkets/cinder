use super::quests::{GatherSource, GeneratedQuest, QuestObjective, QuestStatus};
use crate::content::types::ContentPack;
use crate::engine::opportunities::{Milestone, OpportunityLedger};
use crate::engine::state::{GamePhase, WorldState};

pub(super) fn record_commission(
    ledger: &mut OpportunityLedger,
    quest: &GeneratedQuest,
    milestone: Milestone<'_>,
    turn: u32,
) -> bool {
    let category = match quest.objective {
        QuestObjective::GatherItems {
            source: GatherSource::Flora { .. },
            ..
        } => "gather_flora",
        QuestObjective::GatherItems { .. } => "gather_monster_drop",
        QuestObjective::RetrieveMemento { .. } => "retrieve_memento",
        QuestObjective::AvengeFoe { .. } => "avenge_foe",
        QuestObjective::InvestigateSite { .. } => "investigate_site",
        QuestObjective::DeliverParcel { .. } => "deliver_parcel",
    };
    ledger.record(
        "dungeon_commission",
        &quest.id,
        category,
        &quest.title,
        milestone,
        turn,
    )
}

pub fn record_journal_presentation(
    state: &mut WorldState,
    content: &ContentPack,
    quest_ids: &std::collections::BTreeSet<&str>,
) -> bool {
    if state.phase != GamePhase::Active
        || !content
            .visible_sidebar_sections(state)
            .iter()
            .any(|id| id == "quests")
    {
        return false;
    }
    let mut recorded = false;
    for quest in &state.generated_world.quests {
        if quest.status == QuestStatus::Active && quest_ids.contains(quest.id.as_str()) {
            recorded |= record_commission(
                &mut state.opportunities,
                quest,
                Milestone::Presented,
                state.clock.turn_number,
            );
        }
    }
    recorded
}
