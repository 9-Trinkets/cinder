use super::CampaignRequest;
use crate::content::types::ContentPack;
use crate::engine::dialogue::DialogueGenerator;
use crate::engine::dungeon::arc::ArcPlanningRequest;
use crate::engine::generation::structured::{self, DraftError, ProviderRetry};
use crate::engine::generation::{Failure, Operation, observe};
use crate::engine::state::WorldState;

const STAGE: &str = "campaign_designer";

pub(crate) fn initialize(
    content: &ContentPack,
    state: &mut WorldState,
    designer: &dyn DialogueGenerator,
    seed: u64,
) -> Result<(), String> {
    let Some(config) = content
        .settings
        .dungeon
        .as_ref()
        .filter(|config| config.generates_campaign())
    else {
        return Ok(());
    };
    let request = CampaignRequest::new(content, seed, config.campaign_template.clone());
    let charter = observe(
        Operation::Campaign,
        || {
            structured::generate(
                1,
                ProviderRetry::Never,
                |feedback| designer.generate_campaign(&request, feedback),
                |charter| {
                    charter.validate(content).map_err(DraftError::Validation)?;
                    Ok(charter)
                },
            )
        },
        |result| {
            result.as_ref().err().map(|error| match &error.cause {
                DraftError::Provider(detail) => Failure::provider(detail, STAGE),
                DraftError::InvalidResponse(_) => {
                    Failure::new("invalid_response", "campaign.invalid_draft", STAGE)
                }
                DraftError::Validation(detail) => validation_failure(detail),
            })
        },
    )
    .map_err(|error| {
        eprintln!("[cinder] Campaign Designer failed: {error}");
        "campaign generation failed".to_string()
    })?;
    state.generated_world.chronicle = charter.seed_chronicle();
    state.generated_world.campaign = Some(charter);
    state.generated_world.planned_quest_arcs = config.planned_quest_arcs;
    if let Some(request) = ArcPlanningRequest::for_world(content, state) {
        match request.generate(designer) {
            Ok(arc) => state.generated_world.active_arc = Some(arc),
            Err(error) => eprintln!("[cinder] initial quest arc deferred until descent: {error}"),
        }
    }
    Ok(())
}

fn validation_failure(error: &str) -> Failure {
    let reason = if error.starts_with("campaign character") || error.starts_with("campaign cast") {
        "campaign.invalid_cast"
    } else if error.starts_with("campaign lore") || error.contains("dungeon lore") {
        "campaign.invalid_lore"
    } else if error.starts_with("campaign title") || error.starts_with("campaign opening") {
        "campaign.invalid_opening"
    } else {
        "campaign.invalid_charter"
    };
    Failure::new("validation", reason, STAGE)
}
