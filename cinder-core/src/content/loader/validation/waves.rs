use super::{ContentValidator, Diagnostics};
use crate::content::types::ContentPack;

pub(super) struct WavesValidator;

impl ContentValidator for WavesValidator {
    fn validate(&self, pack: &ContentPack, diagnostics: &mut Diagnostics) {
        for controller in pack.waves.controllers() {
            if controller.id.trim().is_empty() {
                diagnostics.push("waves.json declares a wave controller with an empty id");
            }

            for wave in &controller.waves {
                if wave.id.trim().is_empty() {
                    diagnostics.push(format!(
                        "wave controller '{}' declares a wave with an empty id",
                        controller.id
                    ));
                }

                for schedule in &wave.spawns {
                    if pack.actor(&schedule.template_id).is_none() {
                        diagnostics.push(format!(
                            "wave controller '{}' wave '{}' spawns unknown actor template '{}'",
                            controller.id, wave.id, schedule.template_id
                        ));
                    }
                    if pack.room(&schedule.room_id).is_none() {
                        diagnostics.push(format!(
                            "wave controller '{}' wave '{}' spawns into unknown room '{}'",
                            controller.id, wave.id, schedule.room_id
                        ));
                    }
                }
            }
        }
    }
}
