use super::{ArcBeat, ArcQuestType, warning::Warning};
use crate::engine::dungeon::quests::RescuedDelver;
use serde::Deserialize;

pub(super) const JSON_LAYOUT: &str = r#"JSON layout (metavariables indicate values to write, not literal text):
{
  "title": "<arc title>",
  "central_question": "<arc question>",
  "lore_ids": ["<eligible lore ID>"],
  "story": {
    "shape": "<one available story shape key>",
    "qi":    {"action": "<action>", "change": "<change>", "next": "<next>"},
    "cheng": {"action": "<action>", "change": "<change>", "next": "<next>"},
    "zhuan": {"action": "<action>", "change": "<change>", "next": "<next>"},
    "he":    {"action": "<action>", "change": "<change>", "next": "<deeper lead>"}
  },
  "beats": [<quest objects in order>],
  "finale": <one finale object>
}
Every quest object contains {"quest_type":"<one key below>","title":"...","briefing":"...","objective":"...","discovery":"..."} plus the matching fields below at the SAME nesting level:
investigate_site -> {"site_label":"..."}
retrieve_memento -> {"item_name":"..."}
avenge_foe -> {"quarry_name":"..."}
gather_flora -> {"plant_name":"..."}
deliver_parcel -> {"recipient_name":"..."} (the Carry the Warning finale also needs "warning":{"label":"...","message":"..."} on that quest object)
revive_delver -> {"delver_name":"...","appearance":"...","background":"...","persona":"...","profile_id":"...","recruitment_line":"...","revival_speech":"..."}
Do not wrap these fields in a separate object. Do not omit them or rename keys, even when writing localized prose."#;

#[derive(Deserialize)]
pub(super) struct BeatDraft {
    title: String,
    briefing: String,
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
        background: String,
        persona: String,
        profile_id: String,
        recruitment_line: String,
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
                background,
                persona,
                profile_id,
                recruitment_line,
                revival_speech,
            } => (
                Kind::ReviveDelver,
                delver_name,
                None,
                Some(RescuedDelver {
                    appearance,
                    background,
                    persona,
                    profile_id,
                    recruitment_line,
                    revival_speech,
                }),
            ),
        };
        Self {
            quest_type,
            title: draft.title,
            briefing: Some(draft.briefing),
            objective: draft.objective,
            target,
            discovery: draft.discovery,
            warning,
            rescue,
            delivery_recipient_id: None,
        }
    }
}
