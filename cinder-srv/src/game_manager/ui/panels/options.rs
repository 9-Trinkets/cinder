use super::super::{PanelOptionData, PanelOptionGroups, UiContext};
use super::{msg, msg_fmt, title_case};
use cinder_core::content::types::{
    ActionDefinition, ContentPack, ItemStorageTarget, PanelDataSource, SkillDefinition,
};
use cinder_core::engine::runtime::CinderRuntime;
use cinder_core::engine::state::{ActorStance, WorldState, display_actor_name};
use std::collections::BTreeMap;

/// Actions whose panels are built independently of their authored config.
fn is_generic_item_action(id: &str) -> bool {
    matches!(id, "take" | "give" | "use")
}

pub(crate) fn build_panel_options(
    ctx: &UiContext,
    panels: PanelOptionGroups,
) -> Result<BTreeMap<String, Vec<PanelOptionData>>, String> {
    let (content, state) = (ctx.content, ctx.state);
    let PanelOptionGroups {
        take: take_panel_options,
        use_item: use_panel_options,
        give: give_panel_options,
        drop: drop_panel_options,
        equipment: equipment_panel_options,
    } = panels;
    let mut panel_options: BTreeMap<String, Vec<PanelOptionData>> = BTreeMap::new();
    let mut aggregate_panels = Vec::new();
    for action in &content.actions {
        if is_generic_item_action(&action.id) {
            continue;
        }
        if let (Some(panel_name), Some(panel_config)) =
            (action.ui.panel_key(&action.id), &action.ui.panel_config)
        {
            if matches!(
                panel_config.data_source,
                PanelDataSource::MovementOptions
                    | PanelDataSource::Skills
                    | PanelDataSource::ItemActions
            ) {
                aggregate_panels.push((panel_name.to_string(), panel_config.data_source.clone()));
                continue;
            }
            let options = build_authored_panel_options(
                ctx,
                action,
                panel_config,
                &take_panel_options,
                &mut panel_options,
            )?;
            panel_options.insert(panel_name.to_string(), options);
        }
    }
    let mut equipment_aggregate_options = None;
    for (panel_name, data_source) in aggregate_panels {
        let options = match data_source {
            PanelDataSource::MovementOptions => {
                super::movement::build_movement_panel(ctx.runtime, content, state, &panel_options)?
            }
            PanelDataSource::Skills => {
                super::skills::build_skills_panel(content, state, &panel_options)
            }
            PanelDataSource::ItemActions => {
                let (items, equipment) = super::items::build_items_and_equipment_panels(
                    content,
                    state,
                    &mut panel_options,
                );
                equipment_aggregate_options = Some(equipment);
                items
            }
            _ => unreachable!(),
        };
        panel_options.insert(panel_name, options);
    }
    panel_options.insert("take".to_string(), take_panel_options);
    panel_options.insert("use".to_string(), use_panel_options);
    panel_options.insert("give".to_string(), give_panel_options);
    panel_options.insert("drop".to_string(), drop_panel_options);
    panel_options.insert(
        "equipment".to_string(),
        equipment_aggregate_options.unwrap_or(equipment_panel_options),
    );
    Ok(panel_options)
}

