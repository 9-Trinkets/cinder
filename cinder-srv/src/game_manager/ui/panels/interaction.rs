use super::super::PanelOptionData;
use cinder_core::content::types::{
    ActionDefinition, ActionTone, ActorCapability, ContentPack, PanelDataSource, PanelSelectAction,
};
use cinder_core::engine::runtime::CinderRuntime;
use cinder_core::engine::state::{ActorStance, WorldState};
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
    let has_shop_panel = content.actions.iter().any(|action| {
        action.player_enabled
            && action.ui.panel_key(&action.id) == Some("shop")
            && action
                .ui
                .panel_config
                .as_ref()
                .is_some_and(|config| config.data_source == PanelDataSource::Shop)
    });
    let merchant = has_shop_panel
        .then(|| cinder_core::engine::shop::room_merchant(content, state, &state.current_room_id))
        .flatten();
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
                                && merchant.is_none_or(|merchant| {
                                    super::shop::merchant_purchase_price(
                                        content, merchant, &option.id,
                                    )
                                    .is_none()
                                })
                        })
                        .cloned()
                        .map(PanelOptionData::from),
                );
                if merchant.is_some_and(|actor| actor.id == target_id) {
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
                let feature_opts: Vec<_> = feature_interactions
                    .iter()
                    .filter(|option| {
                        option
                            .id
                            .split_once(':')
                            .is_some_and(|(owner_id, _)| owner_id == target_id)
                    })
                    .collect();
                let is_quest_board = content
                    .room(&state.current_room_id)
                    .and_then(|room| room.features.iter().find(|f| f.id == target_id))
                    .is_some_and(|feature| feature.quest_board);
                if is_quest_board
                    && let Some(board_options) =
                        build_quest_board_menu(state, target_id, &feature_opts, panels)
                {
                    options.extend(board_options);
                } else {
                    options.extend(feature_opts.into_iter().cloned().map(PanelOptionData::from));
                }
            }
            panels.insert(panel_key.clone(), options);
            let group = interact_target_group(content, state, kind, target_id);
            PanelOptionData {
                id: target.id,
                title: target.title,
                subtitle: None,
                command: None,
                disabled: false,
                selected: false,
                group: Some(group.to_string()),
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
    targets.sort_by_key(|option| interact_group_rank(option.group.as_deref()));
    Ok(targets)
}

fn interact_target_group(
    content: &ContentPack,
    state: &WorldState,
    kind: &str,
    target_id: &str,
) -> &'static str {
    if kind == "feature" {
        return "features";
    }
    if state.is_party_member(content, target_id) {
        return "party";
    }
    if state.stance(target_id) == ActorStance::Hostile
        || state
            .actor(content, target_id)
            .is_some_and(|actor| actor.attackable)
    {
        return "foes";
    }
    "people"
}

fn interact_group_rank(group: Option<&str>) -> u8 {
    match group {
        Some("people") => 0,
        Some("party") => 1,
        Some("foes") => 2,
        Some("features") => 3,
        Some("ground") => 4,
        _ => 5,
    }
}

fn build_quest_board_menu(
    state: &WorldState,
    feature_id: &str,
    feature_opts: &[&cinder_core::engine::runtime::PanelOption],
    panels: &mut BTreeMap<String, Vec<PanelOptionData>>,
) -> Option<Vec<PanelOptionData>> {
    let mut posted: Vec<_> = state
        .generated_world
        .quests
        .iter()
        .filter(|q| q.status == cinder_core::engine::dungeon::QuestStatus::Posted)
        .collect();
    if posted.is_empty() {
        return None;
    }
    posted.sort_by(|a, b| b.target_floor.cmp(&a.target_floor));

    let mut menu = Vec::with_capacity(posted.len());
    for quest in posted {
        let read_id = format!("{feature_id}:read_quest_{}", quest.id);
        let accept_id = format!("{feature_id}:accept_quest_{}", quest.id);
        let read_cmd = feature_opts
            .iter()
            .find(|o| o.id == read_id)
            .map(|o| o.command.clone());
        let accept_cmd = feature_opts
            .iter()
            .find(|o| o.id == accept_id)
            .map(|o| o.command.clone());
        if read_cmd.is_none() && accept_cmd.is_none() {
            continue;
        }
        let child_panel = format!("quest-board:{feature_id}:{}", quest.id);
        let mut child_options = Vec::new();
        if let Some(command) = read_cmd {
            child_options.push(PanelOptionData {
                id: read_id,
                title: "Read Notice".to_string(),
                subtitle: None,
                command: Some(command),
                disabled: false,
                selected: false,
                group: None,
                panel: None,
                prefill: None,
                count: None,
            });
        }
        if let Some(command) = accept_cmd {
            child_options.push(PanelOptionData {
                id: accept_id,
                title: "Accept Commission".to_string(),
                subtitle: None,
                command: Some(command),
                disabled: false,
                selected: false,
                group: None,
                panel: None,
                prefill: None,
                count: None,
            });
        }
        panels.insert(child_panel.clone(), child_options);
        let kind_label = match cinder_core::engine::dungeon::quests::quest_kind_str(quest) {
            "gathering" => "Gathering",
            "memento" => "Memento",
            "vendetta" => "Vendetta",
            "investigation" => "Investigation",
            "delivery" => "Delivery",
            _ => "Commission",
        };
        menu.push(PanelOptionData {
            id: format!("quest:{feature_id}:{}", quest.id),
            title: quest.title.clone(),
            subtitle: Some(format!("Floor {} · {kind_label}", quest.target_floor)),
            command: None,
            disabled: false,
            selected: false,
            group: None,
            panel: Some(child_panel),
            prefill: None,
            count: None,
        });
    }
    (!menu.is_empty()).then_some(menu)
}
