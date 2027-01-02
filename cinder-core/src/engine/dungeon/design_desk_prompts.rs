//! Focused prompts for the four collaborating Design Desk specialists:
//! Lead Designer, Environment Designer, Encounter Designer, and Character Writer.

use super::cast_context::KnownDungeonNpc;
use super::chronicle_grounding::{
    format_chronicle_section, format_chronicle_section_with_scope, format_telemetry_section,
};
use super::design_desk::{FloorEncounterSpec, FloorPitchSpec};
use super::design_desk_quest_prompts::{
    format_character_quest_obligations, format_encounter_quest_obligations,
    format_environment_quest_obligations, format_lead_quest_context,
};
use super::profile_catalog::{ActorProfileBrief, format_actor_profile_section};
use super::spec::{DungeonFloorRequest, GeneratedRoomFlavor, SkeletonRoomBrief};
use super::tactics::tactical_catalog_prompt;

pub(super) const LEAD_DESIGNER_SYSTEM_PROMPT: &str = "\
You are the Lead Dungeon Designer and Creative Director for an atmospheric fantasy dungeon-crawler RPG.
Your job is to establish a vivid, original floor identity starkly distinct from earlier floors,
compose a fresh tactical doctrine from the motif catalog that challenges the player's combat habits,
evolve the persistent campaign chronicle (arcs, factions, cast, rumors, and durable lore facts),
and decide whether this floor should host a dungeon NPC.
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
persona_notes; reserve choices for tangible exchanges, rewards, or floor charts (combat-capable
delvers are automatically recruitable by the engine—never author a recruitment choice). Never use
mechanical jargon (HP, MP, damage, level) in dialogue or prose.
Respond ONLY with a single valid JSON object matching the exact schema requested.";

/// Stage 1: Lead Designer pitch prompt (floor theme, tactical doctrine,
/// chronicle updates, optional new-NPC direction, and existing-NPC lifecycle).
pub fn build_lead_pitch_prompt(
    request: &DungeonFloorRequest,
    introduce_new_npc: bool,
    assigned_npc_profile: Option<&ActorProfileBrief>,
) -> String {
    let prior = format_previous_floors(request);
    let chronicle_section = format_chronicle_section(request);
    let telemetry_section = format_telemetry_section(request);
    let catalog_section = tactical_catalog_prompt(request.floor_number, request.threat_budget);
    let quest_context = format_lead_quest_context(request);
    let quest_block = if quest_context.is_empty() {
        String::new()
    } else {
        format!("\n\nFloor Quest Obligations:\n{quest_context}")
    };
    let char_rule = if introduce_new_npc {
        let profile_note = assigned_npc_profile
            .map(|p| {
                format!(
                    " with the assigned role/profile \"{}\" ({})",
                    p.id, p.description
                )
            })
            .unwrap_or_default();
        format!(
            "New NPC Direction: A dungeon NPC WILL debut on Floor {}{profile_note}. Set character_direction.include_npc to true and describe what kind of character fits the role and floor. The Character Writer can use an unintroduced campaign character or invent someone new. Never schedule a Current Party Companion.",
            request.floor_number
        )
    } else {
        format!(
            "New NPC Direction: No brand-new NPC is being introduced on Floor {} (existing NPCs may still descend onto it below). Set character_direction.include_npc to false and guidance to \"\".",
            request.floor_number
        )
    };
    let (existing_npcs_block, movements_schema) = format_existing_npc_lifecycle_block(request);

    format!(
        "Floor Number: {floor}\nHero Level: {level}\nLocale: {locale}\n\n\
Previous Floors (choose a COMPLETELY DIFFERENT underground biome and mood):\n{prior}\n\n\
Campaign Chronicle & Player History (advance active story threads reactively based on player deeds, conversations, and party/cast history):\n{chronicle_section}{quest_block}{existing_npcs_block}\n\n\
Story Thread Direction: If there is an unresolved thread in Active Story Threads that fits this floor and recent player interactions, spotlight ONE thread in `story_focus` (`arc_id`, `beat_goal`, `is_climax`). Set `is_climax` to true only when that thread is already at `escalated` or `climax` (or has 2+ discoveries) and is ready for a satisfying payoff on this floor; otherwise advance it reactively through `chronicle_delta.arc_updates` (updating `stage`, `tension`, `involved_actors`, and `new_clue`). Once all active threads resolve, you may seed a new thread grounded in world history and player deeds. Set `story_focus` to null if this floor should stand on its own.\n\n\
World Fact Rules: Add at most 2 fact_updates. Use them only for durable non-mechanical lore established or inspired by prior events and conversations. Preserve existing fact ids and statements unless later evidence genuinely expands them. Use public only for broadly knowable truths; keep hidden discoveries gm_only. Never publish private conversation details or treat unsupported player claims as fact.\n\n\
{char_rule}\n\n\
Player Combat Profile & Recent Doctrines (adapt tactics without repeating recent doctrines):\n{telemetry_section}\n\n\
Tactical Motif Catalog:\n{catalog_section}\n\n\
Return ONLY a valid JSON object with these exact keys:\n\
{{\n\
  \"title\": \"Floor Name\",\n\
  \"biome\": \"short biome phrase\",\n\
  \"summary\": \"1-2 sentence atmospheric overview of this floor\",\n\
  \"tactical_plan\": {{\"doctrine_name\": \"...\", \"summary\": \"...\", \"counterplay_hint\": \"...\", \"motifs\": [\"...\"]}},\n\
  \"story_focus\": {{\"arc_id\": \"existing_or_new_arc_id\", \"beat_goal\": \"1 concise sentence on how Floor {floor} advances or resolves this thread\", \"is_climax\": false}},\n\
  \"chronicle_delta\": {{\"arc_updates\": [{{\"id\": \"...\", \"title\": \"...\", \"premise\": \"...\", \"stage\": \"foreshadowed|investigated|escalated|climax|resolved\", \"tension\": \"current active question or complication\", \"involved_actors\": [\"NPC names\"], \"new_clue\": \"...\", \"resolution\": null}}], \"faction_updates\": [{{\"id\": \"...\", \"name\": \"...\", \"agenda\": \"...\", \"disposition_delta\": 0, \"notes\": \"...\"}}], \"cast_updates\": [{{\"id\": \"...\", \"name\": \"...\", \"role\": \"...\", \"goal\": \"...\", \"status\": \"delving|surface|missing|rival\", \"relationship\": \"...\", \"note\": \"...\"}}], \"rumors\": [\"...\"], \"fact_updates\": [{{\"id\": \"stable_fact_id\", \"topics\": [\"names and phrases players may ask about\"], \"statement\": \"one durable objective lore fact\", \"kind\": \"mythology|species|location|history|culture|institution|other\", \"visibility\": \"gm_only|public\"}}]}},\n\
  \"character_direction\": {{\"include_npc\": {include_npc}, \"guidance\": \"...\"}}{movements_schema}\n\
}}",
        floor = request.floor_number,
        level = request.hero_level,
        locale = request.locale,
        include_npc = introduce_new_npc,
    )
}

