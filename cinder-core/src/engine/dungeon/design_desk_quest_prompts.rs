//! Lead Designer creative direction types, Stage 4 (`QuestDesigner`) prompt
//! builder, and quest obligation briefs injected into Design Desk Stages 1–3.

use super::chronicle_grounding::format_chronicle_section;
use super::design_desk::{FloorEncounterSpec, FloorPitchSpec};
use super::quests::{GeneratedCommissionSpec, QuestObligation};
use super::spec::{
    DungeonFloorRequest, GeneratedNpcFlavor, GeneratedRoomFlavor, extract_json_object,
};
use serde::{Deserialize, Serialize};

fn default_true() -> bool {
    true
}

/// Creative direction from Stage 1 (`LeadDesigner`) deciding whether this floor
/// features a dungeon NPC and what role/story hook fits the current narrative.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CharacterDirectionBrief {
    #[serde(default = "default_true")]
    pub include_npc: bool,
    #[serde(default)]
    pub guidance: String,
}

impl Default for CharacterDirectionBrief {
    fn default() -> Self {
        Self {
            include_npc: true,
            guidance: String::new(),
        }
    }
}

/// Creative direction from Stage 1 (`LeadDesigner`) deciding whether to post a
/// fresh Guild Commission for Floor `F + 1`, plus patron and archetype guidance.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct QuestDirectionBrief {
    #[serde(default)]
    pub post_commission: bool,
    #[serde(default)]
    pub archetype: String,
    #[serde(default)]
    pub patron_guidance: String,
    #[serde(default)]
    pub hook_guidance: String,
}

