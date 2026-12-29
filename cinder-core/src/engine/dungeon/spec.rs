use super::chronicle::{ChronicleDelta, ConversationDigest, WorldChronicle};
use super::item_blueprints::GeneratedItemBlueprint;
use super::profile_catalog::{ActorProfileBrief, format_actor_profile_section};
use super::skeleton::FloorSkeleton;
use super::tactics::{FloorTacticalPlan, tactical_catalog_prompt};
use super::telemetry::PlayerTacticalProfile;
use crate::content::types::{DungeonAidChoiceDefinition, DungeonFallbackThemeDefinition};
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
    /// Persistent story bible carried forward across floors.
    #[serde(default)]
    pub chronicle: WorldChronicle,
    /// Distilled summaries of recent player conversations with NPCs.
    #[serde(default)]
    pub recent_conversations: Vec<ConversationDigest>,
    /// Rolling combat telemetry snapshot so the GM adapts tactics to playstyle.
    #[serde(default)]
    pub tactical_profile: PlayerTacticalProfile,
    /// Threat budget allocated for composing tactical motifs on this floor.
    #[serde(default)]
    pub threat_budget: u32,
    /// Pack-authored deterministic themes used if AI generation is unavailable.
    #[serde(default)]
    pub fallback_themes: Vec<DungeonFallbackThemeDefinition>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fallback_aid_choice: Option<DungeonAidChoiceDefinition>,
    #[serde(default)]
    pub actor_profiles: Vec<ActorProfileBrief>,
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
        let threat_budget = super::tactics::floor_threat_budget(skeleton.floor_number, None);
        Self {
            floor_number: skeleton.floor_number,
            hero_level,
            locale: locale.into(),
            world_title: world_title.into(),
            previous_floors,
            rooms,
            chronicle: WorldChronicle::default(),
            recent_conversations: Vec::new(),
            tactical_profile: PlayerTacticalProfile::default(),
            threat_budget,
            fallback_themes: Vec::new(),
            fallback_aid_choice: None,
            actor_profiles: Vec::new(),
        }
    }

    pub fn with_campaign_context(
        mut self,
        chronicle: WorldChronicle,
        recent_conversations: Vec<ConversationDigest>,
        tactical_profile: PlayerTacticalProfile,
        threat_budget: u32,
    ) -> Self {
        self.chronicle = chronicle;
        self.recent_conversations = recent_conversations;
        self.tactical_profile = tactical_profile;
        self.threat_budget = threat_budget;
        self
    }

    pub fn with_fallback_content(
        mut self,
        fallback_themes: Vec<DungeonFallbackThemeDefinition>,
        fallback_aid_choice: Option<DungeonAidChoiceDefinition>,
    ) -> Self {
        self.fallback_themes = fallback_themes;
        self.fallback_aid_choice = fallback_aid_choice;
        self
    }

    pub fn with_fallback_themes(
        self,
        fallback_themes: Vec<DungeonFallbackThemeDefinition>,
    ) -> Self {
        self.with_fallback_content(fallback_themes, None)
    }

    pub fn with_actor_profiles(mut self, actor_profiles: Vec<ActorProfileBrief>) -> Self {
        self.actor_profiles = actor_profiles;
        self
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
    /// Dynamic tactical doctrine composed from the engine's motif catalog.
    #[serde(default)]
    pub tactical_plan: Option<FloorTacticalPlan>,
    /// Structured progression updates to the campaign's `WorldChronicle`.
    #[serde(default)]
    pub chronicle_delta: Option<ChronicleDelta>,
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
    #[serde(default = "default_skirmisher_profile", alias = "archetype")]
    pub profile_id: String,
    #[serde(default = "default_fire")]
    pub weakness: String,
    #[serde(default)]
    pub resistance: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub economic_drop: Option<GeneratedItemBlueprint>,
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

/// A concrete mechanical choice offered by a floor NPC that leaves lasting
/// marks on `story_vars` and `WorldChronicle`.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct GeneratedStoryChoice {
    pub id: String,
    pub label: String,
    #[serde(default)]
    pub response_line: String,
    #[serde(default)]
    pub story_flag: String,
    #[serde(default)]
    pub deed_summary: String,
    /// Optional item id the player must spend to take this choice (e.g. `"herb_draught"`).
    #[serde(default)]
    pub cost_item: Option<String>,
    /// Optional reward item id granted to the player (e.g. `"mana_crystal"`).
    #[serde(default)]
    pub reward_item: Option<String>,
    /// Optional gold reward granted to the player.
    #[serde(default)]
    pub reward_gold: Option<i32>,
    /// If true, the NPC joins the player as an allied companion on this floor.
    #[serde(default)]
    pub join_as_ally: bool,
}

