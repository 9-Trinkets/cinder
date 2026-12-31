//! Focused prompts for the four collaborating Design Desk specialists:
//! Lead Designer, Environment Designer, Encounter Designer, and Character Writer.

use super::chronicle_grounding::{format_chronicle_section, format_telemetry_section};
use super::design_desk::{FloorEncounterSpec, FloorPitchSpec};
use super::design_desk_quest_prompts::{
    format_character_quest_obligations, format_encounter_quest_obligations,
    format_environment_quest_obligations, format_lead_quest_context,
};
use super::profile_catalog::format_actor_profile_section;
use super::spec::{DungeonFloorRequest, GeneratedRoomFlavor, SkeletonRoomBrief};
use super::tactics::tactical_catalog_prompt;

pub(super) const LEAD_DESIGNER_SYSTEM_PROMPT: &str = "\
You are the Lead Dungeon Designer and Creative Director for an atmospheric fantasy dungeon-crawler RPG.
Your job is to establish a vivid, original floor identity starkly distinct from earlier floors,
compose a fresh tactical doctrine from the motif catalog that challenges the player's combat habits,
evolve the persistent campaign chronicle (arcs, factions, cast, rumors, and durable lore facts),
and give brief creative direction on whether this floor needs a dungeon NPC and whether the Guild
Commission Board should post a fresh story contract for the next floor below.
Never use mechanical jargon or numbers (HP, MP, damage, level) in narrative text.
Respond ONLY with a single valid JSON object matching the exact schema requested.";

pub(super) const ENVIRONMENT_DESIGNER_SYSTEM_PROMPT: &str = "\
You are the Environment & Level Designer for an atmospheric fantasy dungeon-crawler RPG.
Given a floor pitch and room layout skeleton, you write concise, evocative sensory room prose
(2-3 sentences max) and memorable landmarks. Only reference compass directions that actually appear
in each room's exits. Never use mechanical jargon or numbers (HP, MP, damage, level) in prose.
Respond ONLY with a single valid JSON object matching the exact schema requested.";

pub(super) const ENCOUNTER_DESIGNER_SYSTEM_PROMPT: &str = "\
You are the Encounter & Bestiary Designer for an atmospheric fantasy dungeon-crawler RPG.
Given a floor pitch, tactical doctrine, player combat profile, and authored combat profiles, you
author thematic monsters, species-appropriate trade drops, and a memorable Floor Guardian with a
distinctive relic. Select profile_id values strictly from the provided combat profile catalog.
Never invent numeric stats or item ids, and never use mechanical jargon in inspect_text or taunts.
Respond ONLY with a single valid JSON object matching the exact schema requested.";

pub(super) const CHARACTER_WRITER_SYSTEM_PROMPT: &str = "\
You are the Character & Quest Writer for an atmospheric fantasy dungeon-crawler RPG.
You receive the finished floor map, landmarks, bestiary, and Floor Guardian so you can write a
memorable Floor NPC who feels genuinely situated in this specific realm. Ground their greeting and
persona_notes in real landmarks, creatures, weaknesses, and the floor's tactical gimmick, while
honoring the campaign chronicle and prior player conversations. Put conversational lore in
persona_notes; reserve choices for tangible exchanges, rewards, or recruitment. Never use
mechanical jargon (HP, MP, damage, level) in dialogue or prose.
Respond ONLY with a single valid JSON object matching the exact schema requested.";

