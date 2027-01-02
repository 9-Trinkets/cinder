//! Quest obligation briefs injected into Design Desk Stages 1–3 so generated
//! rooms, encounters, and floor NPCs weave in active Guild commissions targeting
//! the current floor.

use super::design_desk::FloorPitchSpec;
use super::design_desk_direction::{CharacterDirectionBrief, FloorNpcBrief};
use super::quest_storyteller::SurfaceResidentBrief;
use super::quests::QuestObligation;
use super::spec::DungeonFloorRequest;

pub(super) fn format_surface_residents(residents: &[SurfaceResidentBrief]) -> String {
    if residents.is_empty() {
        return "- (No specific named Guild figures defined; introduce grounded patrons as needed.)".to_string();
    }
    residents
        .iter()
        .map(|r| {
            let mut line = format!("- [{}] {} at {}", r.actor_id, r.name, r.room_title);
            if !r.bio.is_empty() {
                line.push_str(" — ");
                line.push_str(&r.bio);
            }
            line
        })
        .collect::<Vec<_>>()
        .join("\n")
}

pub(super) fn format_surface_setting(request: &DungeonFloorRequest) -> String {
    if request.surface_locations.is_empty() {
        "The Guild (surface): Adventurers' Guild above the dungeon".to_string()
    } else {
        format!(
            "The Guild (surface): {}",
            request.surface_locations.join(", ")
        )
    }
}

pub(super) fn format_story_focus_brief(
    request: &DungeonFloorRequest,
    pitch: &FloorPitchSpec,
) -> String {
    let Some(focus) = pitch.story_focus.as_ref().filter(|f| f.is_active()) else {
        return String::new();
    };
    let arc_id = focus.arc_id.trim();
    let thread_line = request
        .chronicle
        .arcs
        .iter()
        .find(|a| a.id == arc_id)
        .map(|a| format!("[{}] \"{}\" (stage: {})", a.id, a.title, a.stage))
        .unwrap_or_else(|| format!("[{arc_id}]"));
    let mut out = format!(
        "\nStory Thread Focus for Slot 1: advance {thread_line} — Goal: {}\n",
        focus.beat_goal.trim()
    );
    if focus.is_climax {
        let templates = request
            .artifact_templates
            .iter()
            .map(|t| format!("{t:?}").to_ascii_lowercase())
            .collect::<Vec<_>>()
            .join("|");
        let tpl = if templates.is_empty() {
            "weapon|armor|accessory|trade_good".to_string()
        } else {
            templates
        };
        out.push_str(&format!(
            "CLIMAX PAYOFF: Slot 1 resolves this thread. Set arc_stage to \"resolved\" and attach `finale`:\n\
- Hidden chamber payoff: {{\"kind\":\"unlock_chamber\",\"room_title\":\"...\",\"room_description\":\"...\",\"anticipation\":\"...\",\"revelation\":\"...\",\"artifact\":{{\"name\":\"...\",\"description\":\"...\",\"template\":\"{tpl}\"}},\"resolution_summary\":\"1 concise settled-history sentence\"}}\n\
- OR narrative aftermath: {{\"kind\":\"resolution\",\"scene\":\"short literary aftermath + concrete lead deeper down\",\"resolution_summary\":\"1 concise settled-history sentence\"}}\n"
        ));
        if request.can_revive_delvers && !request.rescue_profiles.is_empty() {
            out.push_str(&format!(
                "- Optional climax archetype: you may set Slot 1 archetype to \"revive_delver\" (recover & revive a fallen delver at the surface altar) with target_label = delver's short name and rescue = {{\"appearance\":\"...\",\"background\":\"...\",\"persona\":\"...\",\"profile_id\":\"one of [{}]\",\"recruitment_line\":\"...\",\"revival_speech\":\"first-person spoken revelation connecting to this thread\"}}.\n",
                request.rescue_profiles.join(", ")
            ));
        }
    }
    out
}

pub(super) fn format_floor_npcs_summary(floor_npcs: &[FloorNpcBrief]) -> String {
    if floor_npcs.is_empty() {
        return "None (solitary floor)".to_string();
    }
    floor_npcs
        .iter()
        .map(|npc| {
            let display = match npc
                .title
                .as_deref()
                .map(str::trim)
                .filter(|t| !t.is_empty())
            {
                Some(title) => format!("{}, {}", npc.name, title),
                None => npc.name.clone(),
            };
            if npc.notes.is_empty() {
                format!("{display} — {}", npc.inspect_text)
            } else {
                format!("{display} — {} ({})", npc.inspect_text, npc.notes.join(" "))
            }
        })
        .collect::<Vec<_>>()
        .join(" | ")
}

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
    let mut obligations = Vec::new();
    if !delivery_reqs.is_empty() {
        obligations.push(format!(
            "Mandatory Floor {} Delivery Recipients (character_direction.include_npc MUST be true):\n{}",
            request.floor_number,
            delivery_reqs.join("\n")
        ));
    }
    obligations.join("\n\n")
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
        .map(|ob| format!("- {}: {}", ob.target_name, ob.target_detail))
        .collect();
    if env_items.is_empty() {
        return String::new();
    }
    format!(
        "\n\nEnvironmental Details Present on This Floor (you may echo these subtly in room atmosphere; the engine places the interactive features separately):\n{}",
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
                "- quest_id=\"{}\" | Quarry: {} ({})",
                ob.quest_id, ob.target_name, ob.target_detail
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
