use super::super::PanelOptionGroups;
use super::super::test_pack::{ctx_of, test_inventory_item, test_party_member};
use super::*;
use cinder_core::content::types::{
    ActionAvailability, ActionDefinition, ActionPlayerCommand, ActionSurface, ActionUi,
    CommandEffect, ItemDefinition, MapDefinition, MapRoomDefinition, PanelConfig, PanelDataSource,
    PanelSelectAction, PlayerCommandTargetMode,
};
use cinder_core::engine::runtime::CinderRuntime;
use cinder_core::engine::state::{ActorStance, WorldState};
use cinder_core::engine::test_fixtures::{minimal_test_pack, rebuild_test_pack_indexes};

#[test]
fn bar_shows_actions_that_are_bar_only_even_when_not_typed_command() {
    let mut content = minimal_test_pack();
    content.actions = vec![
        ActionDefinition {
            id: "look".to_string(),
            player_enabled: true,
            ui: ActionUi {
                surfaces: vec![ActionSurface::Bar],
                ..ActionUi::default()
            },
            ..ActionDefinition::default()
        },
        ActionDefinition {
            id: "follow".to_string(),
            player_enabled: false,
            ui: ActionUi {
                surfaces: vec![ActionSurface::Bar],
                ..ActionUi::default()
            },
            available: ActionAvailability::default(),
            ..ActionDefinition::default()
        },
    ];
    rebuild_test_pack_indexes(&mut content);
    let state = WorldState::new(&content);

    let (bar, _) = build_action_bar_and_take(&content, &state);
    let ids: Vec<&str> = bar.iter().map(|action| action.id.as_str()).collect();
    assert!(ids.contains(&"look"));
    assert!(ids.contains(&"follow"));
}

#[test]
fn action_bar_shortcuts_are_sequential_and_hide_actor_actions_in_empty_rooms() {
    let mut content = minimal_test_pack();
    let bar_action = |id: &str,
                      order: usize,
                      target_mode: PlayerCommandTargetMode,
                      effects: Vec<CommandEffect>,
                      data_source: Option<PanelDataSource>| ActionDefinition {
        id: id.to_string(),
        label: id.to_string(),
        player_enabled: true,
        effects,
        player_command: Some(ActionPlayerCommand {
            target_mode,
            ..Default::default()
        }),
        ui: ActionUi {
            surfaces: vec![ActionSurface::Bar],
            order,
            shortcut: Some(order as u8),
            panel_config: data_source.map(|ds| PanelConfig {
                title: id.to_string(),
                data_source: ds,
                on_select: PanelSelectAction::ExecuteCommand,
                ..Default::default()
            }),
            ..ActionUi::default()
        },
        ..ActionDefinition::default()
    };
    content.actions = vec![
        bar_action("look", 1, PlayerCommandTargetMode::None, vec![], None),
        bar_action("move", 2, PlayerCommandTargetMode::None, vec![], None),
        bar_action(
            "attack",
            3,
            PlayerCommandTargetMode::ActorReference,
            vec![CommandEffect::AttackTarget],
            Some(PanelDataSource::ActorsInRoom),
        ),
        bar_action(
            "speak",
            4,
            PlayerCommandTargetMode::ActorReference,
            vec![],
            Some(PanelDataSource::ActorsInRoom),
        ),
    ];
    if let Some(blair) = content.actors.iter_mut().find(|a| a.id == "blair") {
        blair.attackable = true;
    }
    rebuild_test_pack_indexes(&mut content);

    let mut state = WorldState::new(&content);
    state.set_stance("blair", ActorStance::Hostile);
    let (bar, _, _) = build_action_bar_items(&content, &state, &[]);
    let ids: Vec<&str> = bar.iter().map(|a| a.id.as_str()).collect();
    assert_eq!(ids, vec!["look", "move", "attack", "speak"]);
    for (idx, action) in bar.iter().enumerate() {
        assert_eq!(action.shortcut, Some((idx + 1) as u8));
    }

    // Move the attackable enemy out while leaving non-attackable NPC `casey`:
    // attack hides while speak remains available.
    state.set_actor_room("blair", "kitchen");
    let (npc_bar, _, _) = build_action_bar_items(&content, &state, &[]);
    let npc_ids: Vec<&str> = npc_bar.iter().map(|a| a.id.as_str()).collect();
    assert_eq!(npc_ids, vec!["look", "move", "speak"]);

    // Move to a room with no other actors: attack and speak hide cleanly.
    state.current_room_id = "empty_room".to_string();
    let (empty_bar, _, _) = build_action_bar_items(&content, &state, &[]);
    let empty_ids: Vec<&str> = empty_bar.iter().map(|a| a.id.as_str()).collect();
    assert_eq!(empty_ids, vec!["look", "move"]);
    assert_eq!(empty_bar[0].shortcut, Some(1));
    assert_eq!(empty_bar[1].shortcut, Some(2));
}

