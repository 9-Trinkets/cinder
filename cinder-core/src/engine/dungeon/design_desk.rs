//! Design Desk Handoff: 3-stage collaborative dungeon floor generator.
//!
//! - **Stage 1 (Lead Designer)**: Establishes floor theme, biome, summary,
//!   tactical doctrine, and chronicle updates.
//! - **Stage 2 (Parallel World Builders)**: Environment Designer(s) (chunked
//!   into parallel batches of up to 6 rooms + floor props) and Encounter
//!   Designer (monsters + Guardian + relic) run concurrently from Stage 1's pitch.
//! - **Stage 3 (Character Writer Handoff)**: Receives the actual finished rooms,
//!   landmarks, monsters, and Guardian so the floor NPC's dialogue, lore, and
//!   choices are grounded in the concrete floor.

use super::chronicle::ChronicleDelta;
pub use super::design_desk_direction::DesignDeskRole;
use super::design_desk_direction::{
    CharacterDirectionBrief, FloorNpcBrief, NpcMovementDecision, descending_npcs_for_floor,
    eligible_npc_profiles, log_design_desk_outcome, sanitize_protected_npc,
    should_introduce_new_npc, should_run_character_writer,
};
use super::design_desk_prompts::{
    CHARACTER_WRITER_SYSTEM_PROMPT, ENCOUNTER_DESIGNER_SYSTEM_PROMPT,
    ENVIRONMENT_DESIGNER_SYSTEM_PROMPT, LEAD_DESIGNER_SYSTEM_PROMPT, build_character_writer_prompt,
    build_encounter_prompt, build_environment_chunk_prompt, build_lead_pitch_prompt,
};
use super::generation_rolls::{roll_npc_profile, roll_quest_archetypes, roll_quest_count};
use super::quest_storyteller::{
    STORYTELLER_SYSTEM_PROMPT, StorytellerQuestDraft, build_storyteller_prompt,
    parse_storyteller_response,
};
use super::quests::GeneratedQuarryFlavor;
use super::spec::{
    DungeonFloorRequest, GeneratedFloorSpec, GeneratedGuardianFlavor, GeneratedMonsterFlavor,
    GeneratedNpcFlavor, GeneratedRoomFlavor, SkeletonRoomBrief, extract_json_object,
};
use super::tactics::FloorTacticalPlan;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// Maximum number of room slots assigned to a single Environment Designer call.
/// Keeping chunks small bounds decode latency even as deeper floors grow larger.
pub const ROOM_CHUNK_SIZE: usize = 6;
const MAX_SUBCALL_ATTEMPTS: usize = 2;

/// Stage 1 output: shared creative direction and tactical doctrine for the floor.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FloorPitchSpec {
    pub title: String,
    pub biome: String,
    pub summary: String,
    #[serde(default)]
    pub tactical_plan: Option<FloorTacticalPlan>,
    #[serde(default)]
    pub chronicle_delta: Option<ChronicleDelta>,
    #[serde(default)]
    pub character_direction: Option<CharacterDirectionBrief>,
    #[serde(default)]
    pub npc_movements: Vec<NpcMovementDecision>,
}

/// Floor-wide key, treasure, and spring flavor authored by the primary room chunk.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FloorPropsSpec {
    #[serde(default)]
    pub vault_key_name: String,
    #[serde(default)]
    pub vault_key_inspect: String,
    #[serde(default)]
    pub vault_treasure_name: String,
    #[serde(default)]
    pub vault_treasure_inspect: String,
    #[serde(default = "default_weapon_slot")]
    pub vault_treasure_slot: String,
    #[serde(default = "default_spring_name")]
    pub spring_name: String,
    #[serde(default)]
    pub spring_inspect: String,
}

