use super::design_desk::*;
use super::design_desk_direction::NpcFloorAction;
use super::materialize::materialize_floor_with_context;
use super::skeleton::build_floor_skeleton;
use super::spec::{DungeonFloorRequest, KnownDungeonNpc, SkeletonRoomBrief};
use crate::content::types::{ActorCapability, ActorCombatRole, DungeonGenerationConfig};
use crate::engine::dungeon::ActorProfileBrief;
use crate::engine::test_fixtures::{minimal_dungeon_floor, minimal_test_pack};
use serde_json::json;
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};

fn brief_profile(
    id: &str,
    description: &str,
    combat_role: Option<ActorCombatRole>,
    capabilities: Vec<ActorCapability>,
) -> ActorProfileBrief {
    ActorProfileBrief {
        id: id.to_string(),
        description: description.to_string(),
        combat_role,
        capabilities,
    }
}

fn sample_request(floor_number: u32) -> (super::skeleton::FloorSkeleton, DungeonFloorRequest) {
    let skeleton = build_floor_skeleton(floor_number, 17);
    let request = DungeonFloorRequest::from_skeleton(&skeleton, floor_number, "en", "Test", vec![])
        .with_known_npcs(vec![KnownDungeonNpc {
            actor_id: "npc_kaelen".to_string(),
            name: "Kaelen".to_string(),
            title: Some("the Cartographer".to_string()),
            last_floor: 1,
            profiles: vec!["delver_arcanist".to_string()],
            summary: "Charts the sunken stairways.".to_string(),
            interacted: true,
            interaction_summary: Some("Warned player about sunken tide traps.".to_string()),
            related_quests: Vec::new(),
        }])
        .with_actor_profiles(vec![
            brief_profile(
                "combat_skirmisher",
                "Balanced frontliner.",
                Some(ActorCombatRole::Skirmisher),
                vec![ActorCapability::DungeonCombatant],
            ),
            brief_profile(
                "merchant",
                "Traveling trader.",
                None,
                vec![ActorCapability::Merchant],
            ),
            brief_profile(
                "delver_cleric",
                "Battlefield healer delver.",
                None,
                vec![
                    ActorCapability::Wanderer,
                    ActorCapability::DungeonDelver,
                    ActorCapability::Recoverable,
                ],
            ),
            brief_profile(
                "healer",
                "Surface clinic healer.",
                None,
                vec![ActorCapability::Healer],
            ),
            brief_profile(
                "reviver",
                "Sanctum altar keeper.",
                None,
                vec![ActorCapability::Reviver],
            ),
            brief_profile(
                "bounty_registrar",
                "Guild bounty clerk.",
                None,
                vec![ActorCapability::BountyRegistrar],
            ),
        ]);
    (skeleton, request)
}

#[test]
fn split_room_chunks_balances_room_counts_within_cap() {
    let make_rooms = |n: usize| -> Vec<SkeletonRoomBrief> {
        (0..n)
            .map(|i| SkeletonRoomBrief {
                slot_id: format!("slot_{i}"),
                role: "encounter".to_string(),
                exits: vec![],
            })
            .collect()
    };
    assert_eq!(
        split_room_chunks(&make_rooms(7), 6)
            .iter()
            .map(Vec::len)
            .collect::<Vec<_>>(),
        vec![4, 3]
    );
    assert_eq!(
        split_room_chunks(&make_rooms(12), 6)
            .iter()
            .map(Vec::len)
            .collect::<Vec<_>>(),
        vec![6, 6]
    );
    assert_eq!(
        split_room_chunks(&make_rooms(18), 6)
            .iter()
            .map(Vec::len)
            .collect::<Vec<_>>(),
        vec![6, 6, 6]
    );
}

