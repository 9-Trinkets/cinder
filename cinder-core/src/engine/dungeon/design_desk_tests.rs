use super::design_desk::*;
use super::fallback::fallback_floor_spec;
use super::materialize::materialize_floor_with_context;
use super::skeleton::build_floor_skeleton;
use super::spec::{DungeonFloorRequest, KnownDungeonNpc, SkeletonRoomBrief};
use crate::content::types::{ActorCapability, ActorCombatRole};
use crate::engine::dungeon::ActorProfileBrief;
use crate::engine::test_fixtures::{minimal_dungeon_fallback_theme, minimal_test_pack};
use serde_json::json;
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};

fn sample_request(floor_number: u32) -> (super::skeleton::FloorSkeleton, DungeonFloorRequest) {
    let skeleton = build_floor_skeleton(floor_number, 17);
    let request = DungeonFloorRequest::from_skeleton(&skeleton, floor_number, "en", "Test", vec![])
        .with_fallback_content(vec![minimal_dungeon_fallback_theme()], None)
        .with_known_npcs(vec![KnownDungeonNpc {
            actor_id: "npc_kaelen".to_string(),
            name: "Kaelen".to_string(),
            title: Some("the Cartographer".to_string()),
            last_floor: 1,
            profiles: vec!["delver_arcanist".to_string()],
            summary: "Charts the sunken stairways.".to_string(),
            interacted: true,
        }])
        .with_actor_profiles(vec![
            ActorProfileBrief {
                id: "combat_skirmisher".to_string(),
                description: "Balanced frontliner.".to_string(),
                combat_role: Some(ActorCombatRole::Skirmisher),
                capabilities: vec![ActorCapability::DungeonCombatant],
            },
            ActorProfileBrief {
                id: "merchant".to_string(),
                description: "Traveling trader.".to_string(),
                combat_role: None,
                capabilities: vec![ActorCapability::Merchant],
            },
            ActorProfileBrief {
                id: "delver_cleric".to_string(),
                description: "Battlefield healer delver.".to_string(),
                combat_role: None,
                capabilities: vec![
                    ActorCapability::Wanderer,
                    ActorCapability::DungeonDelver,
                    ActorCapability::Recoverable,
                ],
            },
            ActorProfileBrief {
                id: "healer".to_string(),
                description: "Surface clinic healer.".to_string(),
                combat_role: None,
                capabilities: vec![ActorCapability::Healer],
            },
            ActorProfileBrief {
                id: "reviver".to_string(),
                description: "Sanctum altar keeper.".to_string(),
                combat_role: None,
                capabilities: vec![ActorCapability::Reviver],
            },
            ActorProfileBrief {
                id: "bounty_registrar".to_string(),
                description: "Guild bounty clerk.".to_string(),
                combat_role: None,
                capabilities: vec![ActorCapability::BountyRegistrar],
            },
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

    let c7: Vec<usize> = split_room_chunks(&make_rooms(7), 6)
        .iter()
        .map(Vec::len)
        .collect();
    assert_eq!(c7, vec![4, 3]);

    let c12: Vec<usize> = split_room_chunks(&make_rooms(12), 6)
        .iter()
        .map(Vec::len)
        .collect();
    assert_eq!(c12, vec![6, 6]);

    let c18: Vec<usize> = split_room_chunks(&make_rooms(18), 6)
        .iter()
        .map(Vec::len)
        .collect();
    assert_eq!(c18, vec![6, 6, 6]);
}

#[test]
fn design_desk_handoff_grounds_character_writer_in_finished_rooms_and_bestiary() {
    let (skeleton, request) = sample_request(3);
    let fallback = fallback_floor_spec(&request).expect("fallback spec");
    let captured_npc_prompt = Mutex::new(String::new());
    let captured_encounter_prompt = Mutex::new(String::new());
    let stage_order = Mutex::new(Vec::<DesignDeskRole>::new());

    let result = run_design_desk_pipeline(&request, &|role, prompt, _system| {
        stage_order.lock().unwrap().push(role);
        match role {
            DesignDeskRole::LeadDesigner => Ok(json!({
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
                }
            })
            .to_string()),
            DesignDeskRole::EnvironmentDesigner => {
                // Return matching room entries only for the slot_ids present in this chunk's prompt.
                let rooms: Vec<_> = fallback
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
            DesignDeskRole::QuestDesigner => Ok(json!({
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
            .to_string()),
        }
    })
    .expect("design desk pipeline succeeds");

    // Stage 1 ran first; Stage 4 Storyteller ran last and returned 2 commissions.
    let order = stage_order.lock().unwrap();
    assert_eq!(order.first(), Some(&DesignDeskRole::LeadDesigner));
    assert_eq!(order.last(), Some(&DesignDeskRole::QuestDesigner));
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
    assert!(npc_prompt.contains("- delver_cleric ("));
    assert!(npc_prompt.contains("npc_kaelen"));
    assert!(npc_prompt.contains("delver_arcanist"));
    assert!(!npc_prompt.contains("combat_skirmisher"));
    assert!(!npc_prompt.contains("- healer ("));
    assert!(!npc_prompt.contains("- reviver ("));
    assert!(!npc_prompt.contains("- bounty_registrar ("));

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
fn design_desk_retries_a_single_malformed_specialist_without_restarting_the_floor() {
    let (_skeleton, request) = sample_request(1);
    let fallback = fallback_floor_spec(&request).expect("fallback spec");
    let lead_calls = AtomicUsize::new(0);
    let encounter_calls = AtomicUsize::new(0);

    let result = run_design_desk_pipeline(&request, &|role, prompt, _system| match role {
        DesignDeskRole::LeadDesigner => {
            lead_calls.fetch_add(1, Ordering::SeqCst);
            Ok(json!({
                "title": fallback.title,
                "biome": fallback.biome,
                "summary": fallback.summary,
                "tactical_plan": fallback.tactical_plan,
                "chronicle_delta": null
            })
            .to_string())
        }
        DesignDeskRole::EnvironmentDesigner => {
            let rooms: Vec<_> = fallback
                .rooms
                .iter()
                .filter(|r| prompt.contains(&format!("\"slot_id\": \"{}\"", r.slot_id)))
                .cloned()
                .collect();
            Ok(json!({
                "rooms": rooms,
                "vault_key_name": fallback.vault_key_name,
                "vault_key_inspect": fallback.vault_key_inspect,
                "vault_treasure_name": fallback.vault_treasure_name,
                "vault_treasure_inspect": fallback.vault_treasure_inspect,
                "vault_treasure_slot": fallback.vault_treasure_slot,
                "spring_name": fallback.spring_name,
                "spring_inspect": fallback.spring_inspect
            })
            .to_string())
        }
        DesignDeskRole::EncounterDesigner => {
            let attempt = encounter_calls.fetch_add(1, Ordering::SeqCst) + 1;
            if attempt == 1 {
                Ok("not valid json at all".to_string())
            } else {
                Ok(json!({
                    "monsters": fallback.monsters,
                    "guardian": fallback.guardian
                })
                .to_string())
            }
        }
        DesignDeskRole::CharacterWriter => Ok(serde_json::to_string(&fallback.npc).unwrap()),
        DesignDeskRole::QuestDesigner => Ok("invalid storyteller json".to_string()),
    });

    assert!(
        result.is_ok(),
        "targeted retry should recover and storyteller failure is non-blocking: {result:?}"
    );
    assert!(result.as_ref().unwrap().next_floor_commissions.is_empty());
    assert_eq!(
        lead_calls.load(Ordering::SeqCst),
        1,
        "Lead Designer must not be re-invoked when Encounter Designer retries"
    );
    assert_eq!(encounter_calls.load(Ordering::SeqCst), 2);
}

#[test]
fn lead_designer_can_skip_floor_npc_and_storyteller_can_post_zero_quests() {
    let (skeleton, request) = sample_request(2);
    let fallback = fallback_floor_spec(&request).expect("fallback spec");
    let char_calls = AtomicUsize::new(0);

    let result = run_design_desk_pipeline(&request, &|role, prompt, _system| match role {
        DesignDeskRole::LeadDesigner => Ok(json!({
            "title": "Silent Basalt Vault",
            "biome": "echoing black basalt ruin",
            "summary": "No living voice answers beneath these dark arches.",
            "tactical_plan": fallback.tactical_plan,
            "chronicle_delta": null,
            "character_direction": {
                "include_npc": false,
                "guidance": "Keep this floor completely solitary to heighten the eerie stillness."
            }
        })
        .to_string()),
        DesignDeskRole::EnvironmentDesigner => {
            let rooms: Vec<_> = fallback
                .rooms
                .iter()
                .filter(|r| prompt.contains(&format!("\"slot_id\": \"{}\"", r.slot_id)))
                .cloned()
                .collect();
            Ok(json!({ "rooms": rooms }).to_string())
        }
        DesignDeskRole::EncounterDesigner => Ok(json!({
            "monsters": fallback.monsters,
            "guardian": fallback.guardian
        })
        .to_string()),
        DesignDeskRole::CharacterWriter => {
            char_calls.fetch_add(1, Ordering::SeqCst);
            Ok(serde_json::to_string(&fallback.npc).unwrap())
        }
        DesignDeskRole::QuestDesigner => Ok(json!({
            "storyteller_notes": "The board already has active threads; let this solitary chapter breathe.",
            "commissions": []
        })
        .to_string()),
    })
    .expect("solitary floor pipeline succeeds");

    assert_eq!(char_calls.load(Ordering::SeqCst), 0);
    assert!(!result.has_npc());
    assert!(result.next_floor_commissions.is_empty());

    let pack = minimal_test_pack();
    let floor = materialize_floor_with_context(&skeleton, &result, &pack, None, 8);
    assert!(
        floor.actors.iter().all(|a| a.attackable),
        "solitary floor should spawn no non-hostile NPCs"
    );
}

#[test]
fn stage_context_budgets_isolate_surface_to_storyteller_and_drop_protected_companions() {
    let (_, base_req) = sample_request(2);
    let request = DungeonFloorRequest {
        world_title: "Lyra".to_string(),
        ..base_req
    }
    .with_surface_context(
        vec![
            "Adventurers' Guild Hall".to_string(),
            "The Provisioner's Exchange".to_string(),
        ],
        vec![super::quest_storyteller::SurfaceResidentBrief {
            actor_id: "maren".to_string(),
            name: "Maren".to_string(),
            bio: "Guild Provisioner running the Provisioner's Exchange.".to_string(),
        }],
    )
    .with_party_context(
        vec![super::cast_context::PartyCompanionBrief {
            actor_id: "npc_kaelen".to_string(),
            name: "Kaelen".to_string(),
            title: Some("the Cartographer".to_string()),
            profiles: vec!["delver_vanguard".to_string()],
        }],
        vec!["npc_kaelen".to_string()],
    );

    let lead = super::design_desk_prompts::build_lead_pitch_prompt(&request);
    assert!(!lead.contains("Provisioner's Exchange") && !lead.contains("World: Lyra"));
    assert!(!lead.contains("reuse recurring cast") && lead.contains("Current Party Companions"));

    let fb = super::fallback::fallback_floor_spec(&request).expect("fallback");
    let pitch = super::design_desk::FloorPitchSpec {
        title: fb.title,
        biome: fb.biome,
        summary: fb.summary,
        tactical_plan: fb.tactical_plan,
        chronicle_delta: fb.chronicle_delta,
        character_direction: None,
    };
    let enc = super::design_desk::FloorEncounterSpec {
        monsters: fb.monsters,
        guardian: fb.guardian,
        quest_quarries: Vec::new(),
    };
    let char_prompt = super::design_desk_prompts::build_character_writer_prompt(
        &request, &pitch, &fb.rooms, &enc,
    );
    assert!(!char_prompt.contains("Provisioner's Exchange"));
    assert!(char_prompt.contains("Current Party Companions"));
    assert!(!char_prompt.contains("Other Known Characters:"));

    let mut bad_npc = fb.npc.clone();
    bad_npc.actor_id = Some("npc_kaelen".to_string());
    bad_npc.name = "Kaelen".to_string();
    let sanitized = super::design_desk_direction::sanitize_protected_npc(&request, bad_npc);
    assert!(sanitized.name.is_empty());

    let story = super::quest_storyteller::build_storyteller_prompt(
        &request, &pitch, &fb.rooms, &enc, &sanitized,
    );
    assert!(story.contains("Adventurers' Guild Hall") && story.contains("- Maren — Guild"));
    assert!(story.contains("None (solitary floor)") && !story.contains("deliver_parcel"));
}