impl Default for FloorPropsSpec {
    fn default() -> Self {
        Self {
            vault_key_name: String::new(),
            vault_key_inspect: String::new(),
            vault_treasure_name: String::new(),
            vault_treasure_inspect: String::new(),
            vault_treasure_slot: default_weapon_slot(),
            spring_name: default_spring_name(),
            spring_inspect: String::new(),
        }
    }
}

/// Stage 2a output per Environment Designer chunk.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FloorRoomsChunkSpec {
    #[serde(default)]
    pub rooms: Vec<GeneratedRoomFlavor>,
    #[serde(default)]
    pub vault_key_name: Option<String>,
    #[serde(default)]
    pub vault_key_inspect: Option<String>,
    #[serde(default)]
    pub vault_treasure_name: Option<String>,
    #[serde(default)]
    pub vault_treasure_inspect: Option<String>,
    #[serde(default)]
    pub vault_treasure_slot: Option<String>,
    #[serde(default)]
    pub spring_name: Option<String>,
    #[serde(default)]
    pub spring_inspect: Option<String>,
}

/// Stage 2b output: monsters, economic drops, Guardian, and relic.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FloorEncounterSpec {
    #[serde(default)]
    pub monsters: Vec<GeneratedMonsterFlavor>,
    pub guardian: GeneratedGuardianFlavor,
    #[serde(default)]
    pub quest_quarries: Vec<GeneratedQuarryFlavor>,
}

/// Splits skeleton rooms into balanced chunks of at most `max_chunk_size` rooms.
pub fn split_room_chunks(
    rooms: &[SkeletonRoomBrief],
    max_chunk_size: usize,
) -> Vec<Vec<SkeletonRoomBrief>> {
    if rooms.is_empty() {
        return Vec::new();
    }
    let cap = max_chunk_size.max(1);
    let chunk_count = rooms.len().div_ceil(cap);
    let base_size = rooms.len() / chunk_count;
    let remainder = rooms.len() % chunk_count;

    let mut chunks = Vec::with_capacity(chunk_count);
    let mut offset = 0;
    for idx in 0..chunk_count {
        let len = base_size + usize::from(idx < remainder);
        chunks.push(rooms[offset..offset + len].to_vec());
        offset += len;
    }
    chunks
}

