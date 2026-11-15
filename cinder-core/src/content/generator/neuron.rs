//! Neuron / Synapse dynamic LLM content generator.
//!
//! Queries dedicated workflow roles (`cinder_item_author`, `cinder_actor_author`,
//! `cinder_wave_author`, `cinder_description_author`) to author emergent game content
//! at runtime with graceful fallback to `ProceduralContentGenerator` on error or timeout.

use std::collections::BTreeMap;
use std::sync::Arc;

use serde::Deserialize;
use uuid::Uuid;

use crate::content::types::{
    ActorDefinition, ActorSpawnScheduleDefinition, ItemDefinition, WaveDefinition,
};
use crate::engine::neuron::{NeuronRoleService, WorkflowDefinition};

use super::{
    ActorGenerationContext, DescriptionContext, DynamicContentGenerator, ItemGenerationContext,
    ProceduralContentGenerator, WaveGenerationContext,
};

pub const ITEM_AUTHOR_ROLE: &str = "cinder_item_author";
pub const ACTOR_AUTHOR_ROLE: &str = "cinder_actor_author";
pub const WAVE_AUTHOR_ROLE: &str = "cinder_wave_author";
pub const DESCRIPTION_AUTHOR_ROLE: &str = "cinder_description_author";

pub struct NeuronContentGenerator {
    workflow: WorkflowDefinition,
    service: Arc<NeuronRoleService>,
    fallback: Arc<dyn DynamicContentGenerator>,
}

impl std::fmt::Debug for NeuronContentGenerator {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("NeuronContentGenerator")
            .field("workflow", &self.workflow)
            .field("fallback", &self.fallback)
            .finish()
    }
}

impl NeuronContentGenerator {
    /// Creates a new `NeuronContentGenerator` using the default role service.
    pub fn new(workflow: WorkflowDefinition) -> Result<Self, String> {
        let service = crate::engine::neuron::build_role_service()?;
        Ok(Self::new_with_service(workflow, service))
    }

    /// Creates a new `NeuronContentGenerator` with an existing role service.
    pub fn new_with_service(workflow: WorkflowDefinition, service: NeuronRoleService) -> Self {
        Self {
            workflow,
            service: Arc::new(service),
            fallback: Arc::new(ProceduralContentGenerator),
        }
    }

    /// Customizes the fallback generator (defaults to `ProceduralContentGenerator`).
    pub fn with_fallback(mut self, fallback: Arc<dyn DynamicContentGenerator>) -> Self {
        self.fallback = fallback;
        self
    }

    fn execute_role(&self, role_name: &str, prompt: String) -> Result<String, String> {
        self.service
            .execute_role_detailed(&self.workflow, role_name, prompt, None)
            .map(|resp| resp.text)
            .map_err(|err| format!("role '{role_name}' execution failed: {err}"))
    }
}

#[allow(dead_code)]
#[derive(Debug, Deserialize)]
struct RawDynamicItem {
    #[serde(default)]
    id: Option<String>,
    #[serde(default)]
    name: Option<String>,
    #[serde(default)]
    label: Option<String>,
    #[serde(default)]
    description: Option<String>,
    #[serde(default)]
    inspect_text: Option<String>,
    #[serde(default)]
    category: Option<String>,
    #[serde(default)]
    rarity: Option<String>,
    #[serde(default)]
    energy_yield: Option<u32>,
    #[serde(default)]
    tags: Vec<String>,
    #[serde(default)]
    aliases: Vec<String>,
}

#[allow(dead_code)]
#[derive(Debug, Deserialize)]
struct RawDynamicActor {
    #[serde(default)]
    id: Option<String>,
    #[serde(default)]
    name: Option<String>,
    #[serde(default)]
    inspect_text: Option<String>,
    #[serde(default)]
    description: Option<String>,
    #[serde(default)]
    max_hp: Option<i32>,
    #[serde(default)]
    attack: Option<i32>,
    #[serde(default)]
    defense: Option<i32>,
    #[serde(default)]
    speed: Option<i32>,
    #[serde(default)]
    behavior: Option<String>,
    #[serde(default)]
    tags: Vec<String>,
    #[serde(default)]
    aliases: Vec<String>,
}