#[test]
fn ranged_action_surfaces_cooldown_badge_while_target_is_in_range_and_hides_on_defeat() {
    let mut content = minimal_test_pack();
    content.settings.combat.health_stat_id = "stamina".to_string();
    content.maps.push(MapDefinition {
        id: "tower".to_string(),
        rooms: vec![
            MapRoomDefinition {
                room_id: "lounge".to_string(),
                x: 0.0,
                y: 0.0,
                has_stairs: None,
            },
            MapRoomDefinition {
                room_id: "kitchen".to_string(),
                x: 1.0,
                y: 0.0,
                has_stairs: None,
            },
        ],
        ..Default::default()
    });
    content.actions.push(ActionDefinition {
        id: "snipe".to_string(),
        label: "Snipe".to_string(),
        player_enabled: true,
        player_command: Some(ActionPlayerCommand {
            target_mode: PlayerCommandTargetMode::RangedActorReference,
            ..Default::default()
        }),
        ui: ActionUi {
            surfaces: vec![ActionSurface::Bar],
            panel_config: Some(PanelConfig {
                title: "Snipe".to_string(),
                data_source: PanelDataSource::RangedTargets,
                on_select: PanelSelectAction::ExecuteCommand,
                ..Default::default()
            }),
            ..ActionUi::default()
        },
        ..ActionDefinition::default()
    });
    rebuild_test_pack_indexes(&mut content);

    let mut state = WorldState::new(&content);
    state.current_room_id = "lounge".to_string();

    // No hostile on the minimap -> hidden.
    let (empty_bar, _, _) = build_action_bar_items(&content, &state, &[]);
    assert!(!empty_bar.iter().any(|a| a.id == "snipe"));

    // Hostile enters mapped room -> visible, no cooldown.
    state.set_stance("casey", ActorStance::Hostile);
    state.set_actor_room("casey", "kitchen");
    let (bar, _, _) = build_action_bar_items(&content, &state, &[]);
    let snipe = bar.iter().find(|a| a.id == "snipe").expect("snipe visible");
    assert_eq!(snipe.cooldown_remaining, None);

    // Put snipe on 2-turn cooldown -> stays visible with badge.
    state.set_action_cooldown("snipe", 2);
    let (cd_bar, _, _) = build_action_bar_items(&content, &state, &[]);
    let cd_snipe = cd_bar
        .iter()
        .find(|a| a.id == "snipe")
        .expect("snipe stays visible during cooldown");
    assert_eq!(cd_snipe.cooldown_remaining, Some(2));

    // Defeat the hostile -> snipe hides immediately.
    let _ = state.adjust_actor_stat(&content, "casey", "stamina", -100);
    let (post_bar, _, _) = build_action_bar_items(&content, &state, &[]);
    assert!(!post_bar.iter().any(|a| a.id == "snipe"));
}

#[test]
fn give_surfaces_in_overflow_above_drop_and_excludes_distant_companions() {
    let mut content = minimal_test_pack();
    content.actions.extend([
        ActionDefinition {
            id: "drop".to_string(),
            player_enabled: true,
            ..ActionDefinition::default()
        },
        ActionDefinition {
            id: "take".to_string(),
            player_enabled: true,
            ..ActionDefinition::default()
        },
    ]);
    content.items.push(ItemDefinition {
        id: "potion".to_string(),
        label: "potion".to_string(),
        ..ItemDefinition::default()
    });
    let mut state = WorldState::new(&content);
    state.add_item("potion");

    let zayd = test_party_member("zayd", "Zayd");
    let bess = test_party_member("bess", "Bess");
    let runtime = CinderRuntime::new(content.clone(), false).unwrap();
    let drop_opts = build_drop_panel_options(&content, &state);

    // No party -> no give.
    let (_, _, give_empty) = build_action_bar_items(&content, &state, &[]);
    assert!(give_empty.is_empty());

    // Distant companion -> neither take nor give.
    let mut distant = test_party_member("zayd", "Zayd");
    distant.in_room = false;
    distant
        .inventory
        .push(test_inventory_item("torch", "torch", 1));
    let (_, take_far, give_far) = build_action_bar_items(&content, &state, &[distant]);
    assert!(take_far.is_empty());
    assert!(give_far.is_empty());

    // Companion in room -> give directly above drop in overflow.
    let (bar, _, give_opts) = build_action_bar_items(&content, &state, std::slice::from_ref(&zayd));
    assert!(!bar.iter().any(|a| a.id == "give"));
    assert_eq!(give_opts[0].command.as_deref(), Some("give potion to zayd"));

    let overflow = build_overflow_actions(
        &ctx_of(&runtime, &content, &state),
        &[],
        &PanelOptionGroups {
            give: give_opts,
            drop: drop_opts,
            ..Default::default()
        },
    )
    .unwrap();
    let give_idx = overflow.iter().position(|a| a.id == "give").unwrap();
    let drop_idx = overflow.iter().position(|a| a.id == "drop").unwrap();
    assert_eq!(overflow[give_idx].group, "items");
    assert_eq!(give_idx + 1, drop_idx);

    // Multiple companions -> single item entry (no combinatorial explosion).
    let (_, _, multi_opts) = build_action_bar_items(&content, &state, &[zayd, bess]);
    assert_eq!(multi_opts.len(), 1);
    assert_eq!(multi_opts[0].command, None);
}