/// Executes the 3-stage Design Desk Handoff pipeline using `run_role` as the
/// specialist model invoker. Stage 2 workers (room chunks + encounter designer)
/// run concurrently via scoped threads, and any single specialist parse/call
/// failure is retried once in isolation before returning an error.
pub fn run_design_desk_pipeline<F>(
    request: &DungeonFloorRequest,
    run_role: &F,
) -> Result<GeneratedFloorSpec, String>
where
    F: Fn(DesignDeskRole, String, String) -> Result<String, String> + Sync,
{
    // Stage 1: Lead Designer sets the floor pitch, doctrine, chronicle updates,
    // and existing-NPC lifecycle movements (stay / descend / leave).
    let introduce_new_npc = should_introduce_new_npc(request);
    let eligible_profiles = eligible_npc_profiles(request);
    let assigned_npc_profile = introduce_new_npc
        .then(|| {
            roll_npc_profile(
                &request.generation_config,
                request.roll_seed,
                &eligible_profiles,
            )
        })
        .flatten();
    let pitch_prompt = build_lead_pitch_prompt(request, introduce_new_npc, assigned_npc_profile);
    let pitch = run_validated_specialist(
        DesignDeskRole::LeadDesigner,
        pitch_prompt,
        LEAD_DESIGNER_SYSTEM_PROMPT,
        parse_floor_pitch,
        run_role,
    )?;

    // Stage 2: Environment Designer chunk(s) and Encounter Designer run in parallel.
    let (rooms, props, encounters) = run_stage_2_parallel(request, &pitch, run_role)?;

    // Stage 3: Character Writer runs only when the new-NPC roll succeeds (or a delivery requires one).
    let descending_here = descending_npcs_for_floor(request, &pitch.npc_movements);
    let mut raw_npc = if should_run_character_writer(request, &pitch, introduce_new_npc) {
        let npc_prompt = build_character_writer_prompt(
            request,
            &pitch,
            &rooms,
            &encounters,
            &descending_here,
            assigned_npc_profile,
        );
        run_validated_specialist(
            DesignDeskRole::CharacterWriter,
            npc_prompt,
            CHARACTER_WRITER_SYSTEM_PROMPT,
            parse_npc_flavor,
            run_role,
        )?
    } else {
        GeneratedNpcFlavor::default()
    };
    if let Some(profile) = assigned_npc_profile
        && !raw_npc.name.trim().is_empty()
    {
        raw_npc.profiles = vec![profile.id.clone()];
        if !profile
            .capabilities
            .contains(&crate::content::types::ActorCapability::Merchant)
        {
            raw_npc.merchant_stock.clear();
        }
    }
    let npc = sanitize_protected_npc(request, raw_npc);

    // Stage 4: Engine rolls quest count (0..=2) and weighted archetypes; Storyteller authors them.
    let mut floor_npcs: Vec<FloorNpcBrief> =
        FloorNpcBrief::from_generated(&npc).into_iter().collect();
    for (known, reason) in &descending_here {
        floor_npcs.push(FloorNpcBrief::from_descending(known, reason));
    }
    let quest_count = roll_quest_count(&request.generation_config, request.roll_seed);
    let assigned_archetypes = roll_quest_archetypes(
        &request.generation_config,
        request.roll_seed,
        quest_count,
        !floor_npcs.is_empty(),
    );
    let draft = if assigned_archetypes.is_empty() {
        StorytellerQuestDraft::default()
    } else {
        run_storyteller_stage(
            request,
            &pitch,
            &rooms,
            &encounters,
            &floor_npcs,
            &assigned_archetypes,
            run_role,
        )
    };
    log_design_desk_outcome(request.floor_number, &npc, &draft);

    let mut spec = assemble_floor_spec(pitch, rooms, props, encounters, npc);
    spec.next_floor_commissions = draft.commissions;
    Ok(spec)
}

fn run_storyteller_stage<F>(
    request: &DungeonFloorRequest,
    pitch: &FloorPitchSpec,
    rooms: &[GeneratedRoomFlavor],
    encounters: &FloorEncounterSpec,
    floor_npcs: &[FloorNpcBrief],
    assigned_archetypes: &[String],
    run_role: &F,
) -> StorytellerQuestDraft
where
    F: Fn(DesignDeskRole, String, String) -> Result<String, String> + Sync,
{
    let floor = request.floor_number;
    let prompt = build_storyteller_prompt(
        request,
        pitch,
        rooms,
        encounters,
        floor_npcs,
        assigned_archetypes,
    );
    match run_validated_specialist(
        DesignDeskRole::QuestDesigner,
        prompt,
        STORYTELLER_SYSTEM_PROMPT,
        parse_storyteller_response,
        run_role,
    ) {
        Ok(mut draft) => {
            draft.commissions.truncate(assigned_archetypes.len());
            draft
        }
        Err(error) => {
            eprintln!("[cinder] floor {floor} storyteller skipped: {error}");
            StorytellerQuestDraft::default()
        }
    }
}