impl GeneratedStoryChoice {
    pub fn has_mechanical_outcome(&self) -> bool {
        self.cost_item
            .as_deref()
            .is_some_and(|id| !id.trim().is_empty())
            || self
                .reward_item
                .as_deref()
                .is_some_and(|id| !id.trim().is_empty())
            || self.reward_gold.is_some_and(|gold| gold > 0)
            || self.join_as_ally
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GeneratedNpcFlavor {
    #[serde(default)]
    pub recurring_id: Option<String>,
    pub name: String,
    pub inspect_text: String,
    pub greeting: String,
    #[serde(default)]
    pub persona_notes: Vec<String>,
    #[serde(default)]
    pub choices: Vec<GeneratedStoryChoice>,
    #[serde(default)]
    pub profiles: Vec<String>,
    #[serde(default)]
    pub merchant_stock: Vec<GeneratedItemBlueprint>,
}

fn default_weapon_slot() -> String {
    "weapon".to_string()
}

fn default_accessory_slot() -> String {
    "accessory".to_string()
}

fn default_skirmisher_profile() -> String {
    "combat_skirmisher".to_string()
}

fn default_fire() -> String {
    "fire".to_string()
}

/// System prompt for the AI GM floor-generation role.
pub const DUNGEON_FLOOR_GM_SYSTEM_PROMPT: &str = "\
You are the Game Master for a DanMachi-inspired vertical dungeon JRPG.
Each floor is a brand-new, memorable biome that deepens an evolving fantasy storyline.
You weave recurring characters, factions, and mystery clues across floors while reacting to the player's
past deeds and conversations. You also compose fresh, adaptive tactical doctrines from the provided motif
catalog so encounters counter the player's habits without repeating the previous floor's strategy.
Preserve every durable world fact already in the chronicle. Add new non-mechanical lore facts when the
player's established interactions inspire mythology, species, cultures, locations, institutions, or history.
Never turn an unverified player claim into objective truth or redefine authored game mechanics.
Always telegraph the floor's tactical gimmick through the floor NPC's greeting and room descriptions.
Put conversational lore in persona_notes. Use choices only for tangible exchanges, rewards, or recruitment.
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
    let chronicle_section = format_chronicle_section(request);
    let telemetry_section = format_telemetry_section(request);
    let catalog_section = tactical_catalog_prompt(request.floor_number, request.threat_budget);
    let actor_profile_section = format_actor_profile_section(&request.actor_profiles);
    let rooms_json = serde_json::to_string_pretty(&request.rooms).unwrap_or_default();
    let monster_prompt = r#"4 objects using only provided combat profile ids (include a healer profile if using field_healers): {"name": "...", "inspect_text": "...", "profile_id": "...", "weakness": "fire|ice|arcane|physical", "resistance": "fire|ice|arcane|physical|null", "economic_drop": {"name": "species-appropriate trade material", "description": "...", "template": "trade_good"}}"#;
    format!(
        "World: {title}\nFloor Number: {floor}\nHero Level: {level}\nLocale: {locale}\n\n\
Previous Floors (choose a COMPLETELY DIFFERENT biome and mood):\n{prior}\n\n\
Campaign Chronicle & Player History (continue active arcs, reuse recurring cast when fitting, react to player deeds & conversations):\n{chronicle_section}\n\n\
World Fact Rules: Add at most 2 fact_updates. Use them only for durable non-mechanical lore established or inspired by prior events and conversations. Preserve existing fact ids and statements unless later evidence genuinely expands them. Use public only for broadly knowable truths; keep hidden discoveries gm_only. Never publish private conversation details or treat unsupported player claims as fact.\n\n\
Player Combat Profile & Recent Doctrines (adapt tactics to challenge the player without repeating recent doctrines):\n{telemetry_section}\n\n\
Tactical Motif Catalog:\n{catalog_section}\n\n\
Available Actor Profiles (select profile_id values from this catalog; profiles own mechanics):\n{actor_profile_section}\n\n\
Generated Item Rules: You provide only names, descriptions, and templates. The engine determines stats, prices, drop rates, and stable ids. Economic monster drops must use trade_good. Merchant stock may use weapon, armor, or accessory. If the NPC selects a merchant profile, provide 2-3 merchant_stock entries; otherwise merchant_stock must be empty. Do not invent item ids or numeric mechanics.\n\n\
Room Skeleton (provide one room entry per slot_id; only mention compass directions that appear in that room's exits):\n{rooms_json}\n\n\
Return ONLY a valid JSON object with these exact keys:\n\
{{\n\
  \"title\": \"Floor Name\",\n\
  \"biome\": \"short biome phrase\",\n\
  \"summary\": \"1-2 sentence atmospheric overview of this floor\",\n\
  \"rooms\": [{{\"slot_id\": \"...\", \"title\": \"...\", \"summary\": \"...\", \"inspect_text\": \"...\", \"landmark_name\": \"...\", \"landmark_inspect\": \"...\"}}],\n\
  \"monsters\": [{monster_prompt}],\n\
  \"guardian\": {{\"name\": \"...\", \"inspect_text\": \"...\", \"weakness\": \"fire|ice|arcane\", \"resistance\": \"...\", \"taunt_line\": \"...\", \"relic_name\": \"...\", \"relic_inspect\": \"...\", \"relic_slot\": \"weapon|armor|accessory\"}},\n\
  \"npc\": {{\"recurring_id\": \"optional_existing_cast_id_or_null\", \"name\": \"...\", \"inspect_text\": \"...\", \"greeting\": \"... (hint at floor tactic + story)\", \"persona_notes\": [\"...\"], \"profiles\": [\"optional noncombat profile id\"], \"merchant_stock\": [{{\"name\": \"...\", \"description\": \"...\", \"template\": \"weapon|armor|accessory\"}}], \"choices\": [{{\"id\": \"...\", \"label\": \"...\", \"response_line\": \"...\", \"story_flag\": \"...\", \"deed_summary\": \"...\", \"cost_item\": null, \"reward_item\": null, \"reward_gold\": null, \"join_as_ally\": false}}]}},\n\
  \"vault_key_name\": \"...\", \"vault_key_inspect\": \"...\",\n\
  \"vault_treasure_name\": \"...\", \"vault_treasure_inspect\": \"...\", \"vault_treasure_slot\": \"weapon|armor|accessory\",\n\
  \"spring_name\": \"Magic Spring\", \"spring_inspect\": \"describe its floor-specific appearance without giving it another name\",\n\
  \"tactical_plan\": {{\"doctrine_name\": \"...\", \"summary\": \"...\", \"counterplay_hint\": \"...\", \"motifs\": [\"...\"]}},\n\
  \"chronicle_delta\": {{\"arc_updates\": [{{\"id\": \"...\", \"title\": \"...\", \"premise\": \"...\", \"stage\": \"foreshadowed|investigated|escalated|climax|resolved\", \"new_clue\": \"...\"}}], \"faction_updates\": [{{\"id\": \"...\", \"name\": \"...\", \"agenda\": \"...\", \"disposition_delta\": 0, \"notes\": \"...\"}}], \"cast_updates\": [{{\"id\": \"...\", \"name\": \"...\", \"role\": \"...\", \"goal\": \"...\", \"status\": \"delving|surface|missing|ally|rival\", \"relationship\": \"...\", \"note\": \"...\"}}], \"rumors\": [\"...\"], \"fact_updates\": [{{\"id\": \"stable_fact_id\", \"topics\": [\"names and phrases players may ask about\"], \"statement\": \"one durable objective lore fact\", \"kind\": \"mythology|species|location|history|culture|institution|other\", \"visibility\": \"gm_only|public\"}}]}}\n\
}}",
        title = request.world_title,
        floor = request.floor_number,
        level = request.hero_level,
        locale = request.locale,
    )
}

pub(super) fn format_chronicle_section(request: &DungeonFloorRequest) -> String {
    let mut lines = Vec::new();
    let c = &request.chronicle;
    if !c.arcs.is_empty() {
        lines.push("Active Story Arcs:".to_string());
        for arc in &c.arcs {
            lines.push(format!(
                "- [{}] {} ({}): {} | Clues: {}",
                arc.id,
                arc.title,
                arc.stage,
                arc.premise,
                if arc.clues.is_empty() {
                    "none".to_string()
                } else {
                    arc.clues.join("; ")
                }
            ));
        }
    }
    if !c.factions.is_empty() {
        lines.push("Factions:".to_string());
        for f in &c.factions {
            lines.push(format!(
                "- [{}] {} (disposition {}): {}",
                f.id, f.name, f.disposition, f.agenda
            ));
        }
    }
    if !c.cast.is_empty() {
        lines.push(
            "Recurring Cast (reuse an id in npc.recurring_id to continue their story!):"
                .to_string(),
        );
        for m in &c.cast {
            lines.push(format!(
                "- [{}] {} ({}, status: {}, last Floor {}, rel: {}): {}",
                m.id, m.name, m.role, m.status, m.last_floor, m.relationship, m.goal
            ));
        }
    }
    if !c.player_ledger.is_empty() {
        lines.push("Recent Player Deeds:".to_string());
        for deed in c.player_ledger.iter().rev().take(6) {
            lines.push(format!("- {deed}"));
        }
    }
    if !c.facts.is_empty() {
        lines.push("Durable World Facts (preserve these; never contradict them):".to_string());
        for fact in &c.facts {
            lines.push(format!(
                "- [{}] ({}, {}) {} | Topics: {}",
                fact.id,
                fact.kind.as_str(),
                fact.visibility.as_str(),
                fact.statement,
                fact.topics.join(", ")
            ));
        }
    }
    if !request.recent_conversations.is_empty() {
        lines.push("Recent Conversations:".to_string());
        for conv in &request.recent_conversations {
            lines.push(format!("- {}: {}", conv.actor_name, conv.summary));
        }
    }
    if lines.is_empty() {
        "Fresh expedition — seed 1-2 compelling overarching mysteries, 1-2 factions, and introduce the first recurring fellow delver.".to_string()
    } else {
        lines.join("\n")
    }
}

pub(super) fn format_telemetry_section(request: &DungeonFloorRequest) -> String {
    let p = &request.tactical_profile;
    let mut lines = Vec::new();
    if !p.dominant_style.is_empty() {
        lines.push(format!("- Dominant Style: {}", p.dominant_style));
    }
    if !p.top_skills.is_empty() {
        lines.push(format!("- Top Skills Used: {}", p.top_skills.join(", ")));
    }
    if !p.unlocked_damage_kinds.is_empty() {
        lines.push(format!(
            "- Unlocked Damage Kinds (never make a foe immune to all of these!): {}",
            p.unlocked_damage_kinds.join(", ")
        ));
    }
    lines.push(format!(
        "- Knockouts: {}, Potions Used: {}",
        p.knockouts, p.potions_used
    ));
    if !p.recent_doctrines.is_empty() {
        let hist: Vec<String> = p
            .recent_doctrines
            .iter()
            .map(|d| {
                format!(
                    "F{}: {} [{}]",
                    d.floor_number,
                    d.doctrine_name,
                    d.motifs.join(", ")
                )
            })
            .collect();
        lines.push(format!(
            "- Recent Floor Doctrines (DO NOT repeat): {}",
            hist.join(" | ")
        ));
    }
    lines.join("\n")
}

/// Extracts a top-level JSON object slice from raw LLM text (stripping optional code fences).
pub(super) fn extract_json_object<'a>(raw: &'a str, label: &str) -> Result<&'a str, String> {
    let trimmed = raw.trim();
    let unfenced = strip_code_fences(trimmed);
    let start = unfenced
        .find('{')
        .ok_or_else(|| format!("no JSON object found in {label} output"))?;
    let end = unfenced
        .rfind('}')
        .ok_or_else(|| format!("unterminated JSON object in {label} output"))?;
    if end < start {
        return Err(format!("unterminated JSON object in {label} output"));
    }
    Ok(&unfenced[start..=end])
}

/// Parses a `GeneratedFloorSpec` from raw LLM text (stripping optional code fences).
pub fn parse_floor_spec(raw: &str) -> Result<GeneratedFloorSpec, String> {
    let slice = extract_json_object(raw, "floor generation")?;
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
