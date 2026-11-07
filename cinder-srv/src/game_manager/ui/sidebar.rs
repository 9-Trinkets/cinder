use cinder_core::content::types::ContentPack;
use cinder_core::engine::runtime::CinderRuntime;
use cinder_core::engine::state::{ActorStance, WorldState};

use super::panels::item_group_heading;
use super::{
    EquippedItem, InventoryItem, PanelOptionData, PartyMember, PartySkill, PlayerSkillItem,
    PlayerStatus, StatValue,
};
use std::collections::{BTreeMap, BTreeSet};

pub(super) fn build_player_skills(
    state: &WorldState,
    content: &ContentPack,
) -> Vec<PlayerSkillItem> {
    let player_id = &content.settings.combat.player_actor_id;
    let Some(skills_set) = state.combat.actor_skills.get(player_id) else {
        return Vec::new();
    };

    let mut result = Vec::new();
    for skill_id in skills_set {
        let Some(skill) = content.skill(skill_id) else {
            continue;
        };
        let level = state.actor_skill_level(player_id, skill_id);
        let sp = state.actor_skill_sp(player_id, skill_id);
        let thresholds = content.skill_sp_thresholds(skill_id);
        let sp_level_min =
            cinder_core::engine::skills::skill_sp_for_level_with_thresholds(level, thresholds);
        let sp_level_max =
            cinder_core::engine::skills::skill_next_level_sp_with_thresholds(level, thresholds);
        let scalar_summary = skill.format_summary(level).unwrap_or_else(|| {
            cinder_core::engine::skills::skill_scalar_summary(content, skill_id, level)
        });

        result.push(PlayerSkillItem {
            id: skill.id.clone(),
            label: skill.label.clone(),
            kind: skill.kind,
            level,
            sp,
            sp_level_min,
            sp_level_max,
            scalar_summary,
        });
    }

    result.sort_by(|a, b| a.label.cmp(&b.label));
    result
}

/// The player's progress toward the next level. XP/level are per-actor now:
/// `actor_xp` holds progress toward the *next* level (reset past each
/// threshold on level-up), so `xp_max` is the threshold at the player's own
/// current level. A missing threshold means the actor is at max level
/// (xp_max == 0).
pub(super) fn xp_progress(state: &WorldState, content: &ContentPack) -> (u32, u32, u32) {
    let player_id = &content.settings.combat.player_actor_id;
    let level = state.actor_level(player_id);
    let xp = state.actor_xp(player_id);
    let xp_max = content
        .xp_required_for_next_level(player_id, level)
        .unwrap_or(0);
    (level, xp, xp_max)
}

pub(super) fn build_player_status(state: &WorldState, content: &ContentPack) -> PlayerStatus {
    let player_id = &content.settings.combat.player_actor_id;
    let health_stat = &content.settings.combat.health_stat_id;
    let hp = state
        .effective_actor_stat(content, player_id, health_stat)
        .max(0) as u32;
    let hp_max = state
        .effective_actor_stat_maximum(content, player_id, health_stat)
        .max(0) as u32;
    let has_mp = content.stats.actor.contains_key("mp");
    let (mp, mp_max) = if has_mp {
        (
            Some(state.effective_actor_stat(content, player_id, "mp").max(0) as u32),
            Some(
                state
                    .effective_actor_stat_maximum(content, player_id, "mp")
                    .max(0) as u32,
            ),
        )
    } else {
        (None, None)
    };
    let mut stats = content
        .stats
        .actor
        .iter()
        .filter(|(stat_id, _)| *stat_id != health_stat && (stat_id.as_str() != "mp" || !has_mp))
        .map(|(stat_id, _)| StatValue {
            id: stat_id.clone(),
            value: state.effective_actor_stat(content, player_id, stat_id),
        })
        .collect::<Vec<_>>();
    stats.sort_by(|a, b| a.id.cmp(&b.id));
    let (level, xp, xp_max) = xp_progress(state, content);
    let attack = if !content.settings.combat.attack_stat_id.is_empty() {
        Some(state.actor_combat_attack(content, player_id))
    } else {
        None
    };
    let defense = if !content.settings.combat.defense_stat_id.is_empty() {
        Some(state.actor_combat_defense(content, player_id))
    } else {
        None
    };
    PlayerStatus {
        hp,
        hp_max,
        mp,
        mp_max,
        attack,
        defense,
        stats,
        level,
        xp,
        xp_max,
        level_label: content.settings.combat.level_label.clone(),
        xp_label: content.settings.combat.xp_label.clone(),
    }
}

