//! Lead Designer creative direction types, Stage 3/4 gating decisions, and
//! Quest Designer JSON parser.

use super::design_desk::FloorPitchSpec;
use super::quests::{GeneratedCommissionSpec, QuestHistoryBrief};
use super::spec::{DungeonFloorRequest, GeneratedNpcFlavor, extract_json_object};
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
/// fresh Guild Commission for Floor `F + 1`, plus patron, archetype, and arc guidance.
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
    #[serde(default)]
    pub continues_quest_id: String,
    #[serde(default)]
    pub arc_title: String,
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

const ARCHETYPE_POOL: [&str; 6] = [
    "deliver_parcel",
    "retrieve_memento",
    "avenge_foe",
    "investigate_site",
    "gather_flora",
    "gather_monster_drop",
];

pub(super) fn normalize_quest_archetype(raw: &str) -> Option<&'static str> {
    match raw.trim().to_ascii_lowercase().as_str() {
        "investigate_site" | "investigation" => Some("investigate_site"),
        "deliver_parcel" | "delivery" => Some("deliver_parcel"),
        "retrieve_memento" | "memento" => Some("retrieve_memento"),
        "avenge_foe" | "vendetta" => Some("avenge_foe"),
        "gather_flora" | "gathering" => Some("gather_flora"),
        "gather_monster_drop" => Some("gather_monster_drop"),
        _ => None,
    }
}

fn archetype_family(raw: &str) -> &'static str {
    match normalize_quest_archetype(raw) {
        Some("investigate_site") => "investigation",
        Some("deliver_parcel") => "delivery",
        Some("retrieve_memento") => "memento",
        Some("avenge_foe") => "vendetta",
        Some("gather_flora") | Some("gather_monster_drop") => "gathering",
        _ => "",
    }
}

fn pick_fresh_archetype(floor_number: u32, existing: &[QuestHistoryBrief]) -> &'static str {
    let latest_family = existing
        .iter()
        .max_by_key(|q| q.target_floor)
        .map(|q| archetype_family(&q.archetype))
        .unwrap_or("");
    let offset = (floor_number as usize) % ARCHETYPE_POOL.len();
    let rotated =
        (0..ARCHETYPE_POOL.len()).map(|i| ARCHETYPE_POOL[(offset + i) % ARCHETYPE_POOL.len()]);

    if let Some(unused) = rotated.clone().find(|cand| {
        let fam = archetype_family(cand);
        fam != latest_family
            && !existing
                .iter()
                .any(|q| archetype_family(&q.archetype) == fam)
    }) {
        return unused;
    }
    rotated
        .filter(|cand| archetype_family(cand) != latest_family)
        .next()
        .unwrap_or("deliver_parcel")
}

