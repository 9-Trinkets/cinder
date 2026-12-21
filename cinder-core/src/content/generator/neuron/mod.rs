//! Neuron / Synapse dynamic LLM content generator.
//!
//! Queries dedicated workflow roles (`cinder_item_author`, `cinder_actor_author`,
//! `cinder_wave_author`, `cinder_description_author`) to author emergent game content
//! at runtime with graceful fallback to `ProceduralContentGenerator` on error or timeout.

mod parsing;
pub use parsing::{
    extract_json_slice, parse_actors_json, parse_items_json, parse_items_json_with_catalog,
    parse_wave_json,
};

use std::sync::Arc;

use crate::content::types::{ActorDefinition, DynamicDropCatalog, ItemDefinition, WaveDefinition};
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
    catalog: Arc<DynamicDropCatalog>,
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
        let catalog = Arc::new(DynamicDropCatalog::default());
        Self {
            workflow,
            service: Arc::new(service),
            fallback: Arc::new(ProceduralContentGenerator::with_catalog(Arc::clone(
                &catalog,
            ))),
            catalog,
        }
    }

    /// Binds a pack-authored dynamic drop catalog for ID prefixes, tags, aliases, and fallback.
    pub fn with_catalog(mut self, catalog: Arc<DynamicDropCatalog>) -> Self {
        self.fallback = Arc::new(ProceduralContentGenerator::with_catalog(Arc::clone(
            &catalog,
        )));
        self.catalog = catalog;
        self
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
            Ok(response) => match parse_items_json_with_catalog(&response, ctx, &self.catalog) {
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
            "player_level": ctx.player_level.max(1),
            "difficulty_scale": ctx.difficulty_scale,
            "duration_seconds": ctx.duration_seconds,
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
            Ok(response) => parse_wave_json(&response, ctx),
            Err(err) => Err(format!("Wave author role execution failed: {err}")),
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
        assert_eq!(wave.duration_seconds, 20);
        assert_eq!(wave.spawns.len(), 1);
        assert_eq!(wave.spawns[0].total_count, 6);
        assert_eq!(
            wave.narrative_lines[0],
            "Alarms shriek as blast door 4 ruptures!"
        );
        assert_eq!(wave.start_message.as_deref(), Some("soma.wave_3_alert"));
    }
}
