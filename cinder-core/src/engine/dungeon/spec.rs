use super::skeleton::FloorSkeleton;
use serde::{Deserialize, Serialize};

/// Brief summary of an already-discovered floor passed to the AI GM so each
/// new floor picks a distinct environment and continues the dungeon's lore.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PreviousFloorSummary {
    pub floor_number: u32,
    pub title: String,
    pub biome: String,
    pub summary: String,
}

/// Compact description of one skeleton room slot for the AI GM prompt.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SkeletonRoomBrief {
    pub slot_id: String,
    pub role: String,
    pub exits: Vec<String>,
}

/// Request sent to `DialogueGenerator::generate_dungeon_floor`.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DungeonFloorRequest {
    pub floor_number: u32,
    pub hero_level: u32,
    pub locale: String,
    pub world_title: String,
    #[serde(default)]
    pub previous_floors: Vec<PreviousFloorSummary>,
    pub rooms: Vec<SkeletonRoomBrief>,
}

impl DungeonFloorRequest {
    pub fn from_skeleton(
        skeleton: &FloorSkeleton,
        hero_level: u32,
        locale: impl Into<String>,
        world_title: impl Into<String>,
        previous_floors: Vec<PreviousFloorSummary>,
    ) -> Self {
        let rooms = skeleton
            .rooms
            .iter()
            .map(|r| SkeletonRoomBrief {
                slot_id: r.slot_id.clone(),
                role: r.role.as_str().to_string(),
                exits: r
                    .exits
                    .iter()
                    .map(|e| format!("{} -> {}", e.direction, e.to_slot))
                    .collect(),
            })
            .collect();
        Self {
            floor_number: skeleton.floor_number,
            hero_level,
            locale: locale.into(),
            world_title: world_title.into(),
            previous_floors,
            rooms,
        }
    }
}