fn run_stage_2_parallel<F>(
    request: &DungeonFloorRequest,
    pitch: &FloorPitchSpec,
    run_role: &F,
) -> Result<(Vec<GeneratedRoomFlavor>, FloorPropsSpec, FloorEncounterSpec), String>
where
    F: Fn(DesignDeskRole, String, String) -> Result<String, String> + Sync,
{
    let chunks = split_room_chunks(&request.rooms, ROOM_CHUNK_SIZE);
    let (chunk_results, encounter_result) = std::thread::scope(|scope| {
        let mut room_handles = Vec::with_capacity(chunks.len());
        for (idx, chunk) in chunks.iter().enumerate() {
            let include_props = idx == 0;
            let prompt = build_environment_chunk_prompt(request, pitch, chunk, include_props);
            room_handles.push(scope.spawn(move || {
                run_validated_specialist(
                    DesignDeskRole::EnvironmentDesigner,
                    prompt,
                    ENVIRONMENT_DESIGNER_SYSTEM_PROMPT,
                    parse_rooms_chunk,
                    run_role,
                )
            }));
        }

        let encounter_prompt = build_encounter_prompt(request, pitch);
        let encounter_handle = scope.spawn(move || {
            run_validated_specialist(
                DesignDeskRole::EncounterDesigner,
                encounter_prompt,
                ENCOUNTER_DESIGNER_SYSTEM_PROMPT,
                parse_encounter_spec,
                run_role,
            )
        });

        let mut resolved_chunks = Vec::with_capacity(room_handles.len());
        for handle in room_handles {
            let res = handle
                .join()
                .map_err(|_| "environment designer worker panicked".to_string())?;
            resolved_chunks.push(res);
        }
        let encounter = encounter_handle
            .join()
            .map_err(|_| "encounter designer worker panicked".to_string())?;
        Ok::<_, String>((resolved_chunks, encounter))
    })?;

    let mut merged_rooms = Vec::new();
    let mut props = FloorPropsSpec::default();
    for (idx, chunk_res) in chunk_results.into_iter().enumerate() {
        let chunk = chunk_res?;
        if idx == 0 {
            apply_chunk_props(&chunk, &mut props);
        }
        merged_rooms.extend(chunk.rooms);
    }
    let ordered_rooms = order_rooms_by_skeleton(&request.rooms, merged_rooms);
    let encounters = encounter_result?;
    Ok((ordered_rooms, props, encounters))
}

fn run_validated_specialist<T, P, F>(
    role: DesignDeskRole,
    prompt: String,
    system_prompt: &str,
    parse: P,
    run_role: &F,
) -> Result<T, String>
where
    P: Fn(&str) -> Result<T, String>,
    F: Fn(DesignDeskRole, String, String) -> Result<String, String> + Sync,
{
    let mut last_error = String::new();
    for attempt in 1..=MAX_SUBCALL_ATTEMPTS {
        let raw = match run_role(role, prompt.clone(), system_prompt.to_string()) {
            Ok(raw) => raw,
            Err(error) => {
                last_error = format!("{} failed (attempt {attempt}): {error}", role.label());
                continue;
            }
        };
        match parse(&raw) {
            Ok(parsed) => return Ok(parsed),
            Err(error) => {
                last_error = format!("{} invalid JSON (attempt {attempt}): {error}", role.label());
            }
        }
    }
    Err(last_error)
}

fn apply_non_empty(source: &Option<String>, target: &mut String) {
    if let Some(v) = source.as_deref().filter(|s| !s.trim().is_empty()) {
        *target = v.to_string();
    }
}

fn apply_chunk_props(chunk: &FloorRoomsChunkSpec, props: &mut FloorPropsSpec) {
    apply_non_empty(&chunk.vault_key_name, &mut props.vault_key_name);
    apply_non_empty(&chunk.vault_key_inspect, &mut props.vault_key_inspect);
    apply_non_empty(&chunk.vault_treasure_name, &mut props.vault_treasure_name);
    apply_non_empty(
        &chunk.vault_treasure_inspect,
        &mut props.vault_treasure_inspect,
    );
    apply_non_empty(&chunk.vault_treasure_slot, &mut props.vault_treasure_slot);
    apply_non_empty(&chunk.spring_name, &mut props.spring_name);
    apply_non_empty(&chunk.spring_inspect, &mut props.spring_inspect);
}

