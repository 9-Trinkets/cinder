use cinder_core::content::loader::load_named_pack;
use cinder_core::content::types::ItemKind;
use cinder_core::engine::dungeon::{
    ActorProfileBrief, AvailableItemBrief, DesignDeskRole, DungeonFloorRequest, FloorEncounterSpec,
    FloorNpcBrief, FloorPitchSpec, KnownDungeonNpc, PartyCompanionBrief, PreviousFloorSummary,
    ROOM_CHUNK_SIZE, RecurringCharacter, WorldChronicle, build_character_writer_prompt,
    build_encounter_prompt, build_environment_chunk_prompt, build_floor_skeleton,
    build_lead_pitch_prompt, build_storyteller_prompt, collect_surface_residents,
    fallback_floor_spec, floor_threat_budget, split_room_chunks,
};
use cinder_core::engine::state::WorldState;
use std::error::Error;

pub fn run(pack_name: String, floor_number: u32, with_system: bool) -> Result<(), Box<dyn Error>> {
    let pack = load_named_pack(&pack_name, None)?;
    let state = WorldState::new(&pack);
    let skeleton = build_floor_skeleton(floor_number.max(1), 42);
    let request = build_sample_request(&pack, &state, &skeleton, floor_number.max(1));
    let fallback = fallback_floor_spec(&request)?;

    let pitch = FloorPitchSpec {
        title: fallback.title.clone(),
        biome: fallback.biome.clone(),
        summary: fallback.summary.clone(),
        tactical_plan: fallback.tactical_plan.clone(),
        chronicle_delta: fallback.chronicle_delta.clone(),
        character_direction: None,
        npc_movements: Vec::new(),
    };
    let encounters = FloorEncounterSpec {
        monsters: fallback.monsters.clone(),
        guardian: fallback.guardian.clone(),
        quest_quarries: Vec::new(),
    };
    let chunks = split_room_chunks(&request.rooms, ROOM_CHUNK_SIZE);

    print_stage(
        DesignDeskRole::LeadDesigner,
        with_system,
        &build_lead_pitch_prompt(&request, true, None),
    );
    if let Some(chunk0) = chunks.first() {
        print_stage(
            DesignDeskRole::EnvironmentDesigner,
            with_system,
            &build_environment_chunk_prompt(&request, &pitch, chunk0, true),
        );
    }
    print_stage(
        DesignDeskRole::EncounterDesigner,
        with_system,
        &build_encounter_prompt(&request, &pitch),
    );
    print_stage(
        DesignDeskRole::CharacterWriter,
        with_system,
        &build_character_writer_prompt(&request, &pitch, &fallback.rooms, &encounters, &[], None),
    );
    let floor_npcs: Vec<FloorNpcBrief> = FloorNpcBrief::from_generated(&fallback.npc)
        .into_iter()
        .collect();
    let sample_archetypes = vec!["retrieve_memento".to_string(), "avenge_foe".to_string()];
    print_stage(
        DesignDeskRole::QuestDesigner,
        with_system,
        &build_storyteller_prompt(
            &request,
            &pitch,
            &fallback.rooms,
            &encounters,
            &floor_npcs,
            &sample_archetypes,
        ),
    );
    Ok(())
}

fn print_stage(role: DesignDeskRole, with_system: bool, prompt: &str) {
    println!("================================================================");
    println!("STAGE: {} ({})", role.label(), role.role_name());
    println!("================================================================");
    if with_system {
        println!("--- SYSTEM ---\n{}\n--- USER ---", role.system_prompt());
    }
    println!("{prompt}\n");
}

fn build_sample_request(
    pack: &cinder_core::content::types::ContentPack,
    state: &WorldState,
    skeleton: &cinder_core::engine::dungeon::FloorSkeleton,
    floor_number: u32,
) -> DungeonFloorRequest {
    let mut previous_floors = Vec::new();
    let mut chronicle = WorldChronicle::default();
    let mut known_npcs = Vec::new();
    let mut companions = Vec::new();
    let mut protected_ids = Vec::new();
    if floor_number > 1 {
        previous_floors.push(PreviousFloorSummary {
            floor_number: 1,
            title: "Mossy Cisterns".to_string(),
            biome: "flooded limestone vaults".to_string(),
            summary: "Damp vaults lit by pale moss and dripping aqueduct arches.".to_string(),
        });
        chronicle.cast.push(RecurringCharacter {
            id: "npc_tamsin".to_string(),
            name: "Tamsin".to_string(),
            role: "delver".to_string(),
            goal: "Charting the old drainage locks.".to_string(),
            status: "delving".to_string(),
            last_floor: 1,
            relationship: "friendly".to_string(),
            profiles: vec!["delver_arcanist".to_string()],
            persona_notes: Vec::new(),
        });
        known_npcs.push(KnownDungeonNpc {
            actor_id: "npc_tamsin".to_string(),
            name: "Tamsin".to_string(),
            title: Some("the Lock-Seeker".to_string()),
            last_floor: 1,
            profiles: vec!["delver_arcanist".to_string()],
            summary: "Charting the old drainage locks.".to_string(),
            interacted: true,
            interaction_summary: Some("Warned player about the rusted floodgates.".to_string()),
            related_quests: Vec::new(),
        });
        companions.push(PartyCompanionBrief {
            actor_id: "npc_bren".to_string(),
            name: "Bren".to_string(),
            title: Some("the Lantern-Bearer".to_string()),
            profiles: vec!["delver_vanguard".to_string()],
        });
        protected_ids.push("npc_bren".to_string());
    }
    let surface_locations = pack.rooms.iter().map(|r| r.title.clone()).collect();
    let surface_residents = collect_surface_residents(pack, state);
    let profiles = pack
        .actor_profiles
        .iter()
        .map(|p| ActorProfileBrief {
            id: p.id.clone(),
            description: p.description.clone(),
            combat_role: p.combat.as_ref().map(|c| c.role),
            capabilities: p.capabilities.clone(),
        })
        .collect();
    let items = pack
        .items
        .iter()
        .filter(|i| i.kind == ItemKind::Potion || i.tags.iter().any(|t| t == "trade_good"))
        .map(|i| AvailableItemBrief {
            id: i.id.clone(),
            label: i.label.clone(),
        })
        .collect();
    DungeonFloorRequest::from_skeleton(
        skeleton,
        floor_number,
        pack.locale.clone(),
        pack.settings.title.clone(),
        previous_floors,
    )
    .with_fallback_content(
        pack.settings
            .dungeon
            .as_ref()
            .map(|d| d.fallback_themes.clone())
            .unwrap_or_default(),
        None,
    )
    .with_actor_profiles(profiles)
    .with_campaign_context(
        chronicle,
        Vec::new(),
        Default::default(),
        floor_threat_budget(floor_number, None),
    )
    .with_known_npcs(known_npcs)
    .with_party_context(companions, protected_ids)
    .with_surface_context(surface_locations, surface_residents)
    .with_available_items(items)
}