/// Structured JSON specification returned by the AI GM (or deterministic fallback).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GeneratedFloorSpec {
    pub title: String,
    pub biome: String,
    pub summary: String,
    #[serde(default)]
    pub rooms: Vec<GeneratedRoomFlavor>,
    #[serde(default)]
    pub monsters: Vec<GeneratedMonsterFlavor>,
    pub guardian: GeneratedGuardianFlavor,
    pub npc: GeneratedNpcFlavor,
    pub vault_key_name: String,
    pub vault_key_inspect: String,
    pub vault_treasure_name: String,
    pub vault_treasure_inspect: String,
    #[serde(default = "default_weapon_slot")]
    pub vault_treasure_slot: String,
    pub spring_name: String,
    pub spring_inspect: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GeneratedRoomFlavor {
    pub slot_id: String,
    pub title: String,
    pub summary: String,
    pub inspect_text: String,
    #[serde(default)]
    pub landmark_name: String,
    #[serde(default)]
    pub landmark_inspect: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GeneratedMonsterFlavor {
    pub name: String,
    pub inspect_text: String,
    #[serde(default = "default_skirmisher")]
    pub archetype: String,
    #[serde(default = "default_fire")]
    pub weakness: String,
    #[serde(default)]
    pub resistance: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GeneratedGuardianFlavor {
    pub name: String,
    pub inspect_text: String,
    #[serde(default = "default_fire")]
    pub weakness: String,
    #[serde(default)]
    pub resistance: Option<String>,
    #[serde(default)]
    pub taunt_line: String,
    pub relic_name: String,
    pub relic_inspect: String,
    #[serde(default = "default_accessory_slot")]
    pub relic_slot: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GeneratedNpcFlavor {
    pub name: String,
    pub inspect_text: String,
    pub greeting: String,
    #[serde(default)]
    pub persona_notes: Vec<String>,
}

fn default_weapon_slot() -> String {
    "weapon".to_string()
}

fn default_accessory_slot() -> String {
    "accessory".to_string()
}

fn default_skirmisher() -> String {
    "skirmisher".to_string()
}

fn default_fire() -> String {
    "fire".to_string()
}

/// System prompt for the AI GM floor-generation role.
pub const DUNGEON_FLOOR_GM_SYSTEM_PROMPT: &str = "\
You are the Game Master for a DanMachi-inspired vertical dungeon JRPG.
Each dungeon floor is a brand-new, memorable biome starkly different from earlier floors.
You invent evocative titles, concise atmospheric room descriptions (2-3 sentences max),
themed monsters with clear elemental weaknesses (fire, ice, arcane, or physical), a wandering NPC
with a distinct personality, a sealed vault key and treasure, a healing spring, and a Floor Guardian boss.
Respond ONLY with a single valid JSON object matching the exact schema requested. No markdown prose outside the JSON.";

/// Builds the user prompt for the AI GM to author one dungeon floor.
pub fn build_dungeon_floor_prompt(request: &DungeonFloorRequest) -> String {
    let prior = if request.previous_floors.is_empty() {
        "None yet — this is the very first floor beneath the Surface Hub.".to_string()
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
    };
    let rooms_json = serde_json::to_string_pretty(&request.rooms).unwrap_or_default();
    let monster_prompt = if request.floor_number >= 3 {
        r#"4 objects including one "healer" support monster: {"name": "...", "inspect_text": "...", "archetype": "skirmisher|brute|caster|healer", "weakness": "fire|ice|arcane|physical", "resistance": "fire|ice|arcane|physical|null"}"#
    } else {
        r#"3 objects: {"name": "...", "inspect_text": "...", "archetype": "skirmisher|brute|caster", "weakness": "fire|ice|arcane|physical", "resistance": "fire|ice|arcane|physical|null"}"#
    };
    format!(
        "World: {title}\nFloor Number: {floor}\nHero Level: {level}\nLocale: {locale}\n\n\
Previous Floors (choose a COMPLETELY DIFFERENT biome and mood):\n{prior}\n\n\
Room Skeleton (provide one room entry per slot_id; only mention compass directions that appear in that room's exits):\n{rooms_json}\n\n\
Return ONLY a valid JSON object with these exact keys:\n\
{{\n\
  \"title\": \"Floor Name\",\n\
  \"biome\": \"short biome phrase\",\n\
  \"summary\": \"1-2 sentence atmospheric overview of this floor\",\n\
  \"rooms\": [{{\"slot_id\": \"...\", \"title\": \"...\", \"summary\": \"...\", \"inspect_text\": \"...\", \"landmark_name\": \"...\", \"landmark_inspect\": \"...\"}}],\n\
  \"monsters\": [{monster_prompt}],\n\
  \"guardian\": {{\"name\": \"...\", \"inspect_text\": \"...\", \"weakness\": \"fire|ice|arcane\", \"resistance\": \"...\", \"taunt_line\": \"...\", \"relic_name\": \"...\", \"relic_inspect\": \"...\", \"relic_slot\": \"weapon|armor|accessory\"}},\n\
  \"npc\": {{\"name\": \"...\", \"inspect_text\": \"...\", \"greeting\": \"...\", \"persona_notes\": [\"...\"]}},\n\
  \"vault_key_name\": \"...\", \"vault_key_inspect\": \"...\",\n\
  \"vault_treasure_name\": \"...\", \"vault_treasure_inspect\": \"...\", \"vault_treasure_slot\": \"weapon|armor|accessory\",\n\
  \"spring_name\": \"...\", \"spring_inspect\": \"...\"\n\
}}",
        title = request.world_title,
        floor = request.floor_number,
        level = request.hero_level,
        locale = request.locale,
    )
}

/// Parses a `GeneratedFloorSpec` from raw LLM text (stripping optional code fences).
pub fn parse_floor_spec(raw: &str) -> Result<GeneratedFloorSpec, String> {
    let trimmed = raw.trim();
    let unfenced = strip_code_fences(trimmed);
    let start = unfenced
        .find('{')
        .ok_or_else(|| "no JSON object found in floor generation output".to_string())?;
    let end = unfenced
        .rfind('}')
        .ok_or_else(|| "unterminated JSON object in floor generation output".to_string())?;
    let slice = &unfenced[start..=end];
    let spec: GeneratedFloorSpec =
        serde_json::from_str(slice).map_err(|e| format!("invalid floor spec JSON: {e}"))?;
    if spec.title.trim().is_empty() || spec.biome.trim().is_empty() {
        return Err("floor spec must include non-empty title and biome".to_string());
    }
    Ok(spec)
}

fn strip_code_fences(text: &str) -> &str {
    let trimmed = text.trim();
    if let Some(rest) = trimmed.strip_prefix("```") {
        let after_lang = rest.find('\n').map_or(rest, |idx| &rest[idx + 1..]);
        after_lang.strip_suffix("```").unwrap_or(after_lang).trim()
    } else {
        trimmed
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::dungeon::fallback::fallback_floor_spec;
    use crate::engine::dungeon::skeleton::build_floor_skeleton;

    #[test]
    fn parse_floor_spec_accepts_fenced_json_and_rejects_blank_title() {
        let skel = build_floor_skeleton(1, 7);
        let req = DungeonFloorRequest::from_skeleton(&skel, 1, "en", "Lyra", Vec::new());
        let fallback = fallback_floor_spec(&req);
        let fenced = format!(
            "```json\n{}\n```",
            serde_json::to_string_pretty(&fallback).unwrap()
        );
        let parsed = parse_floor_spec(&fenced).expect("parse fenced json");
        assert_eq!(parsed.title, fallback.title);
        assert_eq!(parsed.rooms.len(), skel.rooms.len());

        assert!(parse_floor_spec(r#"{"title":"","biome":"cave"}"#).is_err());
    }
}