#[allow(dead_code)]
#[derive(Debug, Deserialize)]
struct RawDynamicWave {
    #[serde(default)]
    id: Option<String>,
    #[serde(default)]
    name: Option<String>,
    #[serde(default)]
    duration_minutes: Option<u32>,
    #[serde(default)]
    narrative_lines: Vec<String>,
    #[serde(default)]
    start_message: Option<String>,
    #[serde(default)]
    actors: Vec<RawDynamicActor>,
    #[serde(default)]
    spawns: Vec<RawDynamicSpawn>,
}

#[allow(dead_code)]
#[derive(Debug, Deserialize)]
struct RawDynamicSpawn {
    #[serde(default)]
    id: Option<String>,
    #[serde(default)]
    template_id: Option<String>,
    #[serde(default)]
    room_id: Option<String>,
    #[serde(default)]
    batch_size: Option<usize>,
    #[serde(default)]
    interval_minutes: Option<u32>,
    #[serde(default)]
    total_count: Option<usize>,
    #[serde(default)]
    party_order: Option<String>,
}

/// Extracts a JSON substring from potentially markdown-fenced or commented text.
pub fn extract_json_slice(text: &str, open: char, close: char) -> Option<&str> {
    let start = text.find(open)?;
    let end = text.rfind(close)?;
    if start <= end {
        Some(&text[start..=end])
    } else {
        None
    }
}

/// Parses a JSON array or single object into a list of `ItemDefinition`.
pub fn parse_items_json(
    raw_text: &str,
    ctx: &ItemGenerationContext,
) -> Result<Vec<ItemDefinition>, String> {
    let payload = extract_json_slice(raw_text, '[', ']')
        .or_else(|| extract_json_slice(raw_text, '{', '}'))
        .ok_or_else(|| "no JSON found in item author response".to_string())?;

    let raw_items: Vec<RawDynamicItem> = if payload.starts_with('[') {
        serde_json::from_str(payload).map_err(|e| format!("invalid item JSON array: {e}"))?
    } else {
        // Try parsing single object
        let single: RawDynamicItem =
            serde_json::from_str(payload).map_err(|e| format!("invalid item JSON object: {e}"))?;
        vec![single]
    };

    if raw_items.is_empty() {
        return Err("empty items list returned by author".to_string());
    }

    let mut items = Vec::with_capacity(raw_items.len());
    for (_i, raw) in raw_items.into_iter().enumerate() {
        let base_id = raw.id.unwrap_or_else(|| Uuid::new_v4().to_string());
        let id = if base_id.starts_with("husk-") {
            base_id
        } else {
            format!("husk-{}-{}", ctx.archetype, base_id)
        };
        let label = raw
            .name
            .or(raw.label)
            .unwrap_or_else(|| format!("{} Husk", super::title_case(&ctx.archetype)));
        let description = raw
            .inspect_text
            .or(raw.description)
            .unwrap_or_else(|| format!("An atmospheric remnant of {}.", ctx.archetype));

        let mut tags = raw.tags;
        if !tags.contains(&ctx.archetype) {
            tags.push(ctx.archetype.clone());
        }
        if !tags.iter().any(|t| t == "dynamic") {
            tags.push("dynamic".to_string());
        }
        if !tags.iter().any(|t| t == "husk") {
            tags.push("husk".to_string());
        }
        if !tags.iter().any(|t| t == "corpse") {
            tags.push("corpse".to_string());
        }
        if !tags.iter().any(|t| t == "burnable") {
            tags.push("burnable".to_string());
        }

        let mut aliases = raw.aliases;
        let lower_label = label.to_ascii_lowercase();
        if !aliases.iter().any(|a| a == &lower_label) {
            aliases.push(lower_label);
        }
        let arch_husk = format!("{}_husk", ctx.archetype);
        if !aliases.iter().any(|a| a == &arch_husk) {
            aliases.push(arch_husk);
        }
        let space_husk = format!("{} husk", ctx.archetype.replace('_', " "));
        if !aliases.iter().any(|a| a == &space_husk) {
            aliases.push(space_husk);
        }
        if !aliases.iter().any(|a| a == "husk") {
            aliases.push("husk".to_string());
        }
        if !aliases.iter().any(|a| a == "corpse") {
            aliases.push("corpse".to_string());
        }

        items.push(ItemDefinition {
            id,
            label,
            description,
            tags,
            aliases,
            ..Default::default()
        });
    }

    Ok(items)
}