#[test]
fn design_desk_handoff_grounds_character_writer_in_finished_rooms_and_bestiary() {
    let (skeleton, base_request) = sample_request(3);
    let mut npc_profile_weights = std::collections::BTreeMap::new();
    npc_profile_weights.insert("merchant".to_string(), 100);
    npc_profile_weights.insert("delver_cleric".to_string(), 0);
    let request = base_request.with_generation_config(
        DungeonGenerationConfig {
            quest_count_weights: [0, 0, 1],
            npc_profile_weights,
            new_npc_chance_numerator: 1,
            new_npc_chance_denominator: 1,
            ..Default::default()
        },
        42,
    );
    let sample = minimal_dungeon_floor(&request);
    let captured_npc_prompt = Mutex::new(String::new());
    let captured_encounter_prompt = Mutex::new(String::new());
    let captured_lead_prompt = Mutex::new(String::new());
    let captured_story_prompt = Mutex::new(String::new());
    let stage_order = Mutex::new(Vec::<DesignDeskRole>::new());

    let result = run_design_desk_pipeline(&request, &|role, prompt, _system| {
        stage_order.lock().unwrap().push(role);
        match role {
            DesignDeskRole::LeadDesigner => {
                *captured_lead_prompt.lock().unwrap() = prompt;
                Ok(json!({
                    "title": "Sunken Glass Belfry",
                    "biome": "flooded glass cathedral",
                    "summary": "Shattered stained glass rings above black tidal water.",
                    "tactical_plan": {
                        "doctrine_name": "Tidal Echoes",
                        "summary": "Siren lures and guarded chambers.",
                        "counterplay_hint": "Strike fast with frost before the choir swells.",
                        "motifs": ["bodyguard_court"]
                    },
                    "chronicle_delta": null,
                    "character_direction": {
                        "include_npc": true,
                        "guidance": "Introduce a salt-streaked bellwright merchant mapping the nave."
                    },
                    "npc_movements": [{
                        "actor_id": "npc_kaelen",
                        "action": "descend",
                        "reason": "Presses down to Floor 2 to trace the drainage maps."
                    }]
                })
                .to_string())
            }
            DesignDeskRole::EnvironmentDesigner => {
                // Return matching room entries only for the slot_ids present in this chunk's prompt.
                let rooms: Vec<_> = sample
                    .rooms
                    .iter()
                    .filter(|r| prompt.contains(&format!("\"slot_id\": \"{}\"", r.slot_id)))
                    .map(|r| {
                        let mut room = r.clone();
                        if room.slot_id == "vault" {
                            room.title = "Sunken Bellfry Vault".to_string();
                            room.landmark_name = "Cracked Silver Bell".to_string();
                        }
                        room
                    })
                    .collect();
                let mut payload = json!({ "rooms": rooms });
                if prompt.contains("vault_key_name") {
                    payload["vault_key_name"] = json!("Tidal Bell Key");
                    payload["vault_key_inspect"] = json!("A bronze chime-key crusted with salt.");
                    payload["vault_treasure_name"] = json!("Chimeblade");
                    payload["vault_treasure_inspect"] = json!("A humming glass-edged blade.");
                    payload["vault_treasure_slot"] = json!("weapon");
                    payload["spring_name"] = json!("Magic Spring");
                    payload["spring_inspect"] = json!("Clear rain pools in a shattered font.");
                }
                Ok(payload.to_string())
            }
            DesignDeskRole::EncounterDesigner => {
                *captured_encounter_prompt.lock().unwrap() = prompt;
                Ok(json!({
                    "monsters": [
                        {
                            "name": "Glass-Backed Stalker",
                            "inspect_text": "Shards bristle along its spine.",
                            "profile_id": "combat_skirmisher",
                            "weakness": "ice",
                            "resistance": "fire",
                            "economic_drop": {
                                "name": "Glass Scale",
                                "description": "A translucent shard sought by Guild smiths.",
                                "template": "trade_good"
                            }
                        }
                    ],
                    "guardian": {
                        "name": "Cantor of the Drowned Nave",
                        "inspect_text": "A towering bell-armored sentinel.",
                        "weakness": "ice",
                        "resistance": "fire",
                        "taunt_line": "The nave rings for your fall!",
                        "relic_name": "Belfry Signet",
                        "relic_inspect": "A silver ring that hums in the dark.",
                        "relic_slot": "accessory"
                    }
                })
                .to_string())
            }
            DesignDeskRole::CharacterWriter => {
                *captured_npc_prompt.lock().unwrap() = prompt;
                Ok(json!({
                    "actor_id": null,
                    "name": "Bellwright Orin",
                    "inspect_text": "A salt-streaked delver tuning a brass fork.",
                    "greeting": "Watch the Glass-Backed Stalker near the Cracked Silver Bell—frost shatters its shell!",
                    "persona_notes": ["Maps the drowned bell towers."],
                    "profiles": ["merchant"],
                    "merchant_stock": [
                        {
                            "name": "Belfry Dirk",
                            "description": "A thin silver dagger balanced for wet stone.",
                            "template": "weapon"
                        }
                    ],
                    "choices": []
                })
                .to_string())
            }
            DesignDeskRole::QuestDesigner => {
                *captured_story_prompt.lock().unwrap() = prompt;
                Ok(json!({
                "storyteller_notes": "A quiet opening to the belfry invites one personal keepsake hunt and one parcel to a scout below.",
                "commissions": [
                    {
                        "archetype": "retrieve_memento",
                        "title": "The Brass Tuning Fork",
                        "patron_name": "Maren",
                        "story": "Maren mentioned an old apprentice lost a brass tuning fork on Floor 4.",
                        "target_label": "Brass Tuning Fork",
                        "target_description": "A tarnished brass fork etched with survey notches.",
                        "location_label": "Salt-Crusted Instrument Case",
                        "location_inspect": "A damp wooden case wedged beside the stairs.",
                        "discovery_note": "The brass fork hums softly as you lift it.",
                        "lore_fact_id": "belfry_tuning_forks",
                        "lore_topics": ["Maren", "tuning fork"],
                        "lore_statement": "Early Guild scouts used brass tuning forks to find hollow vaults."
                    },
                    {
                        "archetype": "investigate_site",
                        "title": "Choir Markings of Floor 4",
                        "patron_name": "Seraphine",
                        "story": "Seraphine asks a delver to trace two resonance steles deeper below.",
                        "sites": [
                            {
                                "label": "Cracked Choir Pillar",
                                "inspect_text": "A fluted stone pillar humming faintly.",
                                "clue": "The carvings list names of delvers from a century ago."
                            },
                            {
                                "label": "Flooded Bell Basin",
                                "inspect_text": "A shallow stone basin filled with dark water.",
                                "clue": "Its rim matches the silver thread motif of the Sanctum."
                            }
                        ],
                        "lore_fact_id": "choir_markings_f4",
                        "lore_topics": ["Seraphine", "choir"],
                        "lore_statement": "The Sanctum's silver-thread motif appears in ruins far below."
                    }
                ]
            })
            .to_string())
            }
        }
    })
    .expect("design desk pipeline succeeds");

    let order = stage_order.lock().unwrap();
    assert_eq!(order.first(), Some(&DesignDeskRole::LeadDesigner));
    assert_eq!(order.last(), Some(&DesignDeskRole::QuestDesigner));
    assert!(
        captured_lead_prompt
            .lock()
            .unwrap()
            .contains("npc_movements")
    );
    assert!(
        captured_story_prompt
            .lock()
            .unwrap()
            .contains("author EXACTLY 2 quest(s)")
    );
    assert_eq!(result.npc_movements.len(), 1);
    assert_eq!(result.npc_movements[0].action, NpcFloorAction::Descend);
    assert_eq!(result.next_floor_commissions.len(), 2);
    assert_eq!(
        result.next_floor_commissions[0].title,
        "The Brass Tuning Fork"
    );
    assert_eq!(
        result.next_floor_commissions[1].title,
        "Choir Markings of Floor 4"
    );

    // Encounter prompt only exposes combat profiles (not non-combat merchant).
    let enc_prompt = captured_encounter_prompt.lock().unwrap();
    assert!(enc_prompt.contains("combat_skirmisher"));
    assert!(!enc_prompt.contains("- merchant ("));

    // Character Writer handoff prompt receives real Stage 2 rooms, landmarks, monsters, and Guardian,
    // and only exposes non-combat profiles.
    let npc_prompt = captured_npc_prompt.lock().unwrap();
    assert!(npc_prompt.contains("Sunken Bellfry Vault"));
    assert!(npc_prompt.contains("Cracked Silver Bell"));
    assert!(npc_prompt.contains("Glass-Backed Stalker"));
    assert!(npc_prompt.contains("Cantor of the Drowned Nave"));
    assert!(npc_prompt.contains("- merchant ("));
    assert!(!npc_prompt.contains("- delver_cleric ("));
    assert!(npc_prompt.contains("npc_kaelen"));
    assert!(npc_prompt.contains("delver_arcanist"));
    assert!(npc_prompt.contains(&crate::engine::naming::npc_name_briefs(
        request.roll_seed,
        1
    )));
    assert!(npc_prompt.contains("Do not apply the sound brief to established characters"));
    assert!(!npc_prompt.contains("combat_skirmisher"));
    assert!(!npc_prompt.contains("- healer ("));
    assert!(!npc_prompt.contains("- reviver ("));
    assert!(!npc_prompt.contains("- bounty_registrar ("));
    assert_eq!(result.npc.profiles, vec!["merchant".to_string()]);

    // Assembled spec preserves skeleton room order and materializes cleanly.
    assert_eq!(result.title, "Sunken Glass Belfry");
    assert_eq!(result.rooms.len(), skeleton.rooms.len());
    assert_eq!(result.rooms[0].slot_id, skeleton.rooms[0].slot_id);
    assert_eq!(result.vault_key_name, "Tidal Bell Key");
    assert_eq!(result.npc.name, "Bellwright Orin");

    let pack = minimal_test_pack();
    let floor = materialize_floor_with_context(&skeleton, &result, &pack, None, 8);
    assert_eq!(floor.rooms.len(), skeleton.rooms.len());
    assert_eq!(floor.title, "Sunken Glass Belfry");
}

