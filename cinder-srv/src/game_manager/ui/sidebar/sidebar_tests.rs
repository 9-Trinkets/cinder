use super::*;
use crate::game_manager::ui::PartyMember;
use cinder_core::content::types::{ItemStorageTarget, LevelDefinition, SkillDefinition, SkillKind};
use cinder_core::engine::runtime::CinderRuntime;
use cinder_core::engine::state::{ActorStance, WorldState};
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

    assert_eq!(
        party::living_follower_ids(&state, &content),
        vec![living_id]
    );
}

#[test]
fn allied_actors_not_following_player_are_included_in_living_followers() {
    let content = minimal_test_pack();
    let ally_id = content.actors[0].id.clone();
    let mut state = WorldState::new(&content);
    state.set_stance(&ally_id, ActorStance::Allied);
    state.set_follows_player(&ally_id, false);

    assert_eq!(party::living_follower_ids(&state, &content), vec![ally_id]);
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
        title: None,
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
        title: None,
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
        title: None,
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
            std::collections::BTreeMap::from([("weapon".to_string(), "iron-sword".to_string())]),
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
        granted_on_awakening: true,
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
fn build_current_room_items_groups_variant_items() {
    let content = crate::game_manager::ui::test_pack::variant_items_pack();

    let mut state = WorldState::new(&content);
    let room_id = state.current_room_id.clone();
    for id in ["mite_husk_a", "mite_husk_b", "stalker_husk_a"] {
        state.add_item_to_storage(id, ItemStorageTarget::CurrentRoom, &room_id);
    }

    let items = build_current_room_items(&content, &state, &room_id);
    assert_eq!(items.len(), 2);
    let mite_group = items.iter().find(|i| i.label == "Slime Mite Husk").unwrap();
    assert_eq!(mite_group.count, 2);
    assert_eq!(mite_group.items.len(), 2);

    let stalker_item = items
        .iter()
        .find(|i| i.label == "Slime Stalker Husk")
        .unwrap();
    assert_eq!(stalker_item.count, 1);
    assert_eq!(stalker_item.items.len(), 0);
}

#[test]
fn party_panels_nest_member_order_and_items_with_give_only_for_three_plus_party() {
    use crate::game_manager::ui::test_pack::{test_inventory_item, test_party_member};

    let mut content = minimal_test_pack();
    content.settings.ensure_player_party().directives =
        vec!["follow".to_string(), "guard".to_string()];
    let state = WorldState::new(&content);

    let mut zayd = test_party_member("zayd", "Zayd");
    zayd.equipped_items
        .push(crate::game_manager::ui::EquippedItem {
            slot: "weapon".to_string(),
            label: "iron blade".to_string(),
            id: Some("iron_blade".to_string()),
        });
    zayd.inventory
        .push(test_inventory_item("potion", "potion", 1));
    let bess = test_party_member("bess", "Bess");

    let one_panels = build_party_order_panels(&content, &state, std::slice::from_ref(&zayd));
    assert_eq!(
        one_panels["party"][0].panel.as_deref(),
        Some("party-member:zayd")
    );
    let member_menu: Vec<&str> = one_panels["party-member:zayd"]
        .iter()
        .map(|o| o.title.as_str())
        .collect();
    assert_eq!(member_menu, vec!["Order", "Equipment", "Items"]);
    assert_eq!(
        one_panels["party-equipment:zayd"][0].group.as_deref(),
        Some("equipped")
    );
    assert!(
        !one_panels["party-items:zayd"]
            .iter()
            .any(|o| o.id.contains("iron_blade"))
    );
    let one_actions: Vec<&str> = one_panels["party-item:zayd:potion"]
        .iter()
        .map(|o| o.title.as_str())
        .collect();
    assert_eq!(one_actions, vec!["Take"]);

    let two_panels = build_party_order_panels(&content, &state, &[zayd, bess]);
    let two_actions: Vec<(&str, Option<&str>)> = two_panels["party-item:zayd:potion"]
        .iter()
        .map(|o| (o.title.as_str(), o.command.as_deref()))
        .collect();
    assert_eq!(
        two_actions,
        vec![
            ("Take", Some("take potion from zayd")),
            ("Give", Some("give potion from zayd to bess")),
        ]
    );
}

#[test]
fn party_member_hp_max_includes_equipped_hp_bonus_and_never_exceeds_max() {
    let mut pack = cinder_core::content::loader::load_named_pack("lyra", None).expect("lyra pack");
    let ally_id = "elda";
    if let Some(elda) = pack.actors.iter_mut().find(|a| a.id == ally_id) {
        elda.title = Some("Guild Advisor".to_string());
    }
    let mut state = WorldState::new(&pack);
    state.set_follows_player(ally_id, true);
    state
        .inventory
        .actor_equipment
        .entry(ally_id.to_string())
        .or_default()
        .insert("armor".to_string(), "guild_tunic".to_string());
    state
        .adjust_actor_stat(&pack, ally_id, "hp", 100)
        .expect("heal ally");

    let runtime = CinderRuntime::from_state(pack.clone(), state.clone(), false).unwrap();
    let member = build_party_members(&runtime, &state, &pack)
        .into_iter()
        .find(|m| m.id == ally_id)
        .expect("ally member");
    let base_max = state.actor_stat_maximum(&pack, ally_id, "hp") as u32;
    assert_eq!(member.hp_max, base_max + 5);
    assert_eq!(member.hp, member.hp_max);
    assert_eq!(member.title.as_deref(), Some("Guild Advisor"));
}