#[test]
fn items_section_orders_take_use_give_drop_and_surfaces_companion_items() {
    let mut content = minimal_test_pack();
    content.actions.push(ActionDefinition {
        id: "take".to_string(),
        player_enabled: true,
        ..ActionDefinition::default()
    });
    content.items.push(ItemDefinition {
        id: "potion".to_string(),
        label: "potion".to_string(),
        ..ItemDefinition::default()
    });
    let mut state = WorldState::new(&content);
    state.add_item("potion");

    let mut zayd = test_party_member("zayd", "Zayd");
    zayd.inventory
        .push(test_inventory_item("torch", "torch", 1));

    let (bar, take_opts, give_opts) = build_action_bar_items(&content, &state, &[zayd]);
    assert!(!bar.iter().any(|a| a.id == "take" || a.id == "give"));
    assert_eq!(
        take_opts[0].command.as_deref(),
        Some("take torch from zayd")
    );
    assert_eq!(take_opts[0].subtitle.as_deref(), Some("From Zayd"));

    let use_opts = vec![PanelOptionData {
        id: "potion".to_string(),
        title: "Potion".to_string(),
        subtitle: None,
        command: Some("use potion".to_string()),
        disabled: false,
        selected: false,
        group: None,
        panel: None,
        prefill: None,
        count: None,
    }];
    let drop_opts = build_drop_panel_options(&content, &state);
    let runtime = CinderRuntime::new(content.clone(), false).unwrap();
    let overflow = build_overflow_actions(
        &ctx_of(&runtime, &content, &state),
        &[],
        &PanelOptionGroups {
            take: take_opts,
            use_item: use_opts,
            give: give_opts,
            drop: drop_opts,
            ..Default::default()
        },
    )
    .unwrap();

    let pos = |id: &str| overflow.iter().position(|a| a.id == id).unwrap();
    assert!(pos("take") < pos("use"));
    assert!(pos("use") < pos("give"));
    assert!(pos("give") < pos("drop"));
}

#[test]
fn give_and_drop_surface_extra_inventory_copies_of_equipped_gear() {
    let mut content = minimal_test_pack();
    content.actions.push(ActionDefinition {
        id: "drop".to_string(),
        player_enabled: true,
        ..ActionDefinition::default()
    });
    content.settings.equipment_slots = ["chest".to_string()].into_iter().collect();
    content.items.push(ItemDefinition {
        id: "leaf-plate".to_string(),
        label: "leaf plate".to_string(),
        equip_slots: vec!["chest".to_string()],
        ..ItemDefinition::default()
    });

    let mut state = WorldState::new(&content);
    state
        .inventory
        .equipment
        .insert("chest".to_string(), "leaf-plate".to_string());
    state.add_item("leaf-plate");
    let zayd = test_party_member("zayd", "Zayd");

    let (_, _, give_opts) = build_action_bar_items(&content, &state, std::slice::from_ref(&zayd));
    assert_eq!(give_opts.len(), 1);
    assert_eq!(build_drop_panel_options(&content, &state).len(), 1);

    state.remove_item("leaf-plate");
    let (_, _, give_empty) = build_action_bar_items(&content, &state, &[zayd]);
    assert!(give_empty.is_empty());
    assert!(build_drop_panel_options(&content, &state).is_empty());
}