fn format_existing_npc_lifecycle_block(request: &DungeonFloorRequest) -> (String, &'static str) {
    if request.known_npcs.is_empty() {
        return (String::new(), "");
    }
    let lines: Vec<String> = request
        .known_npcs
        .iter()
        .map(|npc| {
            let display = npc_display_with_title(npc);
            let profiles = if npc.profiles.is_empty() {
                "none".to_string()
            } else {
                npc.profiles.join(", ")
            };
            let interactions = npc
                .interaction_summary
                .as_deref()
                .unwrap_or(if npc.interacted {
                    "Spoke with player"
                } else {
                    "None yet"
                });
            let quests = if npc.related_quests.is_empty() {
                "None".to_string()
            } else {
                npc.related_quests.join("; ")
            };
            format!(
                "- [{}] {} — currently on Floor {} (profiles: {})\n  Story: {}\n  Player interactions: {}\n  Related quests: {}",
                npc.actor_id, display, npc.last_floor, profiles, npc.summary, interactions, quests
            )
        })
        .collect();
    let block = format!(
        "\n\nExisting Dungeon NPCs (alive, unrecruited, still in the dungeon — decide ONE action per listed actor_id based on their character story, player interactions, and related quests):\n\
- \"stay\": remain on their current floor (prefer this if they still have unfinished business or hold an uncollected parcel for the player).\n\
- \"descend\": move down one level (from current floor N to Floor N+1).\n\
- \"leave\": finish their delve and leave the dungeon for the surface (never pick \"leave\" if holding an uncollected parcel).\n{}",
        lines.join("\n")
    );
    let schema = ",\n  \"npc_movements\": [{\"actor_id\": \"exact_actor_id\", \"action\": \"stay|descend|leave\", \"reason\": \"1 concise sentence grounded in story/interactions/quests\"}]";
    (block, schema)
}

