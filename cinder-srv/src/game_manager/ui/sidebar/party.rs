use cinder_core::content::types::ContentPack;
use cinder_core::engine::runtime::CinderRuntime;
use cinder_core::engine::state::{ActorStance, WorldState};

use super::super::panels::{item_group_heading, title_case};
use super::super::{InventoryItem, PanelOptionData, PartyMember, PartySkill};
use super::items::{build_equipped_items_from_map, group_inventory_items_by_label};
use super::party_items::build_member_equipment_and_items_panels;
use std::collections::{BTreeMap, BTreeSet};

pub(crate) fn build_party_members(
    runtime: &CinderRuntime,
    state: &WorldState,
    content: &ContentPack,
) -> Vec<PartyMember> {
    let follower_ids = living_follower_ids(state, content);
    let mut label_totals = BTreeMap::<String, usize>::new();
    for actor_id in &follower_ids {
        let label = runtime
            .actor_display_name(actor_id)
            .ok()
            .flatten()
            .unwrap_or_else(|| actor_id.clone());
        *label_totals.entry(label).or_default() += 1;
    }
    let mut label_indexes = BTreeMap::<String, usize>::new();
    let health_stat = &content.settings.combat.health_stat_id;
    let mut members = follower_ids
        .into_iter()
        .map(|actor_id| {
            let base_label = runtime
                .actor_display_name(&actor_id)
                .ok()
                .flatten()
                .unwrap_or_else(|| actor_id.clone());
            let index = label_indexes.entry(base_label.clone()).or_default();
            *index += 1;
            let label = if label_totals.get(&base_label).copied().unwrap_or(0) > 1 {
                format!("{base_label} {index}")
            } else {
                base_label
            };
            let hp = state
                .effective_actor_stat(content, &actor_id, health_stat)
                .max(0) as u32;
            let hp_max = state
                .effective_actor_stat_maximum(content, &actor_id, health_stat)
                .max(1) as u32;
            let order = state.party_order(content, &actor_id).unwrap_or_default();
            let equipped_items =
                build_equipped_items_from_map(state.actor_equipment(&actor_id), content);
            let mut inventory = state
                .actor_inventory(&actor_id)
                .into_iter()
                .map(|(id, count)| {
                    let label = content.item_label(&id).to_string();
                    InventoryItem {
                        label,
                        count,
                        group: item_group_heading(content, &id),
                        id: Some(id),
                        ..Default::default()
                    }
                })
                .collect::<Vec<_>>();
            inventory.sort_by(|a, b| a.label.cmp(&b.label));
            let inventory = group_inventory_items_by_label(inventory);
            let in_room = state.actor_is_in_room(content, &actor_id, &state.current_room_id);
            let mut skills_set = state
                .combat
                .actor_skills
                .get(&actor_id)
                .cloned()
                .unwrap_or_default();
            if state.is_actor_awakened(&actor_id) {
                for skill in &content.skills.skills {
                    if skill.granted_on_awakening {
                        skills_set.insert(skill.id.clone());
                    }
                }
            }
            let skills = skills_set
                .into_iter()
                .filter_map(|skill_id| {
                    content.skill(&skill_id).map(|skill| PartySkill {
                        id: skill.id.clone(),
                        label: skill.label.clone(),
                        kind: skill.kind,
                        level: Some(state.actor_skill_level(&actor_id, &skill.id)),
                    })
                })
                .collect();
            let title = state
                .actor(content, &actor_id)
                .and_then(|actor| actor.title.as_deref())
                .map(str::trim)
                .filter(|title| !title.is_empty())
                .map(ToOwned::to_owned);
            PartyMember {
                id: actor_id.clone(),
                label,
                title,
                level: state.actor_level(&actor_id),
                hp,
                hp_max,
                order,
                order_panel: format!("party-order:{actor_id}"),
                inventory,
                equipped_items,
                skills,
                in_room,
            }
        })
        .collect::<Vec<_>>();
    members.sort_by(|a, b| a.label.cmp(&b.label).then_with(|| a.id.cmp(&b.id)));
    members
}

struct DeployTargetInfo {
    id: String,
    title: String,
    subtitle: Option<String>,
}