/// Parses a JSON array or single object into a list of `ActorDefinition`.
pub fn parse_actors_json(
    raw_text: &str,
    ctx: &ActorGenerationContext,
) -> Result<Vec<ActorDefinition>, String> {
    let payload = extract_json_slice(raw_text, '[', ']')
        .or_else(|| extract_json_slice(raw_text, '{', '}'))
        .ok_or_else(|| "no JSON found in actor author response".to_string())?;

    let raw_actors: Vec<RawDynamicActor> = if payload.starts_with('[') {
        serde_json::from_str(payload).map_err(|e| format!("invalid actor JSON array: {e}"))?
    } else {
        let single: RawDynamicActor =
            serde_json::from_str(payload).map_err(|e| format!("invalid actor JSON object: {e}"))?;
        vec![single]
    };

    if raw_actors.is_empty() {
        return Err("empty actors list returned by author".to_string());
    }

    let total_actors = raw_actors.len();
    let mut actors = Vec::with_capacity(total_actors);
    for (i, raw) in raw_actors.into_iter().enumerate() {
        let id = raw.id.unwrap_or_else(|| {
            if total_actors == 1 {
                ctx.archetype.clone()
            } else {
                format!("{}_var_{}", ctx.archetype, i + 1)
            }
        });
        let name = raw
            .name
            .unwrap_or_else(|| format!("{} Variant #{}", super::title_case(&ctx.archetype), i + 1));
        let inspect_text = raw
            .inspect_text
            .or(raw.description)
            .unwrap_or_else(|| format!("A mutated variant of {}.", ctx.archetype));

        let mut initial_stats = BTreeMap::new();
        let base_hp = raw.max_hp.unwrap_or(20);
        let hp = if ctx.scaling_factor > 1.0 {
            (base_hp as f32 * ctx.scaling_factor).round() as i32
        } else {
            base_hp
        };
        initial_stats.insert("hp".to_string(), hp);
        if let Some(att) = raw.attack {
            initial_stats.insert("attack".to_string(), att);
        }
        if let Some(def) = raw.defense {
            initial_stats.insert("defense".to_string(), def);
        }
        if let Some(spd) = raw.speed {
            initial_stats.insert("speed".to_string(), spd);
        }

        let mut tags = raw.tags;
        if !tags.contains(&ctx.archetype) {
            tags.push(ctx.archetype.clone());
        }
        if !tags.iter().any(|t| t == "dynamic") {
            tags.push("dynamic".to_string());
        }
        if !tags.iter().any(|t| t == "hostile") {
            tags.push("hostile".to_string());
        }

        let mut aliases = raw.aliases;
        if !aliases.contains(&ctx.archetype) {
            aliases.push(ctx.archetype.clone());
        }
        let lower_name = name.to_ascii_lowercase();
        if !aliases.contains(&lower_name) {
            aliases.push(lower_name);
        }

        actors.push(ActorDefinition {
            id,
            name,
            inspect_text,
            initial_stats,
            attackable: true,
            initial_hostile: true,
            tags,
            aliases,
            ..Default::default()
        });
    }

    Ok(actors)
}