fn build_authored_panel_options(
    ctx: &UiContext,
    action: &ActionDefinition,
    panel_config: &cinder_core::content::types::PanelConfig,
    take_options: &[PanelOptionData],
    panel_options: &mut BTreeMap<String, Vec<PanelOptionData>>,
) -> Result<Vec<PanelOptionData>, String> {
    let (runtime, content, state) = (ctx.runtime, ctx.content, ctx.state);
    let phrase = action
        .phrases
        .first()
        .map(String::as_str)
        .unwrap_or(&action.command);
    let options = match &panel_config.data_source {
        PanelDataSource::ActorsInRoom => {
            super::targets::map_actor_target_options(runtime, content, state, action, phrase)?
        }
        PanelDataSource::RangedTargets => {
            super::targets::map_ranged_target_options(runtime, phrase)?
        }
        PanelDataSource::Exits => map_exit_panel_options(runtime)?,
        PanelDataSource::MovementInteractions => runtime
            .panel_options(&PanelDataSource::MovementInteractions)
            .map_err(|error| error.to_string())?
            .into_iter()
            .map(PanelOptionData::from)
            .collect(),
        PanelDataSource::CraftableItems => {
            craftable_item_panel_options(content, state, action, phrase)
        }
        PanelDataSource::FollowActors => map_follow_actor_options(runtime)?,
        PanelDataSource::TeleportAnchors => map_teleport_anchor_options(runtime, phrase)?,
        PanelDataSource::CastableSkills => {
            build_castable_skill_panels(content, state, panel_options)
        }
        PanelDataSource::InteractionTargets => super::interaction::build_interaction_panels(
            runtime,
            content,
            state,
            take_options,
            panel_options,
        )?,
        PanelDataSource::Shop => super::shop::build_shop_panels(
            content,
            state,
            &runtime
                .panel_options(&PanelDataSource::ActorInteractions)
                .map_err(|e| e.to_string())?,
            panel_options,
        ),
        data_source => runtime
            .panel_options(data_source)
            .map_err(|error| error.to_string())?
            .into_iter()
            .map(PanelOptionData::from)
            .collect(),
    };
    Ok(options)
}

/// Shows the destination room as a subtitle when it differs from the exit label.
pub(crate) fn map_exit_panel_options(
    runtime: &CinderRuntime,
) -> Result<Vec<PanelOptionData>, String> {
    Ok(runtime
        .panel_options(&PanelDataSource::Exits)
        .map_err(|error| error.to_string())?
        .into_iter()
        .map(|option| {
            let subtitle = if !option.menu_text.is_empty()
                && !option.menu_text.eq_ignore_ascii_case(&option.title)
            {
                Some(option.menu_text.clone())
            } else {
                None
            };
            PanelOptionData {
                subtitle,
                ..option.into()
            }
        })
        .collect())
}

