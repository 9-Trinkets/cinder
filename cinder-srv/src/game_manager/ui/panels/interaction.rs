use super::super::PanelOptionData;
use cinder_core::content::types::{
    ActionDefinition, ActionTone, ActorCapability, ContentPack, PanelDataSource, PanelSelectAction,
};
use cinder_core::engine::runtime::CinderRuntime;
use cinder_core::engine::state::WorldState;
use std::collections::BTreeMap;

pub(crate) fn build_interaction_panels(
    runtime: &CinderRuntime,
    content: &ContentPack,
    state: &WorldState,
    take_options: &[PanelOptionData],
    panels: &mut BTreeMap<String, Vec<PanelOptionData>>,
) -> Result<Vec<PanelOptionData>, String> {
    let actor_interactions = runtime
        .panel_options(&PanelDataSource::ActorInteractions)
        .map_err(|error| error.to_string())?;
    let feature_interactions = runtime
        .panel_options(&PanelDataSource::FeatureInteractions)
        .map_err(|error| error.to_string())?;
    let merchant_id =
        cinder_core::engine::shop::room_merchant(content, state, &state.current_room_id)
            .map(|actor| actor.id.as_str());
    let actor_actions: Vec<&ActionDefinition> = content
        .actions
        .iter()
        .filter(|action| {
            action.player_enabled
                && action.ui.tone == ActionTone::Social
                && action.ui.panel_config.as_ref().is_some_and(|config| {
                    config.data_source == PanelDataSource::ActorsInRoom
                        && config.on_select == PanelSelectAction::ExecuteCommand
                })
        })
        .collect();

    let has_ground = !take_options.is_empty();
    let mut targets: Vec<PanelOptionData> = runtime
        .panel_options(&PanelDataSource::InteractionTargets)
        .map_err(|error| error.to_string())?
        .into_iter()
        .map(|target| {
            let (kind, target_id) = target.id.split_once(':').unwrap_or(("", &target.id));
            let panel_key = format!("interact-{kind}:{target_id}");
            let mut options = Vec::new();
            if kind == "actor" {
                let can_talk = state
                    .actor(content, target_id)
                    .is_none_or(|actor| !actor.has_capability(ActorCapability::Nonverbal));
                if can_talk {
                    options.push(PanelOptionData {
                        id: format!("talk:{target_id}"),
                        title: "Talk".to_string(),
                        subtitle: None,
                        command: None,
                        disabled: false,
                        selected: false,
                        group: None,
                        panel: None,
                        prefill: Some(format!("@{} ", target.title)),
                        count: None,
                    });
                }
                for action in &actor_actions {
                    let phrase = action
                        .phrases
                        .first()
                        .map(String::as_str)
                        .unwrap_or(&action.command);
                    options.push(PanelOptionData {
                        id: format!("{}:{target_id}", action.id),
                        title: action.label.clone(),
                        subtitle: None,
                        command: Some(format!("{phrase} {target_id}")),
                        disabled: false,
                        selected: false,
                        group: None,
                        panel: None,
                        prefill: None,
                        count: None,
                    });
                }
                options.extend(
                    actor_interactions
                        .iter()
                        .filter(|option| {
                            option
                                .id
                                .split_once(':')
                                .is_some_and(|(owner_id, _)| owner_id == target_id)
                        })
                        .cloned()
                        .map(PanelOptionData::from),
                );
                if merchant_id == Some(target_id) {
                    options.push(PanelOptionData {
                        id: format!("trade:{target_id}"),
                        title: "Trade".to_string(),
                        subtitle: None,
                        command: None,
                        disabled: false,
                        selected: false,
                        group: None,
                        panel: Some("shop".to_string()),
                        prefill: None,
                        count: None,
                    });
                }
            } else if kind == "feature" {
                options.extend(
                    feature_interactions
                        .iter()
                        .filter(|option| {
                            option
                                .id
                                .split_once(':')
                                .is_some_and(|(owner_id, _)| owner_id == target_id)
                        })
                        .cloned()
                        .map(PanelOptionData::from),
                );
            }
            panels.insert(panel_key.clone(), options);
            PanelOptionData {
                id: target.id,
                title: target.title,
                subtitle: None,
                command: None,
                disabled: false,
                selected: false,
                group: has_ground.then(|| "in_room".to_string()),
                panel: Some(panel_key),
                prefill: None,
                count: None,
            }
        })
        .collect();
    for option in take_options {
        let mut ground_option = option.clone();
        ground_option.group = Some("ground".to_string());
        targets.push(ground_option);
    }
    Ok(targets)
}