fn order_rooms_by_skeleton(
    skeleton: &[SkeletonRoomBrief],
    rooms: Vec<GeneratedRoomFlavor>,
) -> Vec<GeneratedRoomFlavor> {
    let mut by_slot: BTreeMap<String, GeneratedRoomFlavor> = BTreeMap::new();
    for room in rooms {
        by_slot.entry(room.slot_id.clone()).or_insert(room);
    }
    let mut ordered = Vec::with_capacity(skeleton.len());
    for slot in skeleton {
        if let Some(room) = by_slot.remove(&slot.slot_id) {
            ordered.push(room);
        }
    }
    ordered.extend(by_slot.into_values());
    ordered
}

/// Combines all specialist stage outputs into the canonical [`GeneratedFloorSpec`].
pub fn assemble_floor_spec(
    pitch: FloorPitchSpec,
    rooms: Vec<GeneratedRoomFlavor>,
    props: FloorPropsSpec,
    encounters: FloorEncounterSpec,
    npc: GeneratedNpcFlavor,
) -> GeneratedFloorSpec {
    GeneratedFloorSpec {
        title: pitch.title,
        biome: pitch.biome,
        summary: pitch.summary,
        rooms,
        monsters: encounters.monsters,
        guardian: encounters.guardian,
        npc,
        vault_key_name: props.vault_key_name,
        vault_key_inspect: props.vault_key_inspect,
        vault_treasure_name: props.vault_treasure_name,
        vault_treasure_inspect: props.vault_treasure_inspect,
        vault_treasure_slot: props.vault_treasure_slot,
        spring_name: props.spring_name,
        spring_inspect: props.spring_inspect,
        tactical_plan: pitch.tactical_plan,
        chronicle_delta: pitch.chronicle_delta,
        quest_quarries: encounters.quest_quarries,
        next_floor_commissions: Vec::new(),
        npc_movements: pitch.npc_movements,
    }
}

pub fn parse_floor_pitch(raw: &str) -> Result<FloorPitchSpec, String> {
    let slice = extract_json_object(raw, "lead designer")?;
    let pitch: FloorPitchSpec =
        serde_json::from_str(slice).map_err(|e| format!("invalid pitch JSON: {e}"))?;
    if pitch.title.trim().is_empty() || pitch.biome.trim().is_empty() {
        return Err("floor pitch must include non-empty title and biome".to_string());
    }
    Ok(pitch)
}

pub fn parse_rooms_chunk(raw: &str) -> Result<FloorRoomsChunkSpec, String> {
    let slice = extract_json_object(raw, "environment designer")?;
    let chunk: FloorRoomsChunkSpec =
        serde_json::from_str(slice).map_err(|e| format!("invalid rooms chunk JSON: {e}"))?;
    if chunk.rooms.is_empty() {
        return Err("environment designer must return at least one room".to_string());
    }
    Ok(chunk)
}

pub fn parse_encounter_spec(raw: &str) -> Result<FloorEncounterSpec, String> {
    let slice = extract_json_object(raw, "encounter designer")?;
    let encounters: FloorEncounterSpec =
        serde_json::from_str(slice).map_err(|e| format!("invalid encounter JSON: {e}"))?;
    if encounters.guardian.name.trim().is_empty() {
        return Err("encounter spec must include a non-empty guardian name".to_string());
    }
    Ok(encounters)
}

pub fn parse_npc_flavor(raw: &str) -> Result<GeneratedNpcFlavor, String> {
    let slice = extract_json_object(raw, "character writer")?;
    #[derive(Deserialize)]
    struct WrappedNpc {
        npc: GeneratedNpcFlavor,
    }
    let npc = serde_json::from_str::<GeneratedNpcFlavor>(slice)
        .or_else(|_| serde_json::from_str::<WrappedNpc>(slice).map(|w| w.npc))
        .map_err(|e| format!("invalid NPC JSON: {e}"))?;
    if npc.name.trim().is_empty() {
        return Err("character writer must include a non-empty NPC name".to_string());
    }
    Ok(npc)
}

fn default_weapon_slot() -> String {
    "weapon".to_string()
}

fn default_spring_name() -> String {
    "Magic Spring".to_string()
}