/// Stage 1: Lead Designer pitch prompt (floor theme, tactical doctrine, chronicle updates).
pub fn build_lead_pitch_prompt(request: &DungeonFloorRequest) -> String {
    let setting_line = format_surface_setting(request);
    let prior = format_previous_floors(request);
    let chronicle_section = format_chronicle_section(request);
    let telemetry_section = format_telemetry_section(request);
    let catalog_section = tactical_catalog_prompt(request.floor_number, request.threat_budget);
    let quest_context = format_lead_quest_context(request);
    let next_floor = request.floor_number.saturating_add(1);

    format!(
        "{setting_line}\nFloor Number: {floor}\nHero Level: {level}\nLocale: {locale}\n\n\
Previous Floors (choose a COMPLETELY DIFFERENT biome and mood):\n{prior}\n\n\
Campaign Chronicle & Player History (continue active arcs, reuse recurring cast when fitting, react to player deeds & conversations):\n{chronicle_section}\n\n\
Quest Landscape:\n{quest_context}\n\n\
World Fact Rules: Add at most 2 fact_updates. Use them only for durable non-mechanical lore established or inspired by prior events and conversations. Preserve existing fact ids and statements unless later evidence genuinely expands them. Use public only for broadly knowable truths; keep hidden discoveries gm_only. Never publish private conversation details or treat unsupported player claims as fact.\n\n\
Creative Direction Rules:\n\
- character_direction: Decide whether Floor {floor} should host a dungeon NPC (include_npc: true/false; leave occasional floors solitary for atmosphere unless a delivery recipient is required). When true, guide what kind of character or recurring cast member fits the narrative right now.\n\
- quest_direction: Decide whether the Guild Commission Board should post a fresh contract targeting Floor {next_floor} (post_commission: true/false). When true, review Existing Commissions So Far and vary archetypes and patrons across floors rather than repeating the previous floor's archetype. Available archetypes:\n\
  * investigate_site — study 2 mysterious carvings, shrines, or anomalies to uncover lore (no fetch items).\n\
  * deliver_parcel — carry a sealed dispatch or package from a surface patron down to a named NPC on Floor {next_floor}.\n\
  * retrieve_memento — search a fallen delver's pack or hidden cache for a lost personal keepsake.\n\
  * avenge_foe — hunt a named elite creature and bring back a physical trophy as proof.\n\
  * gather_flora / gather_monster_drop — harvest rare dungeon flora or monster reagents.\n\
  Specify a patron from across the world (city artisan, archivist, faction, surface Guild figure, grieving family, or recurring delver) using a concise personal name and craft/role (<Role> <Name>—invent a fresh original name), plus a 1-sentence story hook. Refer to the guild simply as \"the Guild\" or \"the Adventurers' Guild\"—never invent a new proper name for the guild or use meta terms like \"Surface Hub\". For a standalone commission, invent a BRAND-NEW patron not listed in Existing Commissions So Far, choose a DIFFERENT archetype from the most recent commission, and leave continues_quest_id empty (leave arc_title empty unless intentionally beginning a new multi-part arc). ONLY set continues_quest_id to a commission listed under Eligible Completed Sequel Candidates; for a sequel, keep its EXACT existing arc_title, reuse the same patron (or an explicitly connected colleague referencing the prior quest's patron and discovery), and build hook_guidance directly on what Part 1 uncovered while choosing a fresh archetype. Never set continues_quest_id to a posted or active commission.\n\n\
Player Combat Profile & Recent Doctrines (adapt tactics without repeating recent doctrines):\n{telemetry_section}\n\n\
Tactical Motif Catalog:\n{catalog_section}\n\n\
Return ONLY a valid JSON object with these exact keys:\n\
{{\n\
  \"title\": \"Floor Name\",\n\
  \"biome\": \"short biome phrase\",\n\
  \"summary\": \"1-2 sentence atmospheric overview of this floor\",\n\
  \"tactical_plan\": {{\"doctrine_name\": \"...\", \"summary\": \"...\", \"counterplay_hint\": \"...\", \"motifs\": [\"...\"]}},\n\
  \"chronicle_delta\": {{\"arc_updates\": [{{\"id\": \"...\", \"title\": \"...\", \"premise\": \"...\", \"stage\": \"foreshadowed|investigated|escalated|climax|resolved\", \"new_clue\": \"...\"}}], \"faction_updates\": [{{\"id\": \"...\", \"name\": \"...\", \"agenda\": \"...\", \"disposition_delta\": 0, \"notes\": \"...\"}}], \"cast_updates\": [{{\"id\": \"...\", \"name\": \"...\", \"role\": \"...\", \"goal\": \"...\", \"status\": \"delving|surface|missing|ally|rival\", \"relationship\": \"...\", \"note\": \"...\"}}], \"rumors\": [\"...\"], \"fact_updates\": [{{\"id\": \"stable_fact_id\", \"topics\": [\"names and phrases players may ask about\"], \"statement\": \"one durable objective lore fact\", \"kind\": \"mythology|species|location|history|culture|institution|other\", \"visibility\": \"gm_only|public\"}}]}},\n\
  \"character_direction\": {{\"include_npc\": true, \"guidance\": \"1 sentence describing who fits this floor and why\"}},\n\
  \"quest_direction\": {{\"post_commission\": true, \"archetype\": \"investigate_site|deliver_parcel|retrieve_memento|avenge_foe|gather_flora|gather_monster_drop\", \"patron_guidance\": \"concise patron name/role and motivation\", \"hook_guidance\": \"1 sentence narrative hook targeting Floor {next_floor}\", \"continues_quest_id\": \"\", \"arc_title\": \"\"}}\n\
}}",
        floor = request.floor_number,
        level = request.hero_level,
        locale = request.locale,
    )
}

