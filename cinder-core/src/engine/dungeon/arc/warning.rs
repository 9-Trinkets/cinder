use super::super::quest_storyteller::SurfaceResidentBrief;
use super::super::quests::GeneratedCommissionSpec;
use super::validation::validate_text;
use super::{ActiveArc, ArcBeat, ArcQuestType};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub(super) struct Warning {
    label: String,
    message: String,
}

impl ActiveArc {
    pub(crate) fn delivered_warning_context(&self, quest_id: &str) -> Option<String> {
        let index = self.quest_ids.iter().position(|id| id == quest_id)?;
        let beat = self.plan.beats.get(index)?;
        let warning = beat.warning.as_ref()?;
        Some(format!(
            " The dispatch warned: {} What you could confirm: {}",
            warning.message.trim(),
            beat.discovery.trim(),
        ))
    }
}

impl ArcBeat {
    pub(super) fn warning_brief(&self) -> Option<String> {
        let warning = self.warning.as_ref()?;
        Some(format!(
            "Planned warning (first commission slot): deliver {} to the surface resident {}. \
             The warning says: {}. Choose a dungeon sender only. Do not replace the warning or recipient, \
             reveal the result before delivery, or link another commission to this one.",
            warning.label, self.target, warning.message,
        ))
    }

    pub(super) fn validate_warning(&self) -> Result<(), String> {
        let Some(warning) = &self.warning else {
            return Ok(());
        };
        if self.quest_type != ArcQuestType::DeliverParcel {
            return Err("warning is only valid for deliver_parcel".into());
        }
        validate_text("warning.label", &warning.label, 100)?;
        validate_text("warning.message", &warning.message, 350)
    }

    pub(super) fn bind_delivery_recipient(
        &mut self,
        residents: &[SurfaceResidentBrief],
    ) -> Result<(), &'static str> {
        self.delivery_recipient_id = None;
        if self.quest_type == ArcQuestType::DeliverParcel {
            self.delivery_recipient_id = Some(
                self.find_delivery_recipient(residents)
                    .ok_or("delivery target must match a listed surface resident")?
                    .actor_id
                    .clone(),
            );
        }
        Ok(())
    }

    fn find_delivery_recipient<'a>(
        &self,
        residents: &'a [SurfaceResidentBrief],
    ) -> Option<&'a SurfaceResidentBrief> {
        let target = self.target.trim().to_lowercase();
        residents
            .iter()
            .find(|resident| resident.name.trim().to_lowercase() == target)
    }

    pub(super) fn apply_delivery_route(
        &self,
        spec: &mut GeneratedCommissionSpec,
        residents: &[SurfaceResidentBrief],
    ) {
        spec.delivery_destination_actor_id = self
            .delivery_recipient_id
            .clone()
            .or_else(|| {
                self.find_delivery_recipient(residents)
                    .map(|resident| resident.actor_id.clone())
            })
            .unwrap_or_default();
        spec.delivery_note.clear();
        spec.target_label.clear();
        if let Some(warning) = &self.warning {
            spec.parcel_label = warning.label.clone();
            spec.parcel_description = warning.message.clone();
            spec.location_label.clear();
        }
    }
}