#[test]
fn design_desk_retries_specialists_and_reports_exhausted_quest_writer_failure() {
    let (_skeleton, request) = sample_request(1);
    let request = request.with_generation_config(
        DungeonGenerationConfig {
            quest_count_weights: [0, 1, 0],
            ..Default::default()
        },
        42,
    );
    let sample = minimal_dungeon_floor(&request);
    let lead_calls = AtomicUsize::new(0);
    let encounter_calls = AtomicUsize::new(0);
    let quest_calls = AtomicUsize::new(0);

    let result = run_design_desk_pipeline(&request, &|role, prompt, _system| match role {
        DesignDeskRole::LeadDesigner => {
            lead_calls.fetch_add(1, Ordering::SeqCst);
            Ok(json!({
                "title": sample.title,
                "biome": sample.biome,
                "summary": sample.summary,
                "tactical_plan": sample.tactical_plan,
                "chronicle_delta": null
            })
            .to_string())
        }
        DesignDeskRole::EnvironmentDesigner => {
            let rooms: Vec<_> = sample
                .rooms
                .iter()
                .filter(|r| prompt.contains(&format!("\"slot_id\": \"{}\"", r.slot_id)))
                .cloned()
                .collect();
            Ok(json!({
                "rooms": rooms,
                "vault_key_name": sample.vault_key_name,
                "vault_key_inspect": sample.vault_key_inspect,
                "vault_treasure_name": sample.vault_treasure_name,
                "vault_treasure_inspect": sample.vault_treasure_inspect,
                "vault_treasure_slot": sample.vault_treasure_slot,
                "spring_name": sample.spring_name,
                "spring_inspect": sample.spring_inspect
            })
            .to_string())
        }
        DesignDeskRole::EncounterDesigner => {
            let attempt = encounter_calls.fetch_add(1, Ordering::SeqCst) + 1;
            if attempt == 1 {
                Ok("not valid json at all".to_string())
            } else {
                assert!(prompt.contains("The previous draft was rejected:"));
                Ok(json!({
                    "monsters": sample.monsters,
                    "guardian": sample.guardian
                })
                .to_string())
            }
        }
        DesignDeskRole::CharacterWriter => Ok(serde_json::to_string(&sample.npc).unwrap()),
        DesignDeskRole::QuestDesigner => {
            quest_calls.fetch_add(1, Ordering::SeqCst);
            Ok("invalid storyteller json".to_string())
        }
    });

    let error = result.expect_err("an exhausted quest writer must block floor generation");
    assert!(error.contains("quest storyteller invalid JSON"), "{error}");
    assert_eq!(
        lead_calls.load(Ordering::SeqCst),
        1,
        "Lead Designer must not be re-invoked when Encounter Designer retries"
    );
    assert_eq!(encounter_calls.load(Ordering::SeqCst), 2);
    assert_eq!(quest_calls.load(Ordering::SeqCst), 2);
}