pub(super) const QUEST_DESIGNER_SYSTEM_PROMPT: &str = "\
You are the Quest & Lore Designer for an atmospheric fantasy dungeon-crawler RPG.
Guided by the Lead Designer's creative brief, the campaign chronicle, and the finished floor,
you author ONE vivid, story-driven Guild Commission Board contract targeting the NEXT uncharted
floor below (Floor N+1).
Patrons should come from across the living world: surface artisans, archivists, grieving families,
Guild factions, surface Guild figures (like provisioners or shrine keepers), or occasionally a
recurring delver—follow the Lead Designer's patron_guidance rather than defaulting to the current
floor's NPC.
Support all five quest styles cleanly: lore investigations (2 sites to examine, no fetch items),
surface-to-dungeon parcel deliveries (carried down to a named recipient NPC on Floor N+1),
lost mementos, vendettas against named creatures (dropping a physical trophy proof), and gathering
rare flora or monster reagents.
Never invent numeric rewards, item ids, or mechanical jargon (HP, MP, damage, level). Write all
item, site, and creature names in natural Title Case (never snake_case).
You may return {\"commission\": null} if no fresh commission feels earned right now.
Respond ONLY with a single valid JSON object matching the exact schema requested.";

/// Compact digest of existing commissions and current-floor obligations passed
/// into Stage 1 (`LeadDesigner`) so it can direct character & quest variety.
pub(super) fn format_lead_quest_context(request: &DungeonFloorRequest) -> String {
    let mut parts = Vec::new();
    let history = format_quest_history(request);
    parts.push(format!("Existing Commissions So Far:\n{history}"));

    let delivery_reqs: Vec<String> = request
        .quest_obligations
        .iter()
        .filter(|ob| ob.archetype == "deliver_parcel")
        .map(|ob| {
            format!(
                "- \"{}\" requires recipient NPC {} ({})",
                ob.title, ob.target_name, ob.target_detail
            )
        })
        .collect();
    if !delivery_reqs.is_empty() {
        parts.push(format!(
            "Mandatory Floor {} Delivery Recipients (character_direction.include_npc MUST be true):\n{}",
            request.floor_number,
            delivery_reqs.join("\n")
        ));
    }
    parts.join("\n\n")
}

/// Prompt note injected into Stage 2a (`EnvironmentDesigner`) for flora,
/// memento, and investigation-site obligations targeting the current floor.
pub(super) fn format_environment_quest_obligations(obligations: &[QuestObligation]) -> String {
    let env_items: Vec<String> = obligations
        .iter()
        .filter(|ob| {
            matches!(
                ob.archetype.as_str(),
                "gather_flora" | "retrieve_memento" | "investigate_site"
            )
        })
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
        "\n\nActive Quest Obligations on this Floor (subtly weave sensory hints of these flora, lost keepsake caches, or ancient lore sites into one or two non-entrance chamber descriptions; the engine places the interactive features deterministically):\n{}",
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

/// Prompt note injected into Stage 3 (`CharacterWriter`) combining Lead
/// Designer character guidance with any floor quest obligations (especially
/// mandatory `deliver_parcel` recipients).
pub(super) fn format_character_quest_obligations(
    obligations: &[QuestObligation],
    direction: Option<&CharacterDirectionBrief>,
) -> String {
    let mut blocks = Vec::new();
    if let Some(dir) = direction
        && !dir.guidance.trim().is_empty()
    {
        blocks.push(format!(
            "Lead Designer Character Direction:\n- {}",
            dir.guidance.trim()
        ));
    }
    let delivery_lines: Vec<String> = obligations
        .iter()
        .filter(|ob| ob.archetype == "deliver_parcel")
        .map(|ob| {
            format!(
                "- MANDATORY DELIVERY RECIPIENT for \"{}\" (from {}): name the floor NPC \"{}\" (or relocate them if they are already in Known Labyrinth Characters). Context: {} ({})",
                ob.title, ob.patron_name, ob.target_name, ob.story, ob.target_detail
            )
        })
        .collect();
    if !delivery_lines.is_empty() {
        blocks.push(format!(
            "Delivery Quest Obligation (this floor's NPC MUST be this recipient):\n{}",
            delivery_lines.join("\n")
        ));
    }
    let other_lines: Vec<String> = obligations
        .iter()
        .filter(|ob| ob.archetype != "deliver_parcel")
        .map(|ob| {
            format!(
                "- \"{}\" (Patron: {}, {}): {} — Target: {}",
                ob.title, ob.patron_name, ob.archetype, ob.story, ob.target_name
            )
        })
        .collect();
    if !other_lines.is_empty() {
        blocks.push(format!(
            "Guild Commissions Targeting This Floor (the floor NPC may naturally mention rumors or practical hints about these in persona_notes or greeting if fitting):\n{}",
            other_lines.join("\n")
        ));
    }
    if blocks.is_empty() {
        String::new()
    } else {
        format!("\n\n{}", blocks.join("\n\n"))
    }
}

/// Stage 4: Quest Designer prompt grounded in Lead Designer's quest brief,
/// chronicle, prior commissions, and the finished Floor `F`.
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
    let direction_section = format_quest_direction(pitch.quest_direction.as_ref());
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
    let npc_summary = if npc.name.trim().is_empty() {
        "None (solitary floor)".to_string()
    } else {
        format!(
            "{} — {} (Notes: {})",
            npc.name,
            npc.inspect_text,
            npc.persona_notes.join(" ")
        )
    };

    let requested_archetype = normalized_requested_archetype(pitch.quest_direction.as_ref());
    let (archetype_rule, commission_schema) =
        archetype_prompt_and_schema(requested_archetype, next_floor);

    format!(
        "World: {title}\nJust-Designed Floor: Floor {floor} — {floor_title} ({biome})\nTarget Floor for New Commission: Floor {next_floor}\nLocale: {locale}\n\n\
Lead Designer Quest Brief (follow this creative direction strictly):\n{direction_section}\n\n\
Current Floor Highlights:\n- Summary: {summary}\n- Landmarks: {landmarks}\n- Creatures: {creatures}\n- Guardian: {guardian}\n- Floor NPC: {npc_summary}\n\n\
Campaign Chronicle & Player Conversations:\n{chronicle_section}\n\n\
Existing Commissions (avoid repeating patrons or titles):\n{history_section}\n\n\
Author ONE Guild Commission Board contract targeting Floor {next_floor}, OR return {{\"commission\": null}} if none fits.\n\
{archetype_rule}\n\
Always include a durable lore_fact_id, lore_topics, and lore_statement (1 objective world-lore sentence revealed when completed).\n\n\
Return ONLY a valid JSON object matching this exact schema:\n\
{{\n\
  \"commission\": {commission_schema}\n\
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
    )
}

fn normalized_requested_archetype(direction: Option<&QuestDirectionBrief>) -> Option<&'static str> {
    let raw = direction?.archetype.trim().to_ascii_lowercase();
    match raw.as_str() {
        "investigate_site" | "investigation" => Some("investigate_site"),
        "deliver_parcel" | "delivery" => Some("deliver_parcel"),
        "retrieve_memento" | "memento" => Some("retrieve_memento"),
        "avenge_foe" | "vendetta" => Some("avenge_foe"),
        "gather_flora" | "gathering" => Some("gather_flora"),
        "gather_monster_drop" => Some("gather_monster_drop"),
        _ => None,
    }
}