fn npc_display_with_title(npc: &KnownDungeonNpc) -> String {
    match npc
        .title
        .as_deref()
        .map(str::trim)
        .filter(|title| !title.is_empty())
    {
        Some(title) => format!("{}, {}", npc.name, title),
        None => npc.name.clone(),
    }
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
    let quest_section = format_environment_quest_obligations(&request.quest_obligations);

    format!(
        "Floor Number: {floor}\nLocale: {locale}\n\n\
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
    let setting_species = request
        .chronicle
        .facts
        .iter()
        .filter(|fact| {
            fact.id.starts_with("campaign_")
                && fact.kind == super::WorldFactKind::Species
                && fact.visibility == super::WorldFactVisibility::Public
        })
        .map(|fact| fact.statement.as_str())
        .collect::<Vec<_>>()
        .join("\n");
    let telemetry_section = format_telemetry_section(request);
    let combat_profiles: Vec<_> = request
        .actor_profiles
        .iter()
        .filter(|profile| profile.combat_role.is_some())
        .cloned()
        .collect();
    let profile_section = format_actor_profile_section(&combat_profiles);
    let monster_schema = r#"4 objects using only provided combat profile ids (include a healer profile if the doctrine uses field_healers): {"name": "...", "inspect_text": "...", "profile_id": "...", "weakness": "fire|ice|arcane|physical", "resistance": "fire|ice|arcane|physical|null", "economic_drop": {"name": "...", "description": "...", "template": "trade_good|healing_tonic|mana_tonic"}}"#;
    let (quest_section, quarry_schema) =
        format_encounter_quest_obligations(&request.quest_obligations);

    format!(
        "Floor Number: {floor}\nHero Level: {level}\nLocale: {locale}\n\n\
Floor Brief:\n{brief}{quest_section}\n\n\
Campaign species and ecology (use a fitting dungeon creature when appropriate; preserve authored mechanics):\n{setting_species}\n\n\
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
    descending_here: &[(&KnownDungeonNpc, &str)],
    assigned_npc_profile: Option<&ActorProfileBrief>,
) -> String {
    let brief = format_pitch_brief(pitch);
    let chronicle_section = format_chronicle_section_with_scope(request, false);
    let (profile_header, profile_section) =
        format_assigned_npc_profile_block(request, assigned_npc_profile);
    let map_digest = format_rooms_digest(rooms);
    let bestiary_digest = format_encounters_digest(encounters);
    let known_npcs_section = format_known_npcs_section(request, descending_here);
    let debut_cast = crate::engine::campaign::format_debut_cast(&request.available_campaign_cast);
    let name_brief = crate::engine::naming::npc_name_briefs(request.roll_seed, 1);
    let available_items_section = format_available_items_section(request);
    let quest_section = format_character_quest_obligations(
        &request.quest_obligations,
        pitch.character_direction.as_ref(),
    );

    format!(
        "Floor Number: {floor}\nLocale: {locale}\n\n\
Floor Brief:\n{brief}{quest_section}\n\n\
Finished Floor Geography & Landmarks (reference real room titles and landmarks naturally):\n{map_digest}\n\n\
Finished Floor Bestiary & Guardian (reference real creatures, weaknesses, and the Guardian in greeting/hints):\n{bestiary_digest}\n\n\
Existing Labyrinth Characters (their movement is handled separately; do not duplicate them):\n{known_npcs_section}\n\n\
{debut_cast}\n\n\
When inventing an original character (actor_id: null), coin a name that fits this sound brief, adapted to the requested language and script:\n{name_brief}\nDo not apply the sound brief to established characters or reuse an existing character's name.\n\n\
Campaign Chronicle & Player History:\n{chronicle_section}\n\n\
{profile_header}:\n{profile_section}\n\n\
Available Supply Item IDs (ONLY use these exact ids for choice cost_item or reward_item; to gift a custom item instead, leave reward_item null and provide reward_blueprint):\n{available_items_section}\n\n\
NPC Authoring Rules: Put only the character's short given name in `name` (never include commas or epithets in `name`); put any optional epithet or role in `title` (or `null` if none). Ground the NPC's greeting in this floor's real landmarks, monsters, and tactical gimmick. Put conversational lore and tips in persona_notes. Use choices ONLY for real mechanical outcomes—every choice MUST set at least one of reward_item, reward_blueprint, reward_gold, or reveal_floor_map: true (which uncovers the full floor minimap). Never author a party-recruitment choice (the engine automatically makes combat-capable delvers recruitable). If a choice charges currency, set cost_gold to a positive integer (and never write a label or response about trading or paying currency unless cost_gold is set). Never create a cost_item or cost_gold trade that only promises lore or directions without setting a real reward field (use reveal_floor_map: true when trading for floor charts/directions). Write response_line as direct first-person spoken dialogue from the NPC (no surrounding quotes or third-person narration). Never invent item ids: cost_item and reward_item MUST be null or an exact id from Available Supply Item IDs. To gift a custom item or tonic, set reward_blueprint to {{\"name\": \"...\", \"description\": \"...\", \"template\": \"weapon|armor|accessory|trade_good|healing_tonic|mana_tonic\"}}.\n\n\
Return ONLY a valid JSON object with these exact keys:\n\
{{\n\
  \"actor_id\": null,\n\
  \"name\": \"short given name only\",\n\
  \"title\": \"optional short epithet or role, or null\",\n\
  \"inspect_text\": \"...\",\n\
  \"greeting\": \"... (hint at floor tactic + real landmarks/creatures + story)\",\n\
  \"recruitment_line\": \"one or two sentences in this delver's own voice accepting an invitation to the party; null if the assigned profile cannot join\",\n\
  \"persona_notes\": [\"...\"],\n\
  \"profiles\": [\"assigned noncombat profile id\"],\n\
  \"merchant_stock\": [{{\"name\": \"...\", \"description\": \"...\", \"template\": \"weapon|armor|accessory|healing_tonic|mana_tonic\"}}],\n\
  \"choices\": [{{\"id\": \"...\", \"label\": \"...\", \"response_line\": \"direct spoken dialogue from the NPC\", \"story_flag\": \"...\", \"deed_summary\": \"...\", \"cost_item\": null, \"cost_gold\": null, \"reward_item\": null, \"reward_blueprint\": null, \"reward_gold\": null, \"reveal_floor_map\": false}}]\n\
}}",
        floor = request.floor_number,
        locale = request.locale,
    )
}

fn format_assigned_npc_profile_block(
    request: &DungeonFloorRequest,
    assigned: Option<&ActorProfileBrief>,
) -> (String, String) {
    if let Some(profile) = assigned {
        let is_merchant = profile
            .capabilities
            .contains(&crate::content::types::ActorCapability::Merchant);
        let stock_rule = if is_merchant {
            "provide 2-3 merchant_stock entries using template weapon|armor|accessory|healing_tonic|mana_tonic"
        } else {
            "merchant_stock MUST be [] (empty)"
        };
        let header = format!(
            "Assigned Non-Combat Actor Profile (set profiles to [\"{}\"] and author the character's identity, gear imagery, and notes to fit this role; {stock_rule})",
            profile.id
        );
        return (header, format_actor_profile_section(&[profile.clone()]));
    }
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
    (
        "Available Non-Combat Actor Profiles (select optional profiles from this catalog; if selecting a merchant profile, provide 2-3 merchant_stock entries using template weapon|armor|accessory|healing_tonic|mana_tonic; otherwise merchant_stock must be empty)".to_string(),
        format_actor_profile_section(&noncombat_profiles),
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

fn format_known_npcs_section(
    request: &DungeonFloorRequest,
    descending_here: &[(&KnownDungeonNpc, &str)],
) -> String {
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
            let arriving = descending_here
                .iter()
                .any(|(d, _)| d.actor_id == npc.actor_id);
            let status = if arriving {
                ", also descending onto this floor"
            } else if npc.interacted {
                ", spoke with player"
            } else {
                ""
            };
            format!(
                "- [{}] {} (profiles: {}, Floor {}{}): {}",
                npc.actor_id,
                npc_display_with_title(npc),
                profiles,
                npc.last_floor,
                status,
                npc.summary
            )
        })
        .collect::<Vec<_>>()
        .join("\n")
}

pub(super) fn format_previous_floors(request: &DungeonFloorRequest) -> String {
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
    if let Some(focus) = pitch.story_focus.as_ref().filter(|f| f.is_active()) {
        let cadence = if focus.is_climax {
            "climax payoff"
        } else {
            "developing beat"
        };
        lines.push(format!(
            "- Story Thread Focus [{}] ({cadence}): {}",
            focus.arc_id.trim(),
            focus.beat_goal.trim()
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
