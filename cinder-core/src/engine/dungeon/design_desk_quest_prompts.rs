//! Quest obligation briefs injected into Design Desk Stages 1–3 so generated
//! rooms, encounters, and floor NPCs weave in active Guild commissions targeting
//! the current floor.

use super::design_desk_direction::CharacterDirectionBrief;
use super::quests::QuestObligation;
use super::spec::DungeonFloorRequest;

/// Compact obligation note passed into Stage 1 (`LeadDesigner`) when the
/// current floor has a mandatory `deliver_parcel` recipient NPC.
pub(super) fn format_lead_quest_context(request: &DungeonFloorRequest) -> String {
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
    if delivery_reqs.is_empty() {
        String::new()
    } else {
        format!(
            "Mandatory Floor {} Delivery Recipients (character_direction.include_npc MUST be true):\n{}",
            request.floor_number,
            delivery_reqs.join("\n")
        )
    }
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
        "\n\nQuest Environmental Obligations (subtly weave atmospheric signs of these into room imagery; the engine places the interactive features deterministically):\n{}",
        env_items.join("\n")
    )
}

/// Prompt note + optional schema extension injected into Stage 2b
/// (`EncounterDesigner`) when an `AvengeFoe` vendetta quarry targets this floor.
pub(super) fn format_encounter_quest_obligations(
    obligations: &[QuestObligation],
) -> (String, &'static str) {
    let quarries: Vec<String> = obligations
        .iter()
        .filter(|ob| ob.archetype == "avenge_foe")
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
    if quarries.is_empty() {
        return (String::new(), "");
    }
    let note = format!(
        "\n\nQuest Vendetta Quarries (for EACH entry below, add an object to quest_quarries with matching quest_id, a biome-fitting inspect_text, a combat profile_id from the catalog, and elemental weakness/resistance):\n{}",
        quarries.join("\n")
    );
    let schema = r#",
  "quest_quarries": [{"quest_id": "...", "inspect_text": "1-2 sentences matching this floor's biome", "profile_id": "combat profile id from catalog", "weakness": "fire|ice|arcane|physical", "resistance": "fire|ice|arcane|physical|null"}]"#;
    (note, schema)
}

/// Prompt note injected into Stage 3 (`CharacterWriter`) with Lead Designer
/// character guidance and any active commissions targeting this floor (including
/// mandatory `deliver_parcel` recipients).
pub(super) fn format_character_quest_obligations(
    obligations: &[QuestObligation],
    character_direction: Option<&CharacterDirectionBrief>,
) -> String {
    let mut blocks = Vec::new();
    if let Some(dir) = character_direction
        && !dir.guidance.trim().is_empty()
    {
        blocks.push(format!(
            "Lead Designer Character Direction: {}",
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
            "Mandatory Parcel Delivery Recipient:\n{}",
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