pub(crate) fn craftable_item_panel_options(
    content: &ContentPack,
    state: &WorldState,
    action: &ActionDefinition,
    phrase: &str,
) -> Vec<PanelOptionData> {
    let gates = action
        .item_creation
        .as_ref()
        .map(|ic| &ic.craftable_item_gates);
    action
        .item_creation
        .as_ref()
        .map(|ic| &ic.craftable_items)
        .filter(|craftables| !craftables.is_empty())
        .map(|craftables| {
            let mut options: Vec<PanelOptionData> = craftables
                .iter()
                .filter(|item_id| {
                    gates.and_then(|g| g.get(*item_id)).is_none_or(|when| {
                        cinder_core::engine::conditions::all_hold(
                            when,
                            &cinder_core::engine::conditions::ConditionContext::new(
                                content,
                                state,
                                &state.current_room_id,
                            ),
                        )
                    })
                })
                .map(|item_id| {
                    let item = content.item(item_id);
                    let already_traced = item.is_some_and(|i| i.trace_mark)
                        && state.has_item_in_storage(
                            item_id,
                            ItemStorageTarget::CurrentRoom,
                            &state.current_room_id,
                        );
                    let player_id = &content.settings.combat.player_actor_id;
                    let player_mp = state.actor_stat_u32(player_id, "mp");
                    let mp_cost = item
                        .map(|item| {
                            cinder_core::engine::skills::placement_mp_cost(
                                content, state, player_id, item,
                            )
                        })
                        .unwrap_or(0);
                    let at_instance_limit = item.is_some_and(|i| {
                        i.max_active_instances.is_some_and(|max| {
                            !i.spawn_template_id.is_empty()
                                && state.active_spawned_actor_count(content, &i.spawn_template_id)
                                    >= max
                        })
                    });
                    let insufficient_mp = mp_cost > player_mp;
                    let disabled = already_traced || at_instance_limit || insufficient_mp;

                    let subtitle = if already_traced {
                        Some(content.ui_text.trace_mark_present_label.clone())
                    } else if at_instance_limit {
                        Some(msg(content, "ui.craft_max_summons", "Max summons active"))
                    } else if insufficient_mp {
                        Some(msg_fmt(
                            content,
                            "ui.craft_mp_of",
                            &format!("Requires {mp_cost} MP · {player_mp} available"),
                            &[
                                ("mp", &mp_cost.to_string()),
                                ("mp_max", &player_mp.to_string()),
                            ],
                        ))
                    } else if mp_cost > 0 {
                        Some(msg_fmt(
                            content,
                            "ui.craft_mp",
                            &format!("{mp_cost} MP"),
                            &[("mp", &mp_cost.to_string())],
                        ))
                    } else {
                        None
                    };

                    let title = title_case(content.item_label(item_id));
                    PanelOptionData {
                        id: item_id.clone(),
                        title,
                        subtitle,
                        command: (!disabled).then(|| format!("{} {}", phrase, item_id)),
                        disabled,
                        selected: false,
                        group: None,
                        panel: None,
                        prefill: None,
                        count: None,
                    }
                })
                .collect();

            let crafts_trace_marks = craftables
                .iter()
                .any(|item_id| content.item(item_id).is_some_and(|i| i.trace_mark));
            if crafts_trace_marks {
                let trace_in_room: Vec<String> = state
                    .loose_room_items(&state.current_room_id)
                    .into_iter()
                    .filter(|(item_id, count)| {
                        *count > 0 && content.item(item_id).is_some_and(|i| i.trace_mark)
                    })
                    .map(|(item_id, _)| item_id)
                    .collect();

                if !trace_in_room.is_empty() {
                    let title = if trace_in_room.len() == 1 {
                        msg_fmt(
                            content,
                            "ui.erase_sigil_one",
                            &format!(
                                "Erase {}",
                                title_case(content.item_label(&trace_in_room[0]))
                            ),
                            &[("item", &title_case(content.item_label(&trace_in_room[0])))],
                        )
                    } else {
                        msg(content, "ui.erase_sigils_many", "Erase Sigils")
                    };
                    options.push(PanelOptionData {
                        id: "erase".to_string(),
                        title,
                        subtitle: Some(msg(
                            content,
                            "ui.erase_sigil_help",
                            "Wipe chalk marks from this room",
                        )),
                        command: Some("erase".to_string()),
                        disabled: false,
                        selected: false,
                        group: None,
                        panel: None,
                        prefill: None,
                        count: None,
                    });
                } else {
                    options.push(PanelOptionData {
                        id: "erase".to_string(),
                        title: msg(content, "ui.erase_sigil_empty_title", "Erase Sigil"),
                        subtitle: Some(msg(
                            content,
                            "ui.erase_sigil_none",
                            "No sigils in this room",
                        )),
                        command: None,
                        disabled: true,
                        selected: false,
                        group: None,
                        panel: None,
                        prefill: None,
                        count: None,
                    });
                }
            }

            options
        })
        .unwrap_or_default()
}

fn map_follow_actor_options(runtime: &CinderRuntime) -> Result<Vec<PanelOptionData>, String> {
    Ok(runtime
        .panel_options(&PanelDataSource::FollowActors)
        .map_err(|error| error.to_string())?
        .into_iter()
        .map(|option| {
            let subtitle = (!option.menu_text.is_empty()).then(|| option.menu_text.clone());
            PanelOptionData {
                subtitle,
                ..option.into()
            }
        })
        .collect())
}

fn map_teleport_anchor_options(
    runtime: &CinderRuntime,
    phrase: &str,
) -> Result<Vec<PanelOptionData>, String> {
    Ok(runtime
        .panel_options(&PanelDataSource::TeleportAnchors)
        .map_err(|error| error.to_string())?
        .into_iter()
        .map(|option| {
            let command = Some(format!("{phrase} {}", option.id));
            PanelOptionData {
                command,
                ..option.into()
            }
        })
        .collect())
}

