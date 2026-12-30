//! Story-focused prompt builders for Stage 4 (`QuestDesigner`) and quest
//! obligation briefs injected into Design Desk Stages 2 and 3.

use super::chronicle_grounding::format_chronicle_section;
use super::design_desk::{FloorEncounterSpec, FloorPitchSpec};
use super::quests::QuestObligation;
use super::spec::{DungeonFloorRequest, GeneratedNpcFlavor, GeneratedRoomFlavor};

pub(super) const QUEST_DESIGNER_SYSTEM_PROMPT: &str = "\
You are the Quest & Lore Designer for an atmospheric fantasy dungeon-crawler RPG.
After a floor has been designed—including its rooms, creatures, and the delver or trader camped
there—you author ONE optional, story-driven Guild Commission Board contract targeting the NEXT
uncharted floor below (Floor N+1).
Your commissions should feel personal, grounded, and evocative: they grow out of the campaign
chronicle, recurring characters, factions, recent player conversations, or discoveries just made
on the current floor. Vary archetypes across floors: mix lost mementos, vendettas against named
creatures (yielding a physical trophy as proof), and gathering rare flora or monster reagents.
Never invent numeric rewards, item ids, or mechanical jargon (HP, MP, damage, level).
You may return {\"commission\": null} if no fresh commission feels earned right now.
Respond ONLY with a single valid JSON object matching the exact schema requested.";

/// Prompt note injected into Stage 2a (`EnvironmentDesigner`) for flora and
/// memento obligations targeting the current floor.
pub(super) fn format_environment_quest_obligations(obligations: &[QuestObligation]) -> String {
    let env_items: Vec<String> = obligations
        .iter()
        .filter(|ob| matches!(ob.archetype.as_str(), "gather_flora" | "retrieve_memento"))
        .map(|ob| {
            format!(
                "- [{}] \"{}\" (Patron: {}): {} — Target: {} ({})",
                ob.archetype, ob.title, ob.patron_name, ob.story, ob.target_name, ob.target_detail
            )
        })
        .collect();
    if env_items.is_empty() {
        return String::new();
    }
    format!(
        "\n\nActive Quest Obligations on this Floor (subtly weave sensory hints of these flora or lost keepsake caches into one or two non-entrance chamber descriptions; the engine places the interactive features deterministically):\n{}",
        env_items.join("\n")
    )
}

/// Prompt note and optional JSON field guidance injected into Stage 2b
/// (`EncounterDesigner`) for monster-drop and `avenge_foe` quarry obligations.
pub(super) fn format_encounter_quest_obligations(
    obligations: &[QuestObligation],
) -> (String, String) {
    let enc_items: Vec<&QuestObligation> = obligations
        .iter()
        .filter(|ob| matches!(ob.archetype.as_str(), "avenge_foe" | "gather_monster_drop"))
        .collect();
    if enc_items.is_empty() {
        return (String::new(), String::new());
    }
    let lines: Vec<String> = enc_items
        .iter()
        .map(|ob| {
            format!(
                "- [{}] quest_id=\"{}\" | \"{}\" (Patron: {}): {} — Target: {} ({})",
                ob.archetype,
                ob.quest_id,
                ob.title,
                ob.patron_name,
                ob.story,
                ob.target_name,
                ob.target_detail
            )
        })
        .collect();
    let has_quarry = enc_items.iter().any(|ob| ob.archetype == "avenge_foe");
    let section = format!(
        "\n\nQuest Encounter Obligations on this Floor (for each avenge_foe obligation, include a matching entry in quest_quarries with a biome-fitted inspect_text, combat profile_id from the catalog, and elemental weakness/resistance):\n{}",
        lines.join("\n")
    );
    let schema = if has_quarry {
        ",\n  \"quest_quarries\": [{\"quest_id\": \"exact_quest_id\", \"inspect_text\": \"...\", \"profile_id\": \"combat_profile_id\", \"weakness\": \"fire|ice|arcane|physical\", \"resistance\": \"fire|ice|arcane|physical|null\"}]"
    } else {
        ""
    };
    (section, schema.to_string())
}

/// Prompt note injected into Stage 3 (`CharacterWriter`) so Floor `F`'s NPC
/// knows about commissions targeting Floor `F` and can mention or hint at them.
pub(super) fn format_character_quest_obligations(obligations: &[QuestObligation]) -> String {
    if obligations.is_empty() {
        return String::new();
    }
    let lines: Vec<String> = obligations
        .iter()
        .map(|ob| {
            format!(
                "- \"{}\" (Patron: {}, {}): {} — Target: {}",
                ob.title, ob.patron_name, ob.archetype, ob.story, ob.target_name
            )
        })
        .collect();
    format!(
        "\n\nGuild Commissions Targeting This Floor (the floor NPC may naturally mention rumors or practical hints about these in persona_notes or greeting if fitting):\n{}",
        lines.join("\n")
    )
}

/// Stage 4: Quest Designer prompt grounded in the chronicle, prior commissions,
/// and the finished Floor `F` rooms, bestiary, and NPC.
pub fn build_quest_designer_prompt(
    request: &DungeonFloorRequest,
    pitch: &FloorPitchSpec,
    rooms: &[GeneratedRoomFlavor],
    encounters: &FloorEncounterSpec,
    npc: &GeneratedNpcFlavor,
) -> String {
    let next_floor = request.floor_number.saturating_add(1);
    let chronicle_section = format_chronicle_section(request);
    let history_section = format_quest_history(request);
    let landmarks: Vec<String> = rooms
        .iter()
        .filter(|r| !r.landmark_name.trim().is_empty())
        .take(4)
        .map(|r| format!("{} ({})", r.title, r.landmark_name))
        .collect();
    let creatures: Vec<&str> = encounters
        .monsters
        .iter()
        .map(|m| m.name.as_str())
        .collect();
    let npc_notes = npc.persona_notes.join(" ");

    format!(
        "World: {title}\nJust-Designed Floor: Floor {floor} — {floor_title} ({biome})\nTarget Floor for New Commission: Floor {next_floor}\nLocale: {locale}\n\n\
Current Floor Highlights:\n- Summary: {summary}\n- Landmarks: {landmarks}\n- Creatures: {creatures}\n- Guardian: {guardian}\n- Floor NPC: {npc_name} — {npc_inspect} (Notes: {npc_notes})\n\n\
Campaign Chronicle & Player Conversations (draw patrons, mysteries, or consequences from these—or introduce a fresh city patron or link to {npc_name}):\n{chronicle_section}\n\n\
Existing Commissions (DO NOT duplicate patrons, titles, or repeat the same archetype back-to-back):\n{history_section}\n\n\
Author ONE story-driven Guild Commission Board contract targeting Floor {next_floor}, OR return {{\"commission\": null}} if you prefer to leave the board quiet.\n\
Choose archetype from: \"retrieve_memento\", \"avenge_foe\", \"gather_flora\", or \"gather_monster_drop\".\n\
Field rules by archetype:\n\
- retrieve_memento: set target_label/target_description (the personal keepsake), location_label/location_inspect (the fallen pack/cache/shrine where it rests), and discovery_note (1 evocative sentence shown when found).\n\
- avenge_foe: set quarry_name/quarry_inspect (the named predator/monster to hunt on Floor {next_floor}) AND target_label/target_description (the physical trophy item it drops as proof for the Guild Hall).\n\
- gather_flora: set target_label/target_description (reagent item), location_label/location_inspect (harvestable dungeon plant/fungus/mineral cluster), and required_count (2 or 3).\n\
- gather_monster_drop: set target_label/target_description (monster drop reagent) and required_count (2 or 3).\n\
Always include a durable lore_fact_id, lore_topics, and lore_statement (1 objective world-lore sentence revealed when completed).\n\n\
Return ONLY a valid JSON object matching this exact schema:\n\
{{\n\
  \"commission\": {{\n\
    \"archetype\": \"retrieve_memento|avenge_foe|gather_flora|gather_monster_drop\",\n\
    \"title\": \"Short evocative commission title\",\n\
    \"patron_name\": \"Name and role of patron (may be {npc_name}, a recurring character, or a city patron)\",\n\
    \"story\": \"2 sentences explaining why this matters and how it connects to the Labyrinth or Floor {floor}\",\n\
    \"target_label\": \"Item / keepsake / trophy name\",\n\
    \"target_description\": \"1-2 sentence item inspection text\",\n\
    \"location_label\": \"Cache or flora cluster name (empty for avenge_foe or gather_monster_drop)\",\n\
    \"location_inspect\": \"1-2 sentence feature inspection text\",\n\
    \"discovery_note\": \"1 sentence narration when found (for retrieve_memento)\",\n\
    \"quarry_name\": \"Named creature (for avenge_foe only)\",\n\
    \"quarry_inspect\": \"1-2 sentence creature description (for avenge_foe only)\",\n\
    \"required_count\": 2,\n\
    \"lore_fact_id\": \"stable_snake_case_id\",\n\
    \"lore_topics\": [\"topic 1\", \"topic 2\"],\n\
    \"lore_statement\": \"One durable world-lore fact established when this commission is completed.\"\n\
  }}\n\
}}",
        title = request.world_title,
        floor = request.floor_number,
        floor_title = pitch.title,
        biome = pitch.biome,
        locale = request.locale,
        summary = pitch.summary,
        landmarks = if landmarks.is_empty() {
            "none".to_string()
        } else {
            landmarks.join(", ")
        },
        creatures = if creatures.is_empty() {
            "none".to_string()
        } else {
            creatures.join(", ")
        },
        guardian = encounters.guardian.name,
        npc_name = npc.name,
        npc_inspect = npc.inspect_text,
    )
}

fn format_quest_history(request: &DungeonFloorRequest) -> String {
    if request.existing_quests.is_empty() {
        return "- None yet.".to_string();
    }
    request
        .existing_quests
        .iter()
        .map(|q| {
            format!(
                "- Floor {} [{} · {}]: \"{}\" (Patron: {})",
                q.target_floor, q.archetype, q.status, q.title, q.patron_name
            )
        })
        .collect::<Vec<_>>()
        .join("\n")
}