pub(super) fn build_party_members(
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
            let hp = state.actor_stat(&actor_id, health_stat).max(0) as u32;
            let hp_max = state
                .actor_stat_maximum(content, &actor_id, health_stat)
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
                        usable: false,
                        items: Vec::new(),
                    }
                })
                .collect::<Vec<_>>();
            inventory.sort_by(|a, b| a.label.cmp(&b.label));
            let inventory = group_numbered_inventory_items(inventory);
            let in_room = state.actor_is_in_room(content, &actor_id, &state.current_room_id);
            let mut skills_set = state
                .combat
                .actor_skills
                .get(&actor_id)
                .cloned()
                .unwrap_or_default();
            if cinder_core::engine::reducer::combat::offscreen_comms::actor_can_use_comms(
                state, &actor_id,
            ) {
                skills_set.insert("comms".to_string());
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
            PartyMember {
                id: actor_id.clone(),
                label,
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
                Some(super::msg(content, "ui.current_room", "Current room"))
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
            subtitle: Some(super::msg(content, "ui.current_room", "Current room")),
        });
    }

    targets.truncate(4);
    targets
}

pub(super) fn build_party_order_panels(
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
                    }
                }
            })
            .collect();
        panels.insert(member.order_panel.clone(), options);

        let deploy_panel_id = format!("party-order-deploy:{}", member.id);
        let deploy_options: Vec<PanelOptionData> = if deploy_targets.is_empty() {
            vec![PanelOptionData {
                id: "none".to_string(),
                title: super::msg(content, "ui.no_destinations", "No destinations available"),
                subtitle: Some(super::msg(
                    content,
                    "ui.explore_for_deploy",
                    "Explore the floor to unlock deployment positions",
                )),
                command: None,
                disabled: true,
                selected: false,
                group: None,
                panel: None,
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
                    }
                })
                .collect()
        };
        panels.insert(deploy_panel_id, deploy_options);
    }

    panels
}