fn build_deploy_targets_for_player(
    content: &ContentPack,
    state: &WorldState,
) -> Vec<DeployTargetInfo> {
    let floor_rooms = content.reachable_room_ids(&state.current_room_id);
    let mut targets = Vec::new();
    let mut seen = BTreeSet::new();

    // 1. First, check player_recent_room_ids in order
    for room_id in &state.player_recent_room_ids {
        if !floor_rooms.contains(room_id) {
            continue;
        }
        if seen.insert(room_id.clone()) {
            let title = content
                .room(room_id)
                .map(|r| r.title.clone())
                .unwrap_or_else(|| room_id.clone());
            let is_current = *room_id == state.current_room_id;
            let subtitle = if is_current {
                Some(super::super::msg(
                    content,
                    "ui.current_room",
                    "Current room",
                ))
            } else {
                None
            };
            targets.push(DeployTargetInfo {
                id: room_id.clone(),
                title,
                subtitle,
            });
        }
    }

    // 2. Ensure current room is present if not already added
    if seen.insert(state.current_room_id.clone()) {
        let title = content
            .room(&state.current_room_id)
            .map(|r| r.title.clone())
            .unwrap_or_else(|| state.current_room_id.clone());
        targets.push(DeployTargetInfo {
            id: state.current_room_id.clone(),
            title,
            subtitle: Some(super::super::msg(
                content,
                "ui.current_room",
                "Current room",
            )),
        });
    }

    targets.truncate(4);
    targets
}

pub(crate) fn build_party_order_panels(
    content: &ContentPack,
    state: &WorldState,
    members: &[PartyMember],
) -> BTreeMap<String, Vec<PanelOptionData>> {
    let directives = content
        .settings
        .player_party()
        .map(|party| party.directives())
        .unwrap_or_default();
    let deploy_targets = build_deploy_targets_for_player(content, state);
    let mut panels = BTreeMap::new();

    if !members.is_empty() {
        let member_options: Vec<PanelOptionData> = members
            .iter()
            .map(|member| {
                let order_label = format_order_title(content, &member.order);
                let member_panel = format!("party-member:{}", member.id);
                let mut member_menu = Vec::new();
                if !directives.is_empty() {
                    member_menu.push(PanelOptionData {
                        id: "order".to_string(),
                        title: super::super::msg(content, "ui.party_member_order", "Order"),
                        subtitle: order_label.clone(),
                        command: None,
                        disabled: false,
                        selected: false,
                        group: None,
                        panel: Some(member.order_panel.clone()),
                        prefill: None,
                        count: None,
                    });
                }
                let (equipment_options, item_options) =
                    build_member_equipment_and_items_panels(content, member, members, &mut panels);
                member_menu.push(member_collection_option(
                    content,
                    member.in_room,
                    "equipment",
                    ("ui.party_member_equipment", "Equipment"),
                    ("ui.party_member_no_equipment", "No gear"),
                    format!("party-equipment:{}", member.id),
                    equipment_options,
                    &mut panels,
                ));
                member_menu.push(member_collection_option(
                    content,
                    member.in_room,
                    "items",
                    ("ui.party_member_items", "Items"),
                    ("ui.party_member_no_items", "Carrying nothing"),
                    format!("party-items:{}", member.id),
                    item_options,
                    &mut panels,
                ));
                panels.insert(member_panel.clone(), member_menu);

                PanelOptionData {
                    id: member.id.clone(),
                    title: member.label.clone(),
                    subtitle: order_label,
                    command: None,
                    disabled: false,
                    selected: false,
                    group: None,
                    panel: Some(member_panel),
                    prefill: None,
                    count: None,
                }
            })
            .collect();
        panels.insert("party".to_string(), member_options);
    }

    for member in members {
        let options = directives
            .iter()
            // Only conjured allies can be sent away.
            .filter(|directive| *directive != "dismiss" || state.is_spawned_actor(&member.id))
            .map(|directive| {
                let title = content
                    .render_message(&format!("party.directive.{directive}.title"), &[])
                    .unwrap_or_else(|| {
                        let mut chars = directive.chars();
                        match chars.next() {
                            Some(first) => {
                                first.to_uppercase().collect::<String>() + chars.as_str()
                            }
                            None => directive.clone(),
                        }
                    });
                let subtitle =
                    content.render_message(&format!("party.directive.{directive}.subtitle"), &[]);

                if directive == "deploy" {
                    let is_deployed = member.order == "deploy"
                        || member.order.starts_with("deploy ")
                        || member.order.starts_with("deploy:");
                    PanelOptionData {
                        id: "deploy".to_string(),
                        title,
                        subtitle,
                        command: None,
                        disabled: false,
                        selected: is_deployed,
                        group: None,
                        panel: Some(format!("party-order-deploy:{}", member.id)),
                        prefill: None,
                        count: None,
                    }
                } else {
                    let selected = member.order == *directive;
                    PanelOptionData {
                        id: directive.clone(),
                        title,
                        subtitle,
                        command: Some(format!("order {} {}", member.id, directive)),
                        disabled: selected,
                        selected,
                        group: None,
                        panel: None,
                        prefill: None,
                        count: None,
                    }
                }
            })
            .collect();
        panels.insert(member.order_panel.clone(), options);

        let deploy_panel_id = format!("party-order-deploy:{}", member.id);
        let deploy_options: Vec<PanelOptionData> = if deploy_targets.is_empty() {
            vec![PanelOptionData {
                id: "none".to_string(),
                title: super::super::msg(
                    content,
                    "ui.no_destinations",
                    "No destinations available",
                ),
                subtitle: Some(super::super::msg(
                    content,
                    "ui.explore_for_deploy",
                    "Explore the floor to unlock deployment positions",
                )),
                command: None,
                disabled: true,
                selected: false,
                group: None,
                panel: None,
                prefill: None,
                count: None,
            }]
        } else {
            deploy_targets
                .iter()
                .map(|target| {
                    let is_selected = member.order == format!("deploy {}", target.id)
                        || member.order == format!("deploy:{}", target.id);
                    PanelOptionData {
                        id: target.id.clone(),
                        title: target.title.clone(),
                        subtitle: target.subtitle.clone(),
                        command: Some(format!("order {} deploy {}", member.id, target.id)),
                        disabled: is_selected,
                        selected: is_selected,
                        group: None,
                        panel: None,
                        prefill: None,
                        count: None,
                    }
                })
                .collect()
        };
        panels.insert(deploy_panel_id, deploy_options);
    }

    panels
}

