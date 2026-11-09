//! Generic dynamic content generation engine.
//!
//! Provides traits and implementations for authoring items, actor variants,
//! procedural waves, and observation narratives at runtime via procedural rules
//! or LLM (Neuron / Synapse).

pub mod neuron;
pub use neuron::NeuronContentGenerator;

use std::collections::{HashMap, VecDeque};
use std::sync::{Arc, RwLock};

use crate::content::types::{ActorDefinition, ItemDefinition, WaveDefinition};

/// Context parameters for generating one or more dynamic items.
#[derive(Debug, Clone, Default)]
pub struct ItemGenerationContext {
    pub archetype: String,
    pub count: usize,
    pub start_index: usize,
    pub theme: Option<String>,
    pub keywords: Vec<String>,
    pub room_id: Option<String>,
    pub metadata: HashMap<String, String>,
}

/// Context parameters for generating dynamic actor or hostile variants.
#[derive(Debug, Clone, Default)]
pub struct ActorGenerationContext {
    pub archetype: String,
    pub base_template_id: Option<String>,
    pub variant_count: usize,
    pub scaling_factor: f32,
    pub theme: Option<String>,
    pub metadata: HashMap<String, String>,
}

/// Context parameters for planning and generating an upcoming wave.
#[derive(Debug, Clone, Default)]
pub struct WaveGenerationContext {
    pub wave_number: usize,
    pub category_index: usize,
    pub difficulty_scale: f32,
    pub duration_minutes: u32,
    pub approach_rooms: Vec<String>,
    pub target_room: String,
    pub metadata: HashMap<String, String>,
}

/// Context parameters for generating inspect or observation descriptions.
#[derive(Debug, Clone, Default)]
pub struct DescriptionContext {
    pub target_id: String,
    pub target_kind: String,
    pub observer_id: Option<String>,
    pub tone: Option<String>,
    pub metadata: HashMap<String, String>,
}

/// Core interface for dynamic content generators (procedural, LLM, or hybrid).
pub trait DynamicContentGenerator: Send + Sync + std::fmt::Debug {
    /// Generates one or more dynamic items (loot, keepsakes, gear, consumables).
    fn generate_items(&self, ctx: &ItemGenerationContext) -> Result<Vec<ItemDefinition>, String>;

    /// Generates dynamic actor/enemy definitions (variants, stats, appearances).
    fn generate_actors(&self, ctx: &ActorGenerationContext)
    -> Result<Vec<ActorDefinition>, String>;

    /// Generates an entire wave definition (spawns, batch sizes, intervals, orders).
    fn generate_wave(&self, ctx: &WaveGenerationContext) -> Result<WaveDefinition, String>;

    /// Generates inspect or observation description text.
    fn generate_description(&self, ctx: &DescriptionContext) -> Result<String, String>;
}

/// Deterministic procedural generator that operates offline with zero external dependencies.
/// Acts as the reliable baseline for unit tests and fallback for LLM execution.
#[derive(Debug, Default, Clone)]
pub struct ProceduralContentGenerator;

impl DynamicContentGenerator for ProceduralContentGenerator {
    fn generate_items(&self, ctx: &ItemGenerationContext) -> Result<Vec<ItemDefinition>, String> {
        let count = ctx.count.max(1);
        let items = crate::content::dynamic_generator::generate_dynamic_husks(
            &ctx.archetype,
            count,
            ctx.start_index,
        );
        Ok(items)
    }

    fn generate_actors(
        &self,
        ctx: &ActorGenerationContext,
    ) -> Result<Vec<ActorDefinition>, String> {
        let count = ctx.variant_count.max(1);
        let mut actors = Vec::with_capacity(count);
        let base_id = ctx.base_template_id.as_deref().unwrap_or(&ctx.archetype);

        for i in 0..count {
            let instance_id = if count == 1 {
                base_id.to_string()
            } else {
                format!("{base_id}_var_{}", i + 1)
            };
            let label = format!("{} Variant #{}", title_case(&ctx.archetype), i + 1);
            let mut actor = ActorDefinition {
                id: instance_id,
                name: label.clone(),
                inspect_text: format!("A dynamic variant of {}.", ctx.archetype),
                attackable: true,
                initial_hostile: true,
                aliases: vec![
                    ctx.archetype.clone(),
                    ctx.archetype.replace('_', " "),
                    label.to_ascii_lowercase(),
                ],
                ..Default::default()
            };
            if ctx.scaling_factor > 1.0 {
                let scaled_hp = (10.0 * ctx.scaling_factor).round() as i32;
                actor.initial_stats.insert("hp".to_string(), scaled_hp);
            }
            actors.push(actor);
        }
        Ok(actors)
    }