fn living_follower_ids(state: &WorldState, content: &ContentPack) -> Vec<String> {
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

pub(super) fn build_equipped_items_from_map(
    equipment: &std::collections::BTreeMap<String, String>,
    content: &ContentPack,
) -> Vec<EquippedItem> {
    // A multi-slot item (e.g. a two-hand weapon) is listed once, with its
    // slots joined in the pack's declared order.
    let declared = &content.settings.equipment_slots;
    let slot_rank = |slot: &str| {
        declared
            .iter()
            .position(|declared_slot| declared_slot == slot)
            .unwrap_or(usize::MAX)
    };
    let mut slot_by_item: std::collections::BTreeMap<&str, Vec<&str>> =
        std::collections::BTreeMap::new();
    for (slot, item_id) in equipment {
        slot_by_item.entry(item_id).or_default().push(slot);
    }
    let mut items: Vec<EquippedItem> = slot_by_item
        .into_iter()
        .map(|(item_id, mut slots)| {
            slots.sort_by_key(|slot| slot_rank(slot));
            let label = content.item_label(item_id).to_string();
            EquippedItem {
                slot: slots.join("+"),
                label,
                id: Some(item_id.to_string()),
            }
        })
        .collect();
    items.sort_by_key(|item| {
        item.slot
            .split('+')
            .map(slot_rank)
            .min()
            .unwrap_or(usize::MAX)
    });
    items
}

pub(super) fn build_equipped_items(state: &WorldState, content: &ContentPack) -> Vec<EquippedItem> {
    build_equipped_items_from_map(&state.inventory.equipment, content)
}

pub(super) fn build_inventory(
    runtime: &CinderRuntime,
    content: &ContentPack,
) -> Vec<InventoryItem> {
    let mut inventory = runtime
        .inventory_items()
        .unwrap_or_default()
        .into_iter()
        .map(|(id, count)| {
            let label = content.item_label(&id).to_string();
            let usable = content
                .item(&id)
                .is_some_and(|item| !item.use_hook.is_empty());
            InventoryItem {
                label,
                count,
                group: item_group_heading(content, &id),
                id: Some(id),
                usable,
                items: Vec::new(),
            }
        })
        .collect::<Vec<_>>();
    inventory.sort_by(|left, right| left.label.cmp(&right.label));
    group_numbered_inventory_items(inventory)
}

pub(super) fn build_current_room_items(
    content: &ContentPack,
    state: &WorldState,
    current_room_id: &str,
) -> Vec<InventoryItem> {
    let items = state
        .loose_room_items(current_room_id)
        .into_iter()
        .filter(|(item_id, _)| content.item(item_id).is_none_or(|item| item.is_takeable()))
        .chain(
            state
                .takeable_feature_items(content, current_room_id)
                .into_iter()
                .map(|(_, item_id, count)| (item_id, count)),
        )
        .map(|(item_id, count)| {
            let label = content.item_label(&item_id).to_string();
            InventoryItem {
                label,
                count,
                group: item_group_heading(content, &item_id),
                id: Some(item_id.clone()),
                usable: false,
                items: Vec::new(),
            }
        })
        .collect::<Vec<_>>();
    group_numbered_inventory_items(items)
}

pub(super) fn group_numbered_inventory_items(items: Vec<InventoryItem>) -> Vec<InventoryItem> {
    let mut groups: BTreeMap<(Option<String>, String), Vec<InventoryItem>> = BTreeMap::new();
    let mut order: Vec<(Option<String>, String)> = Vec::new();

    for mut item in items {
        if let Some((base, num)) = parse_numbered_label(&item.label) {
            // Normalize sub-item label to "Base #N"
            let formatted_base = super::panels::shared::title_case(&base);
            item.label = format!("{formatted_base} #{num}");
            let key = (item.group.clone(), formatted_base);
            if !groups.contains_key(&key) {
                order.push(key.clone());
            }
            groups.entry(key).or_default().push(item);
        } else {
            let key = (item.group.clone(), item.label.clone());
            if !groups.contains_key(&key) {
                order.push(key.clone());
            }
            groups.entry(key).or_default().push(item);
        }
    }

    let mut result = Vec::new();
    for key in order {
        let group_items = groups.remove(&key).unwrap_or_default();
        if group_items.len() > 1 {
            let total_count: u32 = group_items.iter().map(|i| i.count).sum();
            let base_label = key.1;
            let group = key.0;
            let first_id = group_items[0].id.clone();
            let usable = group_items.iter().any(|i| i.usable);
            result.push(InventoryItem {
                label: base_label,
                count: total_count,
                id: first_id,
                usable,
                group,
                items: group_items,
            });
        } else if let Some(single) = group_items.into_iter().next() {
            result.push(single);
        }
    }
    result
}

fn parse_numbered_label(label: &str) -> Option<(String, u32)> {
    if let Some((base, num_str)) = label.rsplit_once(" #") {
        if let Ok(num) = num_str.parse::<u32>() {
            return Some((base.to_string(), num));
        }
    }
    if let Some((base, num_str)) = label.rsplit_once('#') {
        if let Ok(num) = num_str.trim().parse::<u32>() {
            return Some((base.trim().to_string(), num));
        }
    }
    if let Some((base, num_str)) = label.rsplit_once('_') {
        if let Ok(num) = num_str.parse::<u32>() {
            let clean_base = base.replace('_', " ");
            return Some((clean_base, num));
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    use cinder_core::content::types::{
        ItemStorageTarget, LevelDefinition, SkillDefinition, SkillKind,
    };
    use cinder_core::engine::test_fixtures::minimal_test_pack;

    #[test]
    fn member_hp_max_includes_level_up_growth() {
        let mut content = minimal_test_pack();
        content.settings.combat.health_stat_id = "stamina".to_string();
        content.levels.default = vec![LevelDefinition {
            exp_required: 0,
            stat_changes: std::collections::BTreeMap::from([("stamina".to_string(), 4)]),
            ..LevelDefinition::default()
        }];
        let mut state = WorldState::new(&content);
        state.combat.actor_level.insert("blair".to_string(), 2);
        state
            .adjust_actor_stat(&content, "blair", "stamina", 4)
            .unwrap();
        state
            .adjust_actor_stat(&content, "blair", "stamina", -2)
            .unwrap();
        state.set_follows_player("blair", true);
        let runtime = CinderRuntime::new(content.clone(), false).unwrap();

        let members = build_party_members(&runtime, &state, &content);
        let blair = members
            .into_iter()
            .find(|member| member.id == "blair")
            .unwrap();

        assert_eq!(blair.level, 2);
        assert_eq!(blair.hp, 8);
        assert_eq!(blair.hp_max, 10);
    }

    #[test]
    fn defeated_followers_are_excluded_from_the_party() {
        let mut content = minimal_test_pack();
        content.settings.combat.health_stat_id = "stamina".to_string();
        let living_id = content.actors[0].id.clone();
        let defeated_id = content.actors[1].id.clone();
        let mut state = WorldState::new(&content);
        state.set_follows_player(&living_id, true);
        state.set_follows_player(&defeated_id, true);
        state
            .adjust_actor_stat(&content, &defeated_id, "stamina", -100)
            .unwrap();

        assert_eq!(living_follower_ids(&state, &content), vec![living_id]);
    }

    #[test]
    fn allied_actors_not_following_player_are_included_in_living_followers() {
        let content = minimal_test_pack();
        let ally_id = content.actors[0].id.clone();
        let mut state = WorldState::new(&content);
        state.set_stance(&ally_id, ActorStance::Allied);
        state.set_follows_player(&ally_id, false);

        assert_eq!(living_follower_ids(&state, &content), vec![ally_id]);
    }

    #[test]
    fn party_order_panels_mark_the_current_order_and_use_actor_ids() {
        let mut content = minimal_test_pack();
        content.settings.ensure_player_party().initial_orders = std::collections::BTreeMap::from([
            ("guide-a".to_string(), "follow".to_string()),
            ("guide-b".to_string(), "guard".to_string()),
        ]);
        let members = vec![PartyMember {
            id: "dark-golem-2".to_string(),
            label: "dark golem 2".to_string(),
            level: 1,
            hp: 8,
            hp_max: 8,
            order: "guard".to_string(),
            order_panel: "party-order:dark-golem-2".to_string(),
            inventory: Vec::new(),
            equipped_items: Vec::new(),
            skills: Vec::new(),
            in_room: true,
        }];

        let state = WorldState::new(&content);
        let panels = build_party_order_panels(&content, &state, &members);
        let options = &panels["party-order:dark-golem-2"];

        assert_eq!(options[0].id, "follow");
        assert_eq!(
            options[0].command.as_deref(),
            Some("order dark-golem-2 follow")
        );
        assert_eq!(options[1].id, "guard");
        assert!(options[1].selected);
        assert!(options[1].disabled);
    }

    #[test]
    fn only_conjured_allies_are_offered_the_dismiss_order() {
        let mut content = minimal_test_pack();
        content.settings.ensure_player_party().directives =
            vec!["guard".to_string(), "dismiss".to_string()];
        let mut state = WorldState::new(&content);
        let mut conjured = content.actors[0].clone();
        conjured.id = "wisp-1".to_string();
        state
            .actors
            .spawned_actors
            .insert(conjured.id.clone(), conjured);

        let member = |id: &str| PartyMember {
            id: id.to_string(),
            label: id.to_string(),
            level: 1,
            hp: 8,
            hp_max: 8,
            order: "follow".to_string(),
            order_panel: format!("party-order:{id}"),
            inventory: Vec::new(),
            equipped_items: Vec::new(),
            skills: Vec::new(),
            in_room: true,
        };
        let members = vec![member("golem-1"), member("wisp-1")];
        let panels = build_party_order_panels(&content, &state, &members);

        let golem: Vec<&str> = panels["party-order:golem-1"]
            .iter()
            .map(|o| o.id.as_str())
            .collect();
        assert_eq!(golem, vec!["guard"]);
        let wisp = panels["party-order:wisp-1"]
            .iter()
            .find(|o| o.id == "dismiss")
            .expect("the conjured wisp can be dismissed");
        assert_eq!(wisp.command.as_deref(), Some("order wisp-1 dismiss"));
    }

    #[test]
    fn party_order_deploy_creates_subpanel_with_recent_rooms() {
        let mut content = minimal_test_pack();
        let player_id = content.settings.combat.player_actor_id.clone();
        content.actors.retain(|a| a.id == player_id);
        content.settings.ensure_player_party().directives =
            vec!["guard".to_string(), "deploy".to_string()];

        let mut room_b = content.rooms[0].clone();
        room_b.id = "kitchen".to_string();
        room_b.title = "The Kitchen".to_string();
        content.rooms.push(room_b);
        cinder_core::engine::test_fixtures::rebuild_test_pack_indexes(&mut content);

        let mut state = WorldState::new(&content);
        state.current_room_id = "kitchen".to_string();
        state.player_recent_room_ids = vec!["kitchen".to_string(), "lounge".to_string()];

        let members = vec![PartyMember {
            id: "sprite".to_string(),
            label: "Sprite".to_string(),
            level: 1,
            hp: 10,
            hp_max: 10,
            order: "deploy lounge".to_string(),
            order_panel: "party-order:sprite".to_string(),
            inventory: Vec::new(),
            equipped_items: Vec::new(),
            skills: Vec::new(),
            in_room: true,
        }];

        let panels = build_party_order_panels(&content, &state, &members);
        let main_options = &panels["party-order:sprite"];
        let deploy_opt = main_options.iter().find(|o| o.id == "deploy").unwrap();
        assert!(deploy_opt.selected);
        assert!(!deploy_opt.disabled);
        assert_eq!(
            deploy_opt.panel.as_deref(),
            Some("party-order-deploy:sprite")
        );
        assert_eq!(deploy_opt.command, None);

        let deploy_subpanel = &panels["party-order-deploy:sprite"];
        assert_eq!(deploy_subpanel.len(), 2);

        let lounge_opt = deploy_subpanel.iter().find(|o| o.id == "lounge").unwrap();
        assert_eq!(
            lounge_opt.command.as_deref(),
            Some("order sprite deploy lounge")
        );
        assert!(lounge_opt.selected);
        assert!(lounge_opt.disabled);

        let kitchen_opt = deploy_subpanel.iter().find(|o| o.id == "kitchen").unwrap();
        assert_eq!(kitchen_opt.title, "The Kitchen");
        assert_eq!(kitchen_opt.subtitle.as_deref(), Some("Current room"));
        assert!(!kitchen_opt.selected);
    }

    #[test]
    fn build_current_room_items_excludes_trace_marks() {
        let mut content = minimal_test_pack();
        content.items.extend([
            cinder_core::content::types::ItemDefinition {
                id: "sigil".to_string(),
                label: "sigil".to_string(),
                trace_mark: true,
                ..Default::default()
            },
            cinder_core::content::types::ItemDefinition {
                id: "scroll".to_string(),
                label: "scroll".to_string(),
                ..Default::default()
            },
        ]);
        let mut state = WorldState::new(&content);
        let room_id = state.current_room_id.clone();
        state.add_item_to_storage(
            "sigil",
            cinder_core::content::types::ItemStorageTarget::CurrentRoom,
            &room_id,
        );
        state.add_item_to_storage(
            "scroll",
            cinder_core::content::types::ItemStorageTarget::CurrentRoom,
            &room_id,
        );

        let items = build_current_room_items(&content, &state, &room_id);
        assert_eq!(items.len(), 1);
        assert_eq!(items[0].id.as_deref(), Some("scroll"));
    }

    #[test]
    fn build_party_members_includes_inventory_and_equipment() {
        let mut content = minimal_test_pack();
        content.settings.equipment_slots =
            std::collections::BTreeSet::from(["weapon".to_string(), "ring".to_string()]);
        content.items.extend([
            cinder_core::content::types::ItemDefinition {
                id: "iron-sword".to_string(),
                label: "iron sword".to_string(),
                equip_slots: vec!["weapon".to_string()],
                ..Default::default()
            },
            cinder_core::content::types::ItemDefinition {
                id: "herb".to_string(),
                label: "green herb".to_string(),
                ..Default::default()
            },
        ]);
        let mut state = WorldState::new(&content);
        let follower_id = "companion-1";
        state.set_follows_player(follower_id, true);
        state.actor_add_item(follower_id, "herb");
        state.actor_add_item(follower_id, "herb");
        if let Some(equip) = state.inventory.actor_equipment.get_mut(follower_id) {
            equip.insert("weapon".to_string(), "iron-sword".to_string());
        } else {
            state.inventory.actor_equipment.insert(
                follower_id.to_string(),
                std::collections::BTreeMap::from([(
                    "weapon".to_string(),
                    "iron-sword".to_string(),
                )]),
            );
        }

        let runtime = CinderRuntime::new(content.clone(), false).unwrap();
        let members = build_party_members(&runtime, &state, &content);
        let companion = members.into_iter().find(|m| m.id == follower_id).unwrap();
        assert_eq!(companion.inventory.len(), 1);
        assert_eq!(companion.inventory[0].label, "green herb");
        assert_eq!(companion.inventory[0].count, 2);
        assert_eq!(companion.inventory[0].id.as_deref(), Some("herb"));
        assert_eq!(companion.equipped_items.len(), 1);
        assert_eq!(companion.equipped_items[0].slot, "weapon");
        assert_eq!(companion.equipped_items[0].label, "iron sword");
        assert_eq!(
            companion.equipped_items[0].id.as_deref(),
            Some("iron-sword")
        );
    }

    #[test]
    fn build_party_members_resolves_owned_skills_from_content() {
        let mut content = minimal_test_pack();
        content.skills.skills.extend([
            SkillDefinition {
                id: "field-medicine".to_string(),
                label: "Field Medicine".to_string(),
                kind: Some(SkillKind::Heal),
                ..SkillDefinition::default()
            },
            SkillDefinition {
                id: "shield-wall".to_string(),
                label: "Shield Wall".to_string(),
                kind: Some(SkillKind::Defend),
                ..SkillDefinition::default()
            },
        ]);
        content.skill_index.insert(
            "field-medicine".to_string(),
            content.skills.skills.len() - 2,
        );
        content
            .skill_index
            .insert("shield-wall".to_string(), content.skills.skills.len() - 1);

        let follower_id = "companion-1";
        let mut state = WorldState::new(&content);
        state.set_follows_player(follower_id, true);
        state.combat.actor_skills.insert(
            follower_id.to_string(),
            std::collections::BTreeSet::from([
                "field-medicine".to_string(),
                "missing-skill".to_string(),
                "shield-wall".to_string(),
            ]),
        );

        let runtime = CinderRuntime::new(content.clone(), false).unwrap();
        let member = build_party_members(&runtime, &state, &content)
            .into_iter()
            .find(|member| member.id == follower_id)
            .unwrap();

        assert_eq!(member.skills.len(), 2);
        assert_eq!(member.skills[0].id, "field-medicine");
        assert_eq!(member.skills[0].label, "Field Medicine");
        assert_eq!(member.skills[0].kind, Some(SkillKind::Heal));
        assert_eq!(member.skills[1].id, "shield-wall");
        assert_eq!(member.skills[1].kind, Some(SkillKind::Defend));
    }

    #[test]
    fn build_party_members_includes_comms_skill_for_awakened_member() {
        let mut content = minimal_test_pack();
        content.skills.skills.push(SkillDefinition {
            id: "comms".to_string(),
            label: "Comms".to_string(),
            kind: Some(SkillKind::Support),
            ..SkillDefinition::default()
        });
        content
            .skill_index
            .insert("comms".to_string(), content.skills.skills.len() - 1);

        let follower_id = "companion-1";
        let mut state = WorldState::new(&content);
        state.set_follows_player(follower_id, true);
        state.set_transformation_applied(follower_id, "awakening");

        let runtime = CinderRuntime::new(content.clone(), false).unwrap();
        let member = build_party_members(&runtime, &state, &content)
            .into_iter()
            .find(|member| member.id == follower_id)
            .unwrap();

        let comms_skill = member.skills.iter().find(|s| s.id == "comms");
        assert!(
            comms_skill.is_some(),
            "Awakened member must show comms skill in sidebar"
        );
        assert_eq!(comms_skill.unwrap().label, "Comms");
        assert_eq!(comms_skill.unwrap().kind, Some(SkillKind::Support));
    }

    #[test]
    fn build_current_room_items_groups_dynamic_husks() {
        let content = minimal_test_pack();
        let mut state = WorldState::new(&content);
        let room_id = state.current_room_id.clone();
        state.add_item_to_storage(
            "slime_mite_husk_1",
            ItemStorageTarget::CurrentRoom,
            &room_id,
        );
        state.add_item_to_storage(
            "slime_mite_husk_2",
            ItemStorageTarget::CurrentRoom,
            &room_id,
        );
        state.add_item_to_storage(
            "slime_stalker_husk_1",
            ItemStorageTarget::CurrentRoom,
            &room_id,
        );

        let items = build_current_room_items(&content, &state, &room_id);
        assert_eq!(items.len(), 2);
        let mite_group = items.iter().find(|i| i.label == "Slime Mite Husk").unwrap();
        assert_eq!(mite_group.count, 2);
        assert_eq!(mite_group.items.len(), 2);
        assert_eq!(mite_group.items[0].label, "Slime Mite Husk #1");
        assert_eq!(mite_group.items[1].label, "Slime Mite Husk #2");

        let stalker_item = items
            .iter()
            .find(|i| i.label == "Slime Stalker Husk #1")
            .unwrap();
        assert_eq!(stalker_item.count, 1);
        assert_eq!(stalker_item.items.len(), 0);
    }
}