#[test]
fn snapshot_surfaces_pending_transition_and_cast_panel_options() {
    use cinder_core::content::types::{
        ActionPlayerInput, DungeonSettingsDefinition, SkillCastDefinition, SkillDefinition,
        SkillKind, SkillTargetMode, StatDefinition,
    };

    let mut pack = minimal_test_pack();
    pack.settings.combat.health_stat_id = "hp".to_string();
    for stat in ["hp", "mp"] {
        pack.stats.actor.insert(
            stat.to_string(),
            StatDefinition {
                default: 20,
                min: Some(0),
                max: Some(100),
                time_step_minutes: None,
            },
        );
    }
    let room_id = pack.opening.start_room_id.clone();
    for actor in &mut pack.actors {
        actor.room_id = room_id.clone();
        actor.attackable = true;
    }
    pack.settings.dungeon = Some(DungeonSettingsDefinition {
        hub_room_id: room_id,
        transition_heading: Some("Entering Floor {floor}".to_string()),
        transition_subtitle: Some("The maze awaits.".to_string()),
        ..Default::default()
    });
    pack.skills.skills.push(SkillDefinition {
        id: "mend".to_string(),
        label: "Mend".to_string(),
        kind: Some(SkillKind::Heal),
        target: Some(SkillTargetMode::SelfActor),
        cast: Some(SkillCastDefinition {
            cost_stat: "mp".to_string(),
            cost: 4,
            heal_param: Some("heal".to_string()),
            ..Default::default()
        }),
        ..Default::default()
    });
    pack.skills.skills.push(SkillDefinition {
        id: "flame_edge".to_string(),
        label: "Flame Edge".to_string(),
        kind: Some(SkillKind::Attack),
        target: Some(SkillTargetMode::SingleEnemy),
        cast: Some(SkillCastDefinition {
            cost_stat: "mp".to_string(),
            cost: 4,
            damage_kind: Some("fire".to_string()),
            base_power: 4,
            ..Default::default()
        }),
        ..Default::default()
    });
    pack.skills.skills.push(SkillDefinition {
        id: "tempest_arc".to_string(),
        label: "Tempest Arc".to_string(),
        kind: Some(SkillKind::Spell),
        target: Some(SkillTargetMode::AllEnemies),
        cast: Some(SkillCastDefinition {
            cost_stat: "mp".to_string(),
            cost: 8,
            damage_kind: Some("arcane".to_string()),
            base_power: 6,
            ..Default::default()
        }),
        ..Default::default()
    });
    pack.actions.push(ActionDefinition {
        id: "cast".to_string(),
        command: "cast".to_string(),
        label: "Cast".to_string(),
        phrases: vec!["cast".to_string()],
        player_enabled: true,
        effects: vec![CommandEffect::CastSkill],
        player_command: Some(ActionPlayerCommand {
            input: Some(ActionPlayerInput { required: false }),
            ..Default::default()
        }),
        ui: ActionUi {
            surfaces: vec![ActionSurface::Bar],
            panel_config: Some(PanelConfig {
                title: "Cast".to_string(),
                data_source: PanelDataSource::CastableSkills,
                ..Default::default()
            }),
            ..Default::default()
        },
        ..Default::default()
    });
    rebuild_test_pack_indexes(&mut pack);

    let mut state = WorldState::new(&pack);
    let player_id = pack.settings.combat.player_actor_id.clone();
    state.grant_actor_skill(&player_id, "mend");
    state.grant_actor_skill(&player_id, "flame_edge");
    state.grant_actor_skill(&player_id, "tempest_arc");
    state.pending_floor_generation = Some(2);
    let runtime = CinderRuntime::from_state(pack, state, false).expect("from_state");
    let snapshot = super::super::build_ui_snapshot(&runtime, "test", &[]).expect("snapshot");

    let transition = snapshot.pending_transition.expect("pending_transition");
    assert_eq!(transition.floor_number, 2);
    assert_eq!(transition.heading, "Entering Floor 2");

    // Step 1 (`cast` panel) lists each castable skill exactly once.
    let cast_opts = &snapshot.panel_options["cast"];
    assert_eq!(cast_opts.len(), 3);
    assert!(cast_opts.iter().all(|option| !option.title.contains('(')));
    let mend = cast_opts.iter().find(|o| o.id == "mend").expect("mend");
    assert_eq!(mend.command.as_deref(), Some("cast mend"));
    assert_eq!(mend.panel, None);

    let tempest = cast_opts
        .iter()
        .find(|o| o.id == "tempest_arc")
        .expect("tempest_arc");
    assert_eq!(tempest.command.as_deref(), Some("cast tempest_arc"));
    assert_eq!(tempest.panel, None);

    let flame = cast_opts
        .iter()
        .find(|o| o.id == "flame_edge")
        .expect("flame_edge");
    assert_eq!(flame.command, None);
    assert_eq!(flame.panel.as_deref(), Some("cast-target:flame_edge"));

    // Step 2 (`cast-target:flame_edge`) lists every living enemy without leaking numeric HP.
    let targets = &snapshot.panel_options["cast-target:flame_edge"];
    assert_eq!(targets.len(), 2);
    assert!(targets.iter().all(|t| {
        t.command
            .as_deref()
            .is_some_and(|cmd| cmd.starts_with("cast flame_edge "))
            && t.subtitle.is_none()
    }));
}
