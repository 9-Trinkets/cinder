use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(transparent)]
pub struct ChoiceLedger(BTreeMap<String, BTreeMap<String, ChoiceCounts>>);

#[derive(Clone, Debug, Serialize, Deserialize)]
struct ChoiceCounts {
    group_id: String,
    label: String,
    offered: u32,
    chosen: u32,
    matched: u32,
    last_offer: Option<u32>,
    matched_last_offer: bool,
}

pub struct ChoiceOption<'a> {
    pub kind: &'static str,
    pub instance_id: &'a str,
    pub group_id: &'a str,
    pub label: &'a str,
}

/// A persistent option, or a repeatable option offered once per player turn.
#[derive(Clone, Copy)]
pub enum Decision {
    Once,
    Turn(u32),
}

impl Decision {
    fn key(self) -> u32 {
        match self {
            Self::Once => 0,
            Self::Turn(turn) => turn,
        }
    }
}

impl ChoiceLedger {
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    pub fn offer(&mut self, option: ChoiceOption<'_>, decision: Decision) -> bool {
        let row = self.row(option);
        let key = decision.key();
        if row.last_offer.is_some_and(|last| last >= key) {
            return false;
        }
        row.last_offer = Some(key);
        row.matched_last_offer = false;
        row.offered = row.offered.saturating_add(1);
        true
    }

    pub fn choose(&mut self, option: ChoiceOption<'_>, decision: Decision) {
        let row = self.row(option);
        if matches!(decision, Decision::Once) && row.chosen > 0 {
            return;
        }
        row.chosen = row.chosen.saturating_add(1);
        if row.last_offer == Some(decision.key()) && !row.matched_last_offer {
            row.matched = row.matched.saturating_add(1);
            row.matched_last_offer = true;
        }
    }

    fn row(&mut self, option: ChoiceOption<'_>) -> &mut ChoiceCounts {
        self.0
            .entry(option.kind.into())
            .or_default()
            .entry(option.instance_id.into())
            .or_insert_with(|| ChoiceCounts {
                group_id: option.group_id.into(),
                label: option.label.into(),
                offered: 0,
                chosen: 0,
                matched: 0,
                last_offer: None,
                matched_last_offer: false,
            })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn skill() -> ChoiceOption<'static> {
        ChoiceOption {
            kind: "skill",
            instance_id: "mend",
            group_id: "mend",
            label: "Mend",
        }
    }

    #[test]
    fn repeatable_selection_only_matches_an_offer_once_and_on_the_same_turn() {
        let mut ledger = ChoiceLedger::default();
        assert!(ledger.offer(skill(), Decision::Turn(4)));
        assert!(!ledger.offer(skill(), Decision::Turn(4)));
        ledger.choose(skill(), Decision::Turn(4));
        ledger.choose(skill(), Decision::Turn(4));
        ledger.choose(skill(), Decision::Turn(5));
        assert!(ledger.offer(skill(), Decision::Turn(6)));
        assert!(!ledger.offer(skill(), Decision::Turn(5)));
        let row = &ledger.0["skill"]["mend"];
        assert_eq!((row.offered, row.chosen, row.matched), (2, 3, 1));
    }
}