/// Parses a JSON object into a `WaveDefinition`.
pub fn parse_wave_json(
    raw_text: &str,
    ctx: &WaveGenerationContext,
) -> Result<WaveDefinition, String> {
    let payload = extract_json_slice(raw_text, '{', '}')
        .ok_or_else(|| "no JSON object found in wave author response".to_string())?;

    let raw: RawDynamicWave =
        serde_json::from_str(payload).map_err(|e| format!("invalid wave JSON: {e}"))?;

    let id = raw
        .id
        .unwrap_or_else(|| format!("dynamic_wave_{}", ctx.wave_number));
    let duration_minutes = raw
        .duration_minutes
        .map(|d| d.max(ctx.duration_minutes))
        .unwrap_or(ctx.duration_minutes.max(15));
    let narrative_lines = raw.narrative_lines;

    let default_room = ctx
        .approach_rooms
        .first()
        .cloned()
        .unwrap_or_else(|| "entry".to_string());

    let mut actors = Vec::new();
    let mut actor_ids = std::collections::HashSet::new();
    for raw_actor in raw.actors {
        let act_id = raw_actor
            .id
            .unwrap_or_else(|| format!("{}_threat_{}", id, actors.len() + 1));
        actor_ids.insert(act_id.clone());
        let name = raw_actor.name.unwrap_or_else(|| super::title_case(&act_id));
        let inspect_text = raw_actor
            .inspect_text
            .or(raw_actor.description)
            .unwrap_or_else(|| format!("An aggressive threat in {}.", ctx.world_title));
        let mut initial_stats = std::collections::BTreeMap::new();
        initial_stats.insert("hp".to_string(), raw_actor.max_hp.unwrap_or(20));
        if let Some(att) = raw_actor.attack {
            initial_stats.insert("attack".to_string(), att);
        }
        if let Some(def) = raw_actor.defense {
            initial_stats.insert("defense".to_string(), def);
        }
        actors.push(ActorDefinition {
            id: act_id.clone(),
            name,
            inspect_text,
            initial_stats,
            attackable: true,
            initial_hostile: true,
            aliases: vec![act_id],
            ..Default::default()
        });
    }

    let default_archetype = ctx
        .known_hostile_archetypes
        .first()
        .cloned()
        .unwrap_or_else(|| "hostile_threat".to_string());

    let spawns = if !raw.spawns.is_empty() {
        raw.spawns
            .into_iter()
            .enumerate()
            .map(|(i, s)| {
                let template_id = s
                    .template_id
                    .filter(|t| ctx.known_hostile_archetypes.contains(t) || actor_ids.contains(t))
                    .unwrap_or_else(|| {
                        if ctx.known_hostile_archetypes.is_empty() {
                            default_archetype.clone()
                        } else {
                            ctx.known_hostile_archetypes[i % ctx.known_hostile_archetypes.len()]
                                .clone()
                        }
                    });
                ActorSpawnScheduleDefinition {
                    id: s.id.or_else(|| Some(format!("{id}_squad_{i}"))),
                    template_id,
                    room_id: s.room_id.unwrap_or_else(|| default_room.clone()),
                    batch_size: s.batch_size.unwrap_or(2),
                    interval_minutes: s.interval_minutes.unwrap_or(1),
                    total_count: s.total_count.unwrap_or(2),
                    party_order: s
                        .party_order
                        .or_else(|| Some(format!("deploy {}", ctx.target_room))),
                    ..Default::default()
                }
            })
            .collect()
    } else {
        vec![ActorSpawnScheduleDefinition {
            id: Some(format!("{id}_squad_0")),
            template_id: default_archetype,
            room_id: default_room,
            batch_size: 2,
            interval_minutes: 1,
            total_count: 2,
            party_order: Some(format!("deploy {}", ctx.target_room)),
            ..Default::default()
        }]
    };

    let wave_var = format!("{}_wave", ctx.world_title.to_lowercase());
    let on_start_effects = vec![crate::content::types::AdvanceEffect::SetStoryVar {
        key: wave_var,
        value: ctx.wave_number.to_string(),
    }];

    let start_message = ctx.alert_style.clone().or_else(|| {
        raw.start_message.or_else(|| {
            Some(format!(
                "{}.wave_{}_alert",
                ctx.world_title.to_lowercase(),
                ctx.wave_number
            ))
        })
    });

    Ok(WaveDefinition {
        id,
        duration_minutes,
        cooldown_minutes: None,
        narrative_lines,
        start_message,
        spawns,
        actors,
        on_start_effects,
    })
}

