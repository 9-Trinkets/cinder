use super::super::PanelOptionData;
use cinder_core::content::types::{ActionDefinition, CommandEffect, ContentPack, PanelDataSource};
use cinder_core::engine::runtime::{CinderRuntime, PanelOption};
use cinder_core::engine::state::{ActorStance, WorldState};

fn is_attackable_target(content: &ContentPack, state: &WorldState, option: &PanelOption) -> bool {
    let actor_id = option.id.strip_prefix("actor:").unwrap_or(&option.id);
    let relationship = state.relationship(actor_id);
    state
        .actor(content, actor_id)
        .is_some_and(|actor| actor.attackable)
        && relationship.stance != ActorStance::Allied
        && !relationship.follows_player
}

pub(crate) fn map_actor_target_options(
    runtime: &CinderRuntime,
    content: &ContentPack,
    state: &WorldState,
    action: &ActionDefinition,
    phrase: &str,
) -> Result<Vec<PanelOptionData>, String> {
    let is_attack = action.has_effect(CommandEffect::AttackTarget);
    Ok(runtime
        .panel_options(&PanelDataSource::ActorsInRoom)
        .map_err(|error| error.to_string())?
        .into_iter()
        .filter(|option| !is_attack || is_attackable_target(content, state, option))
        .map(|option| {
            let actor_id = option
                .id
                .strip_prefix("actor:")
                .unwrap_or(&option.id)
                .to_string();
            PanelOptionData {
                id: actor_id.clone(),
                command: Some(format!("{phrase} {actor_id}")),
                ..option.into()
            }
        })
        .collect())
}

pub(crate) fn map_ranged_target_options(
    runtime: &CinderRuntime,
    phrase: &str,
) -> Result<Vec<PanelOptionData>, String> {
    Ok(runtime
        .panel_options(&PanelDataSource::RangedTargets)
        .map_err(|error| error.to_string())?
        .into_iter()
        .map(|option| {
            let actor_id = option
                .id
                .strip_prefix("actor:")
                .unwrap_or(&option.id)
                .to_string();
            PanelOptionData {
                id: actor_id.clone(),
                command: Some(format!("{phrase} {actor_id}")),
                ..option.into()
            }
        })
        .collect())
}
