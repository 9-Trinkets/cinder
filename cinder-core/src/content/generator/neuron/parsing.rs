use std::collections::BTreeMap;

use serde::Deserialize;
use uuid::Uuid;

use crate::content::types::{
    ActorDefinition, ActorSpawnScheduleDefinition, DynamicDropCatalog, DynamicDropTemplate,
    ItemDefinition, WaveDefinition,
};

use super::super::{ActorGenerationContext, ItemGenerationContext, WaveGenerationContext};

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
    #[serde(default, alias = "duration_minutes")]
    duration_seconds: Option<u32>,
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
    #[serde(default, alias = "interval_minutes")]
    interval_seconds: Option<u32>,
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
    parse_items_json_with_catalog(raw_text, ctx, &DynamicDropCatalog::default())
}

/// Parses a JSON array or single object into a list of `ItemDefinition`,
/// applying any pack-authored `DynamicDropCatalog` prefix, tags, and aliases.
pub fn parse_items_json_with_catalog(
    raw_text: &str,
    ctx: &ItemGenerationContext,
    catalog: &DynamicDropCatalog,
) -> Result<Vec<ItemDefinition>, String> {
    let payload = extract_json_slice(raw_text, '[', ']')
        .or_else(|| extract_json_slice(raw_text, '{', '}'))
        .ok_or_else(|| "no JSON found in item author response".to_string())?;

    let raw_items: Vec<RawDynamicItem> = if payload.starts_with('[') {
        serde_json::from_str(payload).map_err(|e| format!("invalid item JSON array: {e}"))?
    } else {
        let single: RawDynamicItem =
            serde_json::from_str(payload).map_err(|e| format!("invalid item JSON object: {e}"))?;
        vec![single]
    };

    if raw_items.is_empty() {
        return Err("empty items list returned by author".to_string());
    }

    let template = catalog.template_for(&ctx.archetype);
    let prefix = if catalog.id_prefix.is_empty() {
        "drop"
    } else {
        catalog.id_prefix.as_str()
    };

    let items = raw_items
        .into_iter()
        .map(|raw| build_parsed_dynamic_item(raw, ctx, template, prefix))
        .collect();

    Ok(items)
}

fn build_parsed_dynamic_item(
    raw: RawDynamicItem,
    ctx: &ItemGenerationContext,
    template: Option<&DynamicDropTemplate>,
    prefix: &str,
) -> ItemDefinition {
    let prefix_dash = format!("{prefix}-");
    let base_id = raw.id.unwrap_or_else(|| Uuid::new_v4().to_string());
    let id = if base_id.starts_with(&prefix_dash) || base_id.contains('-') {
        base_id
    } else {
        format!("{prefix}-{}-{}", ctx.archetype, base_id)
    };
    let label = raw
        .name
        .or(raw.label)
        .or_else(|| template.map(|t| t.label.clone()))
        .unwrap_or_else(|| format!("{} Remnant", super::super::title_case(&ctx.archetype)));
    let description = raw
        .inspect_text
        .or(raw.description)
        .unwrap_or_else(|| format!("An atmospheric remnant of {}.", ctx.archetype));

    let mut tags = raw.tags;
    push_unique(&mut tags, &ctx.archetype);
    push_unique(&mut tags, "dynamic");
    if let Some(tpl) = template {
        for tag in &tpl.tags {
            push_unique(&mut tags, tag);
        }
    }

    let mut aliases = raw.aliases;
    push_unique(&mut aliases, &label.to_ascii_lowercase());
    if let Some(tpl) = template {
        for alias in &tpl.aliases {
            push_unique(&mut aliases, alias);
        }
    }

    ItemDefinition {
        id,
        label,
        description,
        tags,
        aliases,
        recycle_xp: template.and_then(|t| t.recycle_xp),
        ..Default::default()
    }
}

fn push_unique(list: &mut Vec<String>, value: &str) {
    if !list.iter().any(|existing| existing == value) {
        list.push(value.to_string());
    }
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
        let name = raw.name.unwrap_or_else(|| {
            format!(
                "{} Variant #{}",
                super::super::title_case(&ctx.archetype),
                i + 1
            )
        });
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
        push_unique(&mut tags, &ctx.archetype);
        push_unique(&mut tags, "dynamic");
        push_unique(&mut tags, "hostile");

        let mut aliases = raw.aliases;
        push_unique(&mut aliases, &ctx.archetype);
        push_unique(&mut aliases, &name.to_ascii_lowercase());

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
    let duration_seconds = raw.duration_seconds.unwrap_or(ctx.duration_seconds.max(60));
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
        let name = raw_actor
            .name
            .unwrap_or_else(|| super::super::title_case(&act_id));
        let inspect_text = raw_actor
            .inspect_text
            .or(raw_actor.description)
            .unwrap_or_else(|| format!("An aggressive threat in {}.", ctx.world_title));
        let mut initial_stats = BTreeMap::new();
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
                    interval_seconds: s.interval_seconds.unwrap_or(10),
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
            interval_seconds: 10,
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
        duration_seconds,
        cooldown_seconds: None,
        narrative_lines,
        start_message,
        spawns,
        actors,
        on_start_effects,
    })
}