impl DynamicContentGenerator for NeuronContentGenerator {
    fn generate_items(&self, ctx: &ItemGenerationContext) -> Result<Vec<ItemDefinition>, String> {
        let prompt = serde_json::json!({
            "archetype": ctx.archetype,
            "count": ctx.count,
            "start_index": ctx.start_index,
            "theme": ctx.theme,
            "keywords": ctx.keywords,
            "room_id": ctx.room_id,
            "metadata": ctx.metadata,
        })
        .to_string();

        match self.execute_role(ITEM_AUTHOR_ROLE, prompt) {
            Ok(response) => match parse_items_json(&response, ctx) {
                Ok(items) => Ok(items),
                Err(err) => {
                    eprintln!("Item author parsing failed, falling back to procedural: {err}");
                    self.fallback.generate_items(ctx)
                }
            },
            Err(err) => {
                eprintln!("Item author role execution failed, falling back to procedural: {err}");
                self.fallback.generate_items(ctx)
            }
        }
    }

    fn generate_actors(
        &self,
        ctx: &ActorGenerationContext,
    ) -> Result<Vec<ActorDefinition>, String> {
        let prompt = serde_json::json!({
            "archetype": ctx.archetype,
            "variant_count": ctx.variant_count,
            "scaling_factor": ctx.scaling_factor,
            "theme": ctx.theme,
            "base_template_id": ctx.base_template_id,
            "metadata": ctx.metadata,
        })
        .to_string();

        match self.execute_role(ACTOR_AUTHOR_ROLE, prompt) {
            Ok(response) => match parse_actors_json(&response, ctx) {
                Ok(actors) => Ok(actors),
                Err(err) => {
                    eprintln!("Actor author parsing failed, falling back to procedural: {err}");
                    self.fallback.generate_actors(ctx)
                }
            },
            Err(err) => {
                eprintln!("Actor author role execution failed, falling back to procedural: {err}");
                self.fallback.generate_actors(ctx)
            }
        }
    }

    fn generate_wave(&self, ctx: &WaveGenerationContext) -> Result<WaveDefinition, String> {
        let prompt = serde_json::json!({
            "wave_number": ctx.wave_number,
            "category_index": ctx.category_index,
            "difficulty_scale": ctx.difficulty_scale,
            "duration_minutes": ctx.duration_minutes,
            "approach_rooms": ctx.approach_rooms,
            "target_room": ctx.target_room,
            "world_title": ctx.world_title,
            "world_description": ctx.world_description,
            "world_tags": ctx.world_tags,
            "known_hostile_archetypes": ctx.known_hostile_archetypes,
            "metadata": ctx.metadata,
        })
        .to_string();

        match self.execute_role(WAVE_AUTHOR_ROLE, prompt) {
            Ok(response) => match parse_wave_json(&response, ctx) {
                Ok(wave) => Ok(wave),
                Err(err) => {
                    eprintln!("Wave author parsing failed, falling back to procedural: {err}");
                    self.fallback.generate_wave(ctx)
                }
            },
            Err(err) => {
                eprintln!("Wave author role execution failed, falling back to procedural: {err}");
                self.fallback.generate_wave(ctx)
            }
        }
    }