    fn generate_wave(&self, ctx: &WaveGenerationContext) -> Result<WaveDefinition, String> {
        let wave_id = format!("dynamic_wave_{}", ctx.wave_number);
        let room = ctx
            .approach_rooms
            .first()
            .cloned()
            .unwrap_or_else(|| "tundra_ridge".to_string());

        let spawns = match (ctx.wave_number.saturating_sub(1)) / 3 {
            0 => vec![
                crate::content::types::ActorSpawnScheduleDefinition {
                    id: Some(format!("{wave_id}_stalker")),
                    template_id: "slime_stalker".to_string(),
                    room_id: room.clone(),
                    batch_size: 1,
                    interval_minutes: 1,
                    total_count: (ctx.wave_number / 2).max(1),
                    party_order: Some(format!("deploy {}", ctx.target_room)),
                    ..Default::default()
                },
                crate::content::types::ActorSpawnScheduleDefinition {
                    id: Some(format!("{wave_id}_mite")),
                    template_id: "slime_mite".to_string(),
                    room_id: room,
                    batch_size: 2,
                    interval_minutes: 1,
                    total_count: (ctx.wave_number + 1).max(2),
                    party_order: Some(format!("deploy {}", ctx.target_room)),
                    ..Default::default()
                },
            ],
            1 => vec![
                crate::content::types::ActorSpawnScheduleDefinition {
                    id: Some(format!("{wave_id}_crawler")),
                    template_id: "frost_crawler".to_string(),
                    room_id: room.clone(),
                    batch_size: 2,
                    interval_minutes: 1,
                    total_count: 2,
                    party_order: Some(format!("deploy {}", ctx.target_room)),
                    ..Default::default()
                },
                crate::content::types::ActorSpawnScheduleDefinition {
                    id: Some(format!("{wave_id}_burrower")),
                    template_id: "chitin_burrower".to_string(),
                    room_id: room,
                    batch_size: 1,
                    interval_minutes: 1,
                    total_count: 1,
                    party_order: Some(format!("deploy {}", ctx.target_room)),
                    ..Default::default()
                },
            ],
            _ => vec![
                crate::content::types::ActorSpawnScheduleDefinition {
                    id: Some(format!("{wave_id}_hulk")),
                    template_id: "spore_hulk".to_string(),
                    room_id: room.clone(),
                    batch_size: 2,
                    interval_minutes: 1,
                    total_count: 2,
                    party_order: Some(format!("deploy {}", ctx.target_room)),
                    ..Default::default()
                },
                crate::content::types::ActorSpawnScheduleDefinition {
                    id: Some(format!("{wave_id}_strider")),
                    template_id: "thorn_strider".to_string(),
                    room_id: room,
                    batch_size: 2,
                    interval_minutes: 1,
                    total_count: 3,
                    party_order: Some(format!("deploy {}", ctx.target_room)),
                    ..Default::default()
                },
            ],
        };

        let on_start_effects = vec![crate::content::types::AdvanceEffect::SetStoryVar {
            key: "soma_wave".to_string(),
            value: ctx.wave_number.to_string(),
        }];

        Ok(WaveDefinition {
            id: wave_id,
            duration_minutes: ctx.duration_minutes.max(15),
            on_start_effects,
            narrative_lines: vec![],
            start_message: Some(format!("soma.wave_{}_alert", ctx.wave_number)),
            spawns,
        })
    }

    fn generate_description(&self, ctx: &DescriptionContext) -> Result<String, String> {
        Ok(format!(
            "An intriguing {} identified as {}.",
            ctx.target_kind, ctx.target_id
        ))
    }
}

/// An in-memory FIFO prefetch buffer that wraps a `DynamicContentGenerator`.
/// Ensures zero-latency delivery of items and waves during active turns.
#[derive(Debug)]
pub struct PrefetchBuffer {
    generator: Arc<dyn DynamicContentGenerator>,
    item_buffer: Arc<RwLock<HashMap<String, VecDeque<ItemDefinition>>>>,
    wave_buffer: Arc<RwLock<VecDeque<WaveDefinition>>>,
}

impl PrefetchBuffer {
    pub fn new(generator: Arc<dyn DynamicContentGenerator>) -> Self {
        Self {
            generator,
            item_buffer: Arc::new(RwLock::new(HashMap::new())),
            wave_buffer: Arc::new(RwLock::new(VecDeque::new())),
        }
    }

    /// Fetches the next item for the given archetype from the buffer, or generates it immediately.
    pub fn pop_item(&self, archetype: &str) -> Option<ItemDefinition> {
        {
            let mut map = self.item_buffer.write().unwrap();
            if let Some(queue) = map.get_mut(archetype) {
                if let Some(item) = queue.pop_front() {
                    return Some(item);
                }
            }
        }
        // If empty, generate a batch and return the first
        let ctx = ItemGenerationContext {
            archetype: archetype.to_string(),
            count: 3,
            ..Default::default()
        };
        if let Ok(mut items) = self.generator.generate_items(&ctx) {
            if !items.is_empty() {
                let first = items.remove(0);
                if !items.is_empty() {
                    let mut map = self.item_buffer.write().unwrap();
                    map.entry(archetype.to_string()).or_default().extend(items);
                }
                return Some(first);
            }
        }
        None
    }