/// Stage 2a: Environment Designer prompt for one chunk of room slots (plus floor props on chunk 0).
pub fn build_environment_chunk_prompt(
    request: &DungeonFloorRequest,
    pitch: &FloorPitchSpec,
    assigned_rooms: &[SkeletonRoomBrief],
    include_props: bool,
) -> String {
    let brief = format_pitch_brief(pitch);
    let assigned_json = serde_json::to_string_pretty(assigned_rooms).unwrap_or_default();
    let props_schema = if include_props {
        ",\n  \"vault_key_name\": \"...\", \"vault_key_inspect\": \"...\",\n  \"vault_treasure_name\": \"...\", \"vault_treasure_inspect\": \"...\", \"vault_treasure_slot\": \"weapon|armor|accessory\",\n  \"spring_name\": \"Magic Spring\", \"spring_inspect\": \"describe its floor-specific appearance without giving it another name\""
    } else {
        ""
    };
    let props_note = if include_props {
        "\nAlso author the floor's sealed vault key, vault treasure (slot: weapon|armor|accessory), and floor-themed Magic Spring inspect text."
    } else {
        ""
    };
    let setting_line = format_surface_setting(request);
    let quest_section = format_environment_quest_obligations(&request.quest_obligations);

    format!(
        "{setting_line}\nFloor Number: {floor}\nLocale: {locale}\n\n\
Floor Brief:\n{brief}{quest_section}\n\n\
Assigned Room Slots (provide one room entry per slot_id below; ONLY mention compass directions listed in that room's exits; subtly foreshadow the floor's tactical gimmick in room imagery):{props_note}\n{assigned_json}\n\n\
Return ONLY a valid JSON object with these exact keys:\n\
{{\n\
  \"rooms\": [{{\"slot_id\": \"...\", \"title\": \"...\", \"summary\": \"...\", \"inspect_text\": \"...\", \"landmark_name\": \"...\", \"landmark_inspect\": \"...\"}}]{props_schema}\n\
}}",
        floor = request.floor_number,
        locale = request.locale,
    )
}

/// Stage 2b: Encounter Designer prompt (4 themed monsters + Guardian + relic).
pub fn build_encounter_prompt(request: &DungeonFloorRequest, pitch: &FloorPitchSpec) -> String {
    let brief = format_pitch_brief(pitch);
    let telemetry_section = format_telemetry_section(request);
    let combat_profiles: Vec<_> = request
        .actor_profiles
        .iter()
        .filter(|profile| profile.combat_role.is_some())
        .cloned()
        .collect();
    let profile_section = format_actor_profile_section(&combat_profiles);
    let monster_schema = r#"4 objects using only provided combat profile ids (include a healer profile if the doctrine uses field_healers): {"name": "...", "inspect_text": "...", "profile_id": "...", "weakness": "fire|ice|arcane|physical", "resistance": "fire|ice|arcane|physical|null", "economic_drop": {"name": "...", "description": "...", "template": "trade_good|healing_tonic|mana_tonic"}}"#;
    let setting_line = format_surface_setting(request);
    let (quest_section, quarry_schema) =
        format_encounter_quest_obligations(&request.quest_obligations);

    format!(
        "{setting_line}\nFloor Number: {floor}\nHero Level: {level}\nLocale: {locale}\n\n\
Floor Brief:\n{brief}{quest_section}\n\n\
Player Combat Profile:\n{telemetry_section}\n\n\
Available Combat Actor Profiles (select profile_id strictly from this catalog; profiles own mechanics):\n{profile_section}\n\n\
Generated Item Rules: Provide only human-readable Title Case names (never snake_case ids), descriptions, and templates. The engine determines stats, prices, drop rates, and stable ids. For monster economic_drop, use \"trade_good\" for raw sellable monster spoils/trophies (fangs, shells, crystals, pelts—never named like potions or wearable gear), OR use \"healing_tonic\" / \"mana_tonic\" for usable restorative consumables dropped by herbal, alchemical, or healer creatures. Do not invent item ids or numeric mechanics.\n\n\
Return ONLY a valid JSON object with these exact keys:\n\
{{\n\
  \"monsters\": [{monster_schema}],\n\
  \"guardian\": {{\"name\": \"...\", \"inspect_text\": \"...\", \"weakness\": \"fire|ice|arcane\", \"resistance\": \"fire|ice|arcane|physical|null\", \"taunt_line\": \"...\", \"relic_name\": \"...\", \"relic_inspect\": \"...\", \"relic_slot\": \"weapon|armor|accessory\"}}{quarry_schema}\n\
}}",
        floor = request.floor_number,
        level = request.hero_level,
        locale = request.locale,
    )
}