#[test]
fn rolled_zero_quests_and_no_new_npc_skip_character_and_storyteller_stages() {
    let (skeleton, base_request) = sample_request(2);
    let request = base_request.with_generation_config(
        DungeonGenerationConfig {
            quest_count_weights: [1, 0, 0],
            new_npc_chance_numerator: 0,
            new_npc_chance_denominator: 3,
            ..Default::default()
        },
        7,
    );
    let sample = minimal_dungeon_floor(&request);
    let char_calls = AtomicUsize::new(0);
    let story_calls = AtomicUsize::new(0);

    let result = run_design_desk_pipeline(&request, &|role, prompt, _system| match role {
        DesignDeskRole::LeadDesigner => Ok(json!({
            "title": "Silent Basalt Vault",
            "biome": "echoing black basalt ruin",
            "summary": "No living voice answers beneath these dark arches.",
            "tactical_plan": sample.tactical_plan,
            "chronicle_delta": null,
            "character_direction": { "include_npc": false, "guidance": "" },
            "npc_movements": [{ "actor_id": "npc_kaelen", "action": "stay", "reason": "Still charting Floor 1." }]
        })
        .to_string()),
        DesignDeskRole::EnvironmentDesigner => {
            let rooms: Vec<_> = sample
                .rooms
                .iter()
                .filter(|r| prompt.contains(&format!("\"slot_id\": \"{}\"", r.slot_id)))
                .cloned()
                .collect();
            Ok(json!({ "rooms": rooms }).to_string())
        }
        DesignDeskRole::EncounterDesigner => Ok(json!({
            "monsters": sample.monsters,
            "guardian": sample.guardian
        })
        .to_string()),
        DesignDeskRole::CharacterWriter => {
            char_calls.fetch_add(1, Ordering::SeqCst);
            Ok(serde_json::to_string(&sample.npc).unwrap())
        }
        DesignDeskRole::QuestDesigner => {
            story_calls.fetch_add(1, Ordering::SeqCst);
            Ok(json!({ "storyteller_notes": "", "commissions": [] }).to_string())
        }
    })
    .expect("solitary floor pipeline succeeds");

    assert_eq!(char_calls.load(Ordering::SeqCst), 0);
    assert_eq!(story_calls.load(Ordering::SeqCst), 0);
    assert!(!result.has_npc());
    assert!(result.next_floor_commissions.is_empty());

    let pack = minimal_test_pack();
    let floor = materialize_floor_with_context(&skeleton, &result, &pack, None, 8);
    assert!(floor.actors.iter().all(|a| a.attackable));
}