#[allow(clippy::too_many_arguments)]
fn member_collection_option(
    content: &ContentPack,
    in_room: bool,
    id: &str,
    title_msg: (&str, &str),
    empty_msg: (&str, &str),
    panel_id: String,
    options: Vec<PanelOptionData>,
    panels: &mut BTreeMap<String, Vec<PanelOptionData>>,
) -> PanelOptionData {
    let title = super::super::msg(content, title_msg.0, title_msg.1);
    if in_room && !options.is_empty() {
        panels.insert(panel_id.clone(), options);
        return PanelOptionData {
            id: id.to_string(),
            title,
            subtitle: None,
            command: None,
            disabled: false,
            selected: false,
            group: None,
            panel: Some(panel_id),
            prefill: None,
            count: None,
        };
    }
    let subtitle = if !in_room {
        super::super::msg(content, "ui.party_member_away", "In another room")
    } else {
        super::super::msg(content, empty_msg.0, empty_msg.1)
    };
    PanelOptionData {
        id: id.to_string(),
        title,
        subtitle: Some(subtitle),
        command: None,
        disabled: true,
        selected: false,
        group: None,
        panel: None,
        prefill: None,
        count: None,
    }
}

fn format_order_title(content: &ContentPack, order: &str) -> Option<String> {
    let token = order.split([' ', ':']).next().filter(|s| !s.is_empty())?;
    Some(
        content
            .render_message(&format!("party.directive.{token}.title"), &[])
            .unwrap_or_else(|| title_case(token)),
    )
}

pub(crate) fn living_follower_ids(state: &WorldState, content: &ContentPack) -> Vec<String> {
    state
        .relations
        .relationships
        .iter()
        .filter(|(actor_id, relationship)| {
            (relationship.follows_player || relationship.stance == ActorStance::Allied)
                && actor_id.as_str() != content.settings.combat.player_actor_id
                && !state.actor_is_offstage(content, actor_id)
                && !state.actor_is_defeated(actor_id, &content.settings.combat.health_stat_id)
        })
        .map(|(actor_id, _)| actor_id.clone())
        .collect()
}