/// Stage 3: Character Writer prompt grounded in the finished Stage 2 map and bestiary.
pub fn build_character_writer_prompt(
    request: &DungeonFloorRequest,
    pitch: &FloorPitchSpec,
    rooms: &[GeneratedRoomFlavor],
    encounters: &FloorEncounterSpec,
) -> String {
    let brief = format_pitch_brief(pitch);
    let chronicle_section = format_chronicle_section(request);
    let noncombat_profiles: Vec<_> = request
        .actor_profiles
        .iter()
        .filter(|profile| {
            profile.combat_role.is_none()
                && profile.capabilities.iter().any(|capability| {
                    matches!(
                        capability,
                        crate::content::types::ActorCapability::DungeonDelver
                            | crate::content::types::ActorCapability::Merchant
                    )
                })
        })
        .cloned()
        .collect();
    let profile_section = format_actor_profile_section(&noncombat_profiles);
    let map_digest = format_rooms_digest(rooms);
    let bestiary_digest = format_encounters_digest(encounters);
    let known_npcs_section = format_known_npcs_section(request);
    let available_items_section = format_available_items_section(request);
    let setting_line = format_surface_setting(request);
    let quest_section = format_character_quest_obligations(
        &request.quest_obligations,
        pitch.character_direction.as_ref(),
    );

    format!(
        "{setting_line}\nFloor Number: {floor}\nLocale: {locale}\n\n\
Floor Brief:\n{brief}{quest_section}\n\n\
Finished Floor Geography & Landmarks (reference real room titles and landmarks naturally):\n{map_digest}\n\n\
Finished Floor Bestiary & Guardian (reference real creatures, weaknesses, and the Guardian in greeting/hints):\n{bestiary_digest}\n\n\
Known Labyrinth Characters (every dungeon NPC is a persistent actor in the world — set actor_id to relocate one of these existing characters onto this floor while preserving their profiles, gear, and memories, OR set actor_id to null to introduce someone new):\n{known_npcs_section}\n\n\
Campaign Chronicle & Player History:\n{chronicle_section}\n\n\
Available Non-Combat Actor Profiles (for a NEW character, select optional profiles from this catalog; if relocating an existing actor_id, their established profile is preserved automatically; if selecting a merchant profile, provide 2-3 merchant_stock entries using template weapon|armor|accessory|healing_tonic|mana_tonic; otherwise merchant_stock must be empty):\n{profile_section}\n\n\
Available Supply Item IDs (ONLY use these exact ids for choice cost_item or reward_item; to gift a custom item instead, leave reward_item null and provide reward_blueprint):\n{available_items_section}\n\n\
NPC Authoring Rules: Put only the character's short given name in `name` (never include commas or epithets in `name`); put any epithet or role (e.g. \"the Whispered Scout\") in `title` (or `null` if none). Ground the NPC's greeting in this floor's real landmarks, monsters, and tactical gimmick. Put conversational lore and tips in persona_notes. Use choices ONLY for real mechanical outcomes—every choice MUST set at least one of reward_item, reward_blueprint, reward_gold, join_as_ally: true, or reveal_floor_map: true (which uncovers the full floor minimap). If a choice charges currency, set cost_gold to a positive integer (and never write a label or response about trading or paying currency unless cost_gold is set). Never create a cost_item or cost_gold trade that only promises lore or directions without setting a real reward field (use reveal_floor_map: true when trading for floor charts/directions). Write response_line as direct first-person spoken dialogue from the NPC (no surrounding quotes or third-person narration). Never invent item ids: cost_item and reward_item MUST be null or an exact id from Available Supply Item IDs. To gift a custom item or tonic, set reward_blueprint to {{\"name\": \"...\", \"description\": \"...\", \"template\": \"weapon|armor|accessory|trade_good|healing_tonic|mana_tonic\"}}.\n\n\
Return ONLY a valid JSON object with these exact keys:\n\
{{\n\
  \"actor_id\": \"optional_existing_known_npc_actor_id_or_null\",\n\
  \"name\": \"short given name only (e.g. Sylvaen)\",\n\
  \"title\": \"optional epithet or role (e.g. the Whispered Scout), or null\",\n\
  \"inspect_text\": \"...\",\n\
  \"greeting\": \"... (hint at floor tactic + real landmarks/creatures + story)\",\n\
  \"persona_notes\": [\"...\"],\n\
  \"profiles\": [\"optional noncombat profile id\"],\n\
  \"merchant_stock\": [{{\"name\": \"...\", \"description\": \"...\", \"template\": \"weapon|armor|accessory|healing_tonic|mana_tonic\"}}],\n\
  \"choices\": [{{\"id\": \"...\", \"label\": \"...\", \"response_line\": \"direct spoken dialogue from the NPC\", \"story_flag\": \"...\", \"deed_summary\": \"...\", \"cost_item\": null, \"cost_gold\": null, \"reward_item\": null, \"reward_blueprint\": null, \"reward_gold\": null, \"join_as_ally\": false, \"reveal_floor_map\": false}}]\n\
}}",
        floor = request.floor_number,
        locale = request.locale,
    )
}