fn archetype_prompt_and_schema(
    archetype: Option<&'static str>,
    next_floor: u32,
) -> (String, String) {
    let common = r#""title": "Short evocative commission title", "patron_name": "Surface artisan, archivist, faction representative, surface Guild figure, or recurring character", "story": "2 sentences explaining why this matters in the living world""#;
    let lore = r#""lore_fact_id": "stable_snake_case_id", "lore_topics": ["topic 1", "topic 2"], "lore_statement": "One durable world-lore fact established when completed.""#;
    match archetype {
        Some("investigate_site") => (
            format!(
                "You MUST author an \"investigate_site\" commission (2 lore sites to study on Floor {next_floor}, no fetch items)."
            ),
            format!(
                r#"{{"archetype": "investigate_site", {common}, "sites": [{{"label": "Title Case Site 1", "inspect_text": "1-2 sentences describing the site", "clue": "1-2 sentence lore revelation when studied"}}, {{"label": "Title Case Site 2", "inspect_text": "1-2 sentences describing the site", "clue": "1-2 sentence lore revelation when studied"}}], {lore}}}"#
            ),
        ),
        Some("deliver_parcel") => (
            format!(
                "You MUST author a \"deliver_parcel\" commission (a sealed dispatch/package carried from the surface down to a named recipient NPC on Floor {next_floor})."
            ),
            format!(
                r#"{{"archetype": "deliver_parcel", {common}, "target_label": "Title Case Sealed Parcel Name", "target_description": "1-2 sentence item description", "recipient_name": "Named Delver or Scout", "recipient_role_hint": "short role phrase", "delivery_note": "1 sentence narration when handed over", {lore}}}"#
            ),
        ),
        Some("retrieve_memento") => (
            format!(
                "You MUST author a \"retrieve_memento\" commission (a lost personal keepsake hidden inside a pack/cache on Floor {next_floor})."
            ),
            format!(
                r#"{{"archetype": "retrieve_memento", {common}, "target_label": "Title Case Keepsake Name", "target_description": "1-2 sentence item description", "location_label": "Title Case Pack or Cache Name", "location_inspect": "1-2 sentence cache description", "discovery_note": "1 sentence narration when found", {lore}}}"#
            ),
        ),
        Some("avenge_foe") => (
            format!(
                "You MUST author an \"avenge_foe\" commission (a named predator on Floor {next_floor} that drops a physical trophy item as proof)."
            ),
            format!(
                r#"{{"archetype": "avenge_foe", {common}, "quarry_name": "Title Case Named Creature", "quarry_inspect": "1-2 sentence creature description", "target_label": "Title Case Trophy Proof Name", "target_description": "1-2 sentence trophy description", {lore}}}"#
            ),
        ),
        Some("gather_flora") => (
            format!(
                "You MUST author a \"gather_flora\" commission (2 or 3 harvestable flora/mineral specimens on Floor {next_floor})."
            ),
            format!(
                r#"{{"archetype": "gather_flora", {common}, "target_label": "Title Case Reagent Name", "target_description": "1-2 sentence reagent description", "location_label": "Title Case Flora Cluster Name", "location_inspect": "1-2 sentence cluster description", "required_count": 2, {lore}}}"#
            ),
        ),
        Some("gather_monster_drop") => (
            format!(
                "You MUST author a \"gather_monster_drop\" commission (2 or 3 monster reagent drops from Floor {next_floor} creatures)."
            ),
            format!(
                r#"{{"archetype": "gather_monster_drop", {common}, "target_label": "Title Case Reagent Name", "target_description": "1-2 sentence reagent description", "required_count": 2, {lore}}}"#
            ),
        ),
        _ => (
            format!(
                "Choose a fresh non-gathering archetype when possible (\"investigate_site\", \"deliver_parcel\", \"retrieve_memento\", \"avenge_foe\", \"gather_flora\", or \"gather_monster_drop\") targeting Floor {next_floor}."
            ),
            format!(
                r#"{{"archetype": "investigate_site|deliver_parcel|retrieve_memento|avenge_foe|gather_flora|gather_monster_drop", {common}, "target_label": "", "target_description": "", "location_label": "", "location_inspect": "", "discovery_note": "", "quarry_name": "", "quarry_inspect": "", "sites": [], "recipient_name": "", "recipient_role_hint": "", "delivery_note": "", "required_count": 0, {lore}}}"#
            ),
        ),
    }
}