/// Enforces hard variety & sequel-eligibility guardrails on Stage 1's
/// `QuestDirectionBrief` before Stage 4 (`QuestDesigner`) sees it:
/// - Drops invalid/premature sequel links (and the patron/hook written for them)
///   when `continues_quest_id` does not point to a `completed` commission.
/// - Replaces a repeated back-to-back archetype with a fresh unused archetype.
/// - Clears repeated standalone patrons so Stage 4 invents a new character.
pub(super) fn sanitize_quest_direction(
    request: &DungeonFloorRequest,
    raw: Option<&QuestDirectionBrief>,
) -> QuestDirectionBrief {
    let mut dir = raw.cloned().unwrap_or_default();
    let existing = &request.existing_quests;

    let continues = dir.continues_quest_id.trim();
    if !continues.is_empty() {
        let valid_completed = existing
            .iter()
            .any(|q| q.quest_id == continues && q.status == "completed");
        if !valid_completed {
            dir.continues_quest_id.clear();
            dir.arc_title.clear();
            dir.patron_guidance.clear();
            dir.hook_guidance.clear();
        }
    }

    let is_sequel = !dir.continues_quest_id.trim().is_empty();
    let latest_family = existing
        .iter()
        .max_by_key(|q| q.target_floor)
        .map(|q| archetype_family(&q.archetype))
        .unwrap_or("");
    let requested = normalize_quest_archetype(&dir.archetype);
    if requested.is_none()
        || (!latest_family.is_empty() && requested.map(archetype_family) == Some(latest_family))
    {
        dir.archetype = pick_fresh_archetype(request.floor_number, existing).to_string();
        if !is_sequel {
            dir.hook_guidance.clear();
        }
    }

    if !is_sequel && !dir.patron_guidance.trim().is_empty() {
        let lower_patron = dir.patron_guidance.to_ascii_lowercase();
        let repeats_patron = existing.iter().any(|q| {
            let p = q.patron_name.trim().to_ascii_lowercase();
            !p.is_empty() && lower_patron.contains(&p)
        });
        if repeats_patron {
            dir.patron_guidance.clear();
            dir.hook_guidance.clear();
        }
    }

    dir
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::dungeon::build_floor_skeleton;

    #[test]
    fn sanitize_blocks_premature_sequel_and_repeated_archetype_and_patron() {
        let skel = build_floor_skeleton(2, 42);
        let req = DungeonFloorRequest::from_skeleton(&skel, 2, "en", "Test", Vec::new())
            .with_quest_context(
                Vec::new(),
                vec![QuestHistoryBrief {
                    quest_id: "quest_f2_shrines".to_string(),
                    title: "Secrets of the Twin Stone Shrines".to_string(),
                    patron_name: "Archivist Talien".to_string(),
                    story: "Explore two stone shrines on Floor 2.".to_string(),
                    archetype: "investigation".to_string(),
                    target_floor: 2,
                    status: "active".to_string(),
                    arc_id: Some("ancient_echoes".to_string()),
                    arc_title: Some("Ancient Echoes Unveiled".to_string()),
                    chain_step: Some(1),
                    lore_statement: None,
                }],
            );
        let raw = QuestDirectionBrief {
            post_commission: true,
            archetype: "investigate_site".to_string(),
            patron_guidance: "Archivist Talien wants more arcane shrines studied.".to_string(),
            hook_guidance: "Study two arcane shrines on Floor 3.".to_string(),
            continues_quest_id: "quest_f2_shrines".to_string(),
            arc_title: "Ancient Echoes Unveiled".to_string(),
        };
        let sanitized = sanitize_quest_direction(&req, Some(&raw));
        assert!(sanitized.continues_quest_id.is_empty());
        assert!(sanitized.arc_title.is_empty());
        assert!(sanitized.patron_guidance.is_empty());
        assert!(sanitized.hook_guidance.is_empty());
        assert_ne!(sanitized.archetype, "investigate_site");
    }

    #[test]
    fn sanitize_preserves_completed_sequel_patron_while_still_varying_archetype() {
        let skel = build_floor_skeleton(3, 99);
        let req = DungeonFloorRequest::from_skeleton(&skel, 3, "en", "Test", Vec::new())
            .with_quest_context(
                Vec::new(),
                vec![QuestHistoryBrief {
                    quest_id: "quest_f2_shrines".to_string(),
                    title: "Secrets of the Twin Stone Shrines".to_string(),
                    patron_name: "Archivist Talien".to_string(),
                    story: "Explore two stone shrines on Floor 2.".to_string(),
                    archetype: "investigation".to_string(),
                    target_floor: 2,
                    status: "completed".to_string(),
                    arc_id: Some("ancient_echoes".to_string()),
                    arc_title: Some("Ancient Echoes Unveiled".to_string()),
                    chain_step: Some(1),
                    lore_statement: Some("The shrines point to a sealed relay below.".to_string()),
                }],
            );
        let raw = QuestDirectionBrief {
            post_commission: true,
            archetype: "investigate_site".to_string(),
            patron_guidance: "Archivist Talien follows up on the shrine cipher.".to_string(),
            hook_guidance: "Send a cipher lens to a scout on Floor 4.".to_string(),
            continues_quest_id: "quest_f2_shrines".to_string(),
            arc_title: "Ancient Echoes Unveiled".to_string(),
        };
        let sanitized = sanitize_quest_direction(&req, Some(&raw));
        assert_eq!(sanitized.continues_quest_id, "quest_f2_shrines");
        assert!(sanitized.patron_guidance.contains("Archivist Talien"));
        assert!(!sanitized.hook_guidance.is_empty());
        assert_ne!(sanitized.archetype, "investigate_site");
    }
}