fn format_available_items_section(request: &DungeonFloorRequest) -> String {
    if request.available_items.is_empty() {
        return "- (none; leave cost_item and reward_item null, or use reward_blueprint)"
            .to_string();
    }
    request
        .available_items
        .iter()
        .map(|item| format!("- {} ({})", item.id, item.label))
        .collect::<Vec<_>>()
        .join("\n")
}

fn format_known_npcs_section(request: &DungeonFloorRequest) -> String {
    if request.known_npcs.is_empty() {
        return "- None yet — introduce the first persistent delver or trader on this floor."
            .to_string();
    }
    request
        .known_npcs
        .iter()
        .map(|npc| {
            let profiles = if npc.profiles.is_empty() {
                "none".to_string()
            } else {
                npc.profiles.join(", ")
            };
            let met = if npc.interacted {
                ", spoke with player"
            } else {
                ""
            };
            let display = match npc
                .title
                .as_deref()
                .map(str::trim)
                .filter(|title| !title.is_empty())
            {
                Some(title) => format!("{}, {}", npc.name, title),
                None => npc.name.clone(),
            };
            format!(
                "- [{}] {} (profiles: {}, last Floor {}{}): {}",
                npc.actor_id, display, profiles, npc.last_floor, met, npc.summary
            )
        })
        .collect::<Vec<_>>()
        .join("\n")
}

pub(super) fn format_surface_setting(request: &DungeonFloorRequest) -> String {
    if request.surface_locations.is_empty() {
        "Setting: Surface settlement above the dungeon".to_string()
    } else {
        format!(
            "Surface Landmarks: {}",
            request.surface_locations.join(", ")
        )
    }
}

fn format_previous_floors(request: &DungeonFloorRequest) -> String {
    if request.previous_floors.is_empty() {
        "None yet — this is the very first floor below the surface.".to_string()
    } else {
        request
            .previous_floors
            .iter()
            .map(|f| {
                format!(
                    "- Floor {}: {} ({}) — {}",
                    f.floor_number, f.title, f.biome, f.summary
                )
            })
            .collect::<Vec<_>>()
            .join("\n")
    }
}

fn format_pitch_brief(pitch: &FloorPitchSpec) -> String {
    let mut lines = vec![
        format!("- Title: {}", pitch.title),
        format!("- Biome: {}", pitch.biome),
        format!("- Summary: {}", pitch.summary),
    ];
    if let Some(plan) = &pitch.tactical_plan {
        lines.push(format!(
            "- Tactical Doctrine: {} [{}] — {} (Counterplay hint: {})",
            plan.doctrine_name,
            plan.motifs.join(", "),
            plan.summary,
            plan.counterplay_hint
        ));
    }
    lines.join("\n")
}

fn format_rooms_digest(rooms: &[GeneratedRoomFlavor]) -> String {
    if rooms.is_empty() {
        return "- (no rooms authored yet)".to_string();
    }
    rooms
        .iter()
        .map(|room| {
            if room.landmark_name.trim().is_empty() {
                format!("- [{}] {}", room.slot_id, room.title)
            } else {
                format!(
                    "- [{}] {} (landmark: {})",
                    room.slot_id, room.title, room.landmark_name
                )
            }
        })
        .collect::<Vec<_>>()
        .join("\n")
}

fn format_encounters_digest(encounters: &FloorEncounterSpec) -> String {
    let mut lines = Vec::new();
    for mob in &encounters.monsters {
        let res = mob.resistance.as_deref().unwrap_or("none");
        lines.push(format!(
            "- Monster: {} (weak to {}, resists {})",
            mob.name, mob.weakness, res
        ));
    }
    let g = &encounters.guardian;
    let g_res = g.resistance.as_deref().unwrap_or("none");
    lines.push(format!(
        "- Floor Guardian: {} (weak to {}, resists {}, relic: {})",
        g.name, g.weakness, g_res, g.relic_name
    ));
    lines.join("\n")
}