    /// Pops a pre-fetched wave, or returns None if no wave is buffered.
    pub fn pop_wave(&self) -> Option<WaveDefinition> {
        let mut queue = self.wave_buffer.write().unwrap();
        queue.pop_front()
    }

    /// Pre-fetches items for a given archetype up to the specified target count.
    pub fn prefetch_items(&self, archetype: &str, target_count: usize) {
        let current_count = {
            let map = self.item_buffer.read().unwrap();
            map.get(archetype).map(|q| q.len()).unwrap_or(0)
        };
        if current_count < target_count {
            let needed = target_count - current_count;
            let ctx = ItemGenerationContext {
                archetype: archetype.to_string(),
                count: needed,
                ..Default::default()
            };
            if let Ok(items) = self.generator.generate_items(&ctx) {
                let mut map = self.item_buffer.write().unwrap();
                map.entry(archetype.to_string()).or_default().extend(items);
            }
        }
    }

    /// Pre-fetches an upcoming wave asynchronously in the background.
    pub fn prefetch_wave(&self, ctx: &WaveGenerationContext) {
        let generator = Arc::clone(&self.generator);
        let wave_buffer = Arc::clone(&self.wave_buffer);
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            if let Ok(wave) = generator.generate_wave(&ctx) {
                if let Ok(mut queue) = wave_buffer.write() {
                    queue.push_back(wave);
                }
            }
        });
    }
}

pub fn title_case(s: &str) -> String {
    s.split(['_', ' '])
        .filter(|w| !w.is_empty())
        .map(|w| {
            let mut chars = w.chars();
            match chars.next() {
                None => String::new(),
                Some(first) => first.to_uppercase().collect::<String>() + chars.as_str(),
            }
        })
        .collect::<Vec<_>>()
        .join(" ")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_procedural_generator_items() {
        let generator = ProceduralContentGenerator;
        let ctx = ItemGenerationContext {
            archetype: "slime_mite".to_string(),
            count: 3,
            start_index: 0,
            ..Default::default()
        };
        let items = generator.generate_items(&ctx).expect("generate items");
        assert_eq!(items.len(), 3);
        for item in &items {
            assert!(item.id.starts_with("husk-slime_mite-"));
            assert_eq!(item.label, "Slime Mite Husk");
            assert!(!item.description.is_empty());
        }
    }

    #[test]
    fn test_procedural_generator_actors() {
        let generator = ProceduralContentGenerator;
        let ctx = ActorGenerationContext {
            archetype: "slime_stalker".to_string(),
            variant_count: 2,
            scaling_factor: 1.5,
            ..Default::default()
        };
        let actors = generator.generate_actors(&ctx).expect("generate actors");
        assert_eq!(actors.len(), 2);
        assert_eq!(actors[0].initial_stats.get("hp").copied(), Some(15));
        assert!(actors[0].name.contains("Slime Stalker Variant #1"));
    }

    #[test]
    fn test_procedural_generator_wave() {
        let generator = ProceduralContentGenerator;
        let ctx = WaveGenerationContext {
            wave_number: 4,
            category_index: 1, // Crawlers
            difficulty_scale: 1.25,
            duration_minutes: 20,
            approach_rooms: vec!["exterior_mist".to_string()],
            target_room: "exterior_gate".to_string(),
            ..Default::default()
        };
        let wave = generator.generate_wave(&ctx).expect("generate wave");
        assert_eq!(wave.id, "dynamic_wave_4");
        assert_eq!(wave.duration_minutes, 20);
        assert_eq!(wave.spawns.len(), 2);
        assert_eq!(wave.spawns[0].template_id, "frost_crawler");
        assert_eq!(wave.spawns[0].room_id, "exterior_mist");
        assert_eq!(
            wave.spawns[0].party_order.as_deref(),
            Some("deploy exterior_gate")
        );
        assert_eq!(wave.spawns[1].template_id, "chitin_burrower");
    }

    #[test]
    fn test_prefetch_buffer_pop_and_fill() {
        let generator = Arc::new(ProceduralContentGenerator);
        let buffer = PrefetchBuffer::new(generator);

        // Prefetch 2 items
        buffer.prefetch_items("slime_stalker", 2);

        // Pop items
        let item1 = buffer.pop_item("slime_stalker").expect("pop 1");
        assert!(item1.id.starts_with("husk-slime_stalker-"));

        let item2 = buffer.pop_item("slime_stalker").expect("pop 2");
        assert!(item2.id.starts_with("husk-slime_stalker-"));
        assert_ne!(item1.id, item2.id);

        // Pop when empty dynamically generates a batch
        let item3 = buffer.pop_item("slime_stalker").expect("pop 3 on demand");
        assert!(item3.id.starts_with("husk-slime_stalker-"));
    }
}
