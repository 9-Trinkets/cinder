use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

pub mod choice_options;
pub mod choices;
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(transparent)]
/// First observed milestones per source and stable opportunity ID in this save.
pub struct OpportunityLedger(BTreeMap<String, BTreeMap<String, Opportunity>>);

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Opportunity {
    pub source: String,
    pub id: String,
    pub category: String,
    pub label: String,
    pub presented_turn: Option<u32>,
    pub selection: Option<RecordedMilestone>,
    pub outcome: Option<RecordedMilestone>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct RecordedMilestone {
    pub code: String,
    pub turn: u32,
}

pub enum Milestone<'a> {
    Presented,
    Selected(&'a str),
    Outcome(&'a str),
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(transparent)]
pub struct UsageLedger(BTreeMap<String, UsageCount>);

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct UsageCount {
    pub label: String,
    pub uses: u32,
}

impl UsageLedger {
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    pub fn records(&self) -> impl Iterator<Item = (&str, &UsageCount)> {
        self.0.iter().map(|(id, usage)| (id.as_str(), usage))
    }

    pub fn record(&mut self, id: &str, label: &str) {
        let entry = self.0.entry(id.into()).or_insert_with(|| UsageCount {
            label: label.into(),
            uses: 0,
        });
        entry.uses = entry.uses.saturating_add(1);
    }
}

impl OpportunityLedger {
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    pub fn records(&self) -> impl Iterator<Item = &Opportunity> {
        self.0.values().flat_map(|source| source.values())
    }

    pub fn record(
        &mut self,
        source: &str,
        id: &str,
        category: &str,
        label: &str,
        milestone: Milestone<'_>,
        turn: u32,
    ) -> bool {
        let entry = self
            .0
            .entry(source.into())
            .or_default()
            .entry(id.into())
            .or_insert_with(|| Opportunity {
                source: source.into(),
                id: id.into(),
                category: category.into(),
                label: label.into(),
                presented_turn: None,
                selection: None,
                outcome: None,
            });
        match milestone {
            Milestone::Presented if entry.presented_turn.is_none() => {
                entry.presented_turn = Some(turn)
            }
            Milestone::Selected(code) if entry.selection.is_none() => {
                entry.selection = Some(RecordedMilestone {
                    code: code.into(),
                    turn,
                });
            }
            Milestone::Outcome(code) if entry.outcome.is_none() => {
                entry.outcome = Some(RecordedMilestone {
                    code: code.into(),
                    turn,
                });
            }
            _ => return false,
        }
        true
    }
}