    fn generate_description(&self, ctx: &DescriptionContext) -> Result<String, String> {
        let prompt = serde_json::json!({
            "target_id": ctx.target_id,
            "target_kind": ctx.target_kind,
            "observer_id": ctx.observer_id,
            "tone": ctx.tone,
            "metadata": ctx.metadata,
        })
        .to_string();

        match self.execute_role(DESCRIPTION_AUTHOR_ROLE, prompt) {
            Ok(response) => {
                let trimmed = response.trim();
                let clean = trimmed.trim_matches(['"', '\'', '`']).trim();
                if !clean.is_empty() {
                    Ok(clean.to_string())
                } else {
                    self.fallback.generate_description(ctx)
                }
            }
            Err(err) => {
                eprintln!("Description author role execution failed, falling back: {err}");
                self.fallback.generate_description(ctx)
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parse_items_json_array() {
        let json = r#"
        ```json
        [
            {
                "id": "husk-slime_stalker-relic_containment_core",
                "name": "Containment Core Relic",
                "inspect_text": "Pulsing with a faint violet luminescence, warm to the touch.",
                "category": "Relic",
                "tags": ["luminescent", "valuable"]
            }
        ]
        ```
        "#;
        let ctx = ItemGenerationContext {
            archetype: "slime_stalker".to_string(),
            count: 1,
            ..Default::default()
        };
        let items = parse_items_json(json, &ctx).expect("parse items");
        assert_eq!(items.len(), 1);
        assert_eq!(items[0].id, "husk-slime_stalker-relic_containment_core");
        assert_eq!(items[0].label, "Containment Core Relic");
        assert_eq!(
            items[0].description,
            "Pulsing with a faint violet luminescence, warm to the touch."
        );
        assert!(items[0].tags.contains(&"slime_stalker".to_string()));
        assert!(items[0].tags.contains(&"dynamic".to_string()));
    }

    #[test]
    fn test_parse_actors_json_array() {
        let json = r#"
        [
            {
                "id": "caustic_stalker_prime",
                "name": "Caustic Stalker Prime",
                "inspect_text": "Its carapace drips with bio-acidic fluid that hisses against the grating.",
                "max_hp": 45,
                "attack": 12,
                "defense": 5,
                "speed": 110
            }
        ]
        "#;
        let ctx = ActorGenerationContext {
            archetype: "slime_stalker".to_string(),
            variant_count: 1,
            scaling_factor: 1.0,
            ..Default::default()
        };
        let actors = parse_actors_json(json, &ctx).expect("parse actors");
        assert_eq!(actors.len(), 1);
        assert_eq!(actors[0].id, "caustic_stalker_prime");
        assert_eq!(actors[0].name, "Caustic Stalker Prime");
        assert_eq!(actors[0].initial_stats.get("hp"), Some(&45));
        assert_eq!(actors[0].initial_stats.get("attack"), Some(&12));
    }

    #[test]
    fn test_parse_wave_json() {
        let json = r#"
        {
            "id": "wave_alpha_breach",
            "name": "Alpha Breach",
            "duration_minutes": 20,
            "narrative_lines": ["Alarms shriek as blast door 4 ruptures!"],
            "spawns": [
                {
                    "template_id": "slime_stalker",
                    "room_id": "east_shaft",
                    "batch_size": 2,
                    "interval_minutes": 2,
                    "total_count": 6
                }
            ]
        }
        "#;
        let ctx = WaveGenerationContext {
            wave_number: 3,
            approach_rooms: vec!["east_shaft".to_string()],
            target_room: "soma_shrine".to_string(),
            world_title: "Soma".to_string(),
            known_hostile_archetypes: vec!["slime_stalker".to_string()],
            ..Default::default()
        };
        let wave = parse_wave_json(json, &ctx).expect("parse wave");
        assert_eq!(wave.id, "wave_alpha_breach");
        assert_eq!(wave.duration_minutes, 20);
        assert_eq!(wave.spawns.len(), 1);
        assert_eq!(wave.spawns[0].total_count, 6);
        assert_eq!(
            wave.narrative_lines[0],
            "Alarms shriek as blast door 4 ruptures!"
        );
        assert_eq!(wave.start_message.as_deref(), Some("soma.wave_3_alert"));
    }
}
