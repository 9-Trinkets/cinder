use super::{ArcBeat, ArcQuestType, warning::Warning};
use crate::engine::dungeon::quests::RescuedDelver;
use serde::Deserialize;

#[derive(Deserialize)]
pub(super) struct BeatDraft {
    title: String,
    objective: String,
    discovery: String,
    #[serde(flatten)]
    subject: Subject,
}

#[derive(Deserialize)]
#[serde(tag = "quest_type", rename_all = "snake_case")]
enum Subject {
    InvestigateSite {
        site_label: String,
    },
    RetrieveMemento {
        item_name: String,
    },
    AvengeFoe {
        quarry_name: String,
    },
    GatherFlora {
        plant_name: String,
    },
    DeliverParcel {
        recipient_name: String,
        warning: Option<Warning>,
    },
    ReviveDelver {
        delver_name: String,
        appearance: String,
        persona: String,
        profile_id: String,
        revival_speech: String,
    },
}

impl From<BeatDraft> for ArcBeat {
    fn from(draft: BeatDraft) -> Self {
        use ArcQuestType as Kind;
        use Subject::*;
        let (quest_type, target, warning, rescue) = match draft.subject {
            InvestigateSite { site_label } => (Kind::InvestigateSite, site_label, None, None),
            RetrieveMemento { item_name } => (Kind::RetrieveMemento, item_name, None, None),
            AvengeFoe { quarry_name } => (Kind::AvengeFoe, quarry_name, None, None),
            GatherFlora { plant_name } => (Kind::GatherFlora, plant_name, None, None),
            DeliverParcel {
                recipient_name,
                warning,
            } => (Kind::DeliverParcel, recipient_name, warning, None),
            ReviveDelver {
                delver_name,
                appearance,
                persona,
                profile_id,
                revival_speech,
            } => (
                Kind::ReviveDelver,
                delver_name,
                None,
                Some(RescuedDelver {
                    appearance,
                    persona,
                    profile_id,
                    revival_speech,
                }),
            ),
        };
        Self {
            quest_type,
            title: draft.title,
            objective: draft.objective,
            target,
            discovery: draft.discovery,
            warning,
            rescue,
            delivery_recipient_id: None,
        }
    }
}