fn format_quest_direction(direction: Option<&QuestDirectionBrief>) -> String {
    let Some(dir) = direction else {
        return "- Choose a fresh archetype and a surface/city/faction patron that fits the chronicle."
            .to_string();
    };
    let mut lines = Vec::new();
    if !dir.archetype.trim().is_empty() {
        lines.push(format!("- Requested Archetype: {}", dir.archetype.trim()));
    }
    if !dir.patron_guidance.trim().is_empty() {
        lines.push(format!(
            "- Patron Direction: {}",
            dir.patron_guidance.trim()
        ));
    }
    if !dir.hook_guidance.trim().is_empty() {
        lines.push(format!("- Story Hook: {}", dir.hook_guidance.trim()));
    }
    if lines.is_empty() {
        "- Choose a fresh archetype and a surface/city/faction patron that fits the chronicle."
            .to_string()
    } else {
        lines.join("\n")
    }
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

pub(super) fn should_run_character_writer(
    request: &DungeonFloorRequest,
    pitch: &FloorPitchSpec,
) -> bool {
    if request
        .quest_obligations
        .iter()
        .any(|ob| ob.archetype == "deliver_parcel")
    {
        return true;
    }
    pitch
        .character_direction
        .as_ref()
        .is_none_or(|dir| dir.include_npc)
}

pub(super) fn should_run_quest_designer(
    request: &DungeonFloorRequest,
    pitch: &FloorPitchSpec,
) -> bool {
    let next_floor = request.floor_number.saturating_add(1);
    if request
        .existing_quests
        .iter()
        .any(|q| q.target_floor == next_floor)
    {
        return false;
    }
    !pitch
        .quest_direction
        .as_ref()
        .is_some_and(|dir| !dir.post_commission)
}

pub(super) fn log_design_desk_outcome(
    floor_number: u32,
    pitch: &FloorPitchSpec,
    npc: &GeneratedNpcFlavor,
    commission: Option<&GeneratedCommissionSpec>,
) {
    eprintln!(
        "[cinder] floor {floor_number} design desk: include_npc={}, quest_direction={:?} -> commission={:?}",
        !npc.name.trim().is_empty(),
        pitch
            .quest_direction
            .as_ref()
            .map(|d| (d.post_commission, d.archetype.as_str())),
        commission.map(|c| (c.archetype.as_str(), c.title.as_str())),
    );
}

pub fn parse_quest_commission_spec(raw: &str) -> Result<Option<GeneratedCommissionSpec>, String> {
    let slice = extract_json_object(raw, "quest designer")?;
    #[derive(Deserialize)]
    struct WrappedCommission {
        #[serde(default)]
        commission: Option<GeneratedCommissionSpec>,
    }
    let wrapped: WrappedCommission =
        serde_json::from_str(slice).map_err(|e| format!("invalid quest commission JSON: {e}"))?;
    Ok(wrapped.commission)
}