/// Lists known castable skills and builds a target picker only when needed.
fn build_castable_skill_panels(
    content: &ContentPack,
    state: &WorldState,
    panel_options: &mut BTreeMap<String, Vec<PanelOptionData>>,
) -> Vec<PanelOptionData> {
    let player_id = &content.settings.combat.player_actor_id;
    let room_id = &state.current_room_id;
    let health_stat = &content.settings.combat.health_stat_id;
    let targets: Vec<(String, String)> = state
        .actors(content)
        .filter(|actor| {
            !content.is_player_actor(&actor.id)
                && actor.attackable
                && state.actor_is_in_room(content, &actor.id, room_id)
                && !state.actor_is_defeated(&actor.id, health_stat)
                && !state.actor_is_offstage(content, &actor.id)
                && state.stance(&actor.id) != ActorStance::Allied
                && !state.follows_player(&actor.id)
        })
        .map(|actor| (actor.id.clone(), display_actor_name(state, actor)))
        .collect();

    let mut skill_options = Vec::new();
    for skill in &content.skills.skills {
        if !skill.is_castable() || !state.actor_has_skill(player_id, &skill.id) {
            continue;
        }
        if let Some(opt) =
            build_castable_skill_entry(content, state, player_id, skill, &targets, panel_options)
        {
            skill_options.push(opt);
        }
    }
    skill_options
}

fn build_castable_skill_entry(
    content: &ContentPack,
    state: &WorldState,
    player_id: &str,
    skill: &SkillDefinition,
    targets: &[(String, String)],
    panel_options: &mut BTreeMap<String, Vec<PanelOptionData>>,
) -> Option<PanelOptionData> {
    let cast = skill.cast.as_ref()?;
    let needs_enemies = !skill.cast_is_self_target();
    if needs_enemies && targets.is_empty() {
        return None;
    }

    let level = state.actor_skill_level(player_id, &skill.id);
    let cost = skill.cast_cost(level);
    let stat_label = cast.cost_stat.to_ascii_uppercase();
    let current_resource = state.effective_actor_stat(content, player_id, &cast.cost_stat);
    let insufficient = cost > 0 && current_resource < cost;
    let summary = skill
        .format_summary(level)
        .unwrap_or_else(|| skill.description.clone());
    let subtitle = if insufficient {
        Some(format!(
            "Requires {cost} {stat_label} · {current_resource} available"
        ))
    } else {
        let mut details = vec![format!("Level {level}")];
        if cost > 0 {
            details.push(format!("{cost} {stat_label}"));
        }
        if !summary.is_empty() {
            details.push(summary);
        }
        Some(details.join(" · "))
    };

    if skill.cast_is_self_target() || skill.cast_is_all_enemies() || targets.len() == 1 {
        let mut command = format!("cast {}", skill.id);
        if !skill.cast_is_self_target() && !skill.cast_is_all_enemies() {
            command.push_str(&format!(" {}", targets[0].0));
        }
        let aoe_tag = if skill.cast_is_all_enemies() && targets.len() > 1 {
            " — All Enemies"
        } else {
            ""
        };
        return Some(PanelOptionData {
            id: skill.id.clone(),
            title: format!("{}{aoe_tag}", skill.label),
            subtitle,
            command: (!insufficient).then_some(command),
            disabled: insufficient,
            selected: false,
            group: None,
            panel: None,
            prefill: None,
            count: None,
        });
    }

    let subpanel_id = format!("cast-target:{}", skill.id);
    let target_options: Vec<PanelOptionData> = targets
        .iter()
        .map(|(target_id, target_name)| PanelOptionData {
            id: target_id.clone(),
            title: target_name.clone(),
            subtitle: None,
            command: Some(format!("cast {} {target_id}", skill.id)),
            disabled: false,
            selected: false,
            group: None,
            panel: None,
            prefill: None,
            count: None,
        })
        .collect();
    panel_options.insert(subpanel_id.clone(), target_options);

    Some(PanelOptionData {
        id: skill.id.clone(),
        title: skill.label.clone(),
        subtitle,
        command: None,
        disabled: insufficient,
        selected: false,
        group: None,
        panel: (!insufficient).then_some(subpanel_id),
        prefill: None,
        count: None,
    })
}
