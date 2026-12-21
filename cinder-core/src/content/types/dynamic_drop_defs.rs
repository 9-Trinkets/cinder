use super::ItemDefinition;
use serde::{Deserialize, Serialize};
use uuid::Uuid;

/// Pack-authored specification for dynamically instantiated loot/corpse items
/// dropped by actors (for example, unique remains carrying randomized keepsakes).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct DynamicDropCatalog {
    /// ID prefix used for generated item instances (e.g. `"husk"` -> `"husk-{archetype}-{uuid}"`).
    #[serde(default)]
    pub id_prefix: String,
    /// Optional fallback archetype ID when reconstructing an unrecognized ID matching `id_prefix`.
    #[serde(default)]
    pub default_archetype: Option<String>,
    /// Per-archetype dynamic drop templates.
    #[serde(default)]
    pub templates: Vec<DynamicDropTemplate>,
}

/// Template for generating unique drop items for a given actor archetype.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DynamicDropTemplate {
    /// Canonical archetype or actor template ID (e.g. `"slime_mite"`).
    pub archetype: String,
    /// Keywords matched case-insensitively when normalizing raw archetype or ID strings.
    #[serde(default)]
    pub match_keywords: Vec<String>,
    /// Display label for generated items.
    pub label: String,
    /// Optional fallback description when `variants` is empty.
    #[serde(default)]
    pub default_description: Option<String>,
    /// Static aliases always attached to generated items.
    #[serde(default)]
    pub aliases: Vec<String>,
    /// Alias templates containing `{index}` (e.g. `"slime_mite_husk_{index}"`).
    #[serde(default)]
    pub indexed_aliases: Vec<String>,
    /// Static tags always attached to generated items.
    #[serde(default)]
    pub tags: Vec<String>,
    /// Tag templates containing `{index}` (e.g. `"slime_mite_husk_{index}"`).
    #[serde(default)]
    pub indexed_tags: Vec<String>,
    /// Optional XP awarded when this generated item is recycled.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub recycle_xp: Option<u32>,
    /// Onstage actor tags that receive an initial seeded drop of this template at game start.
    #[serde(default)]
    pub seed_actor_tags: Vec<String>,
    /// Exact onstage actor IDs that receive an initial seeded drop of this template at game start.
    #[serde(default)]
    pub seed_actor_ids: Vec<String>,
    /// Pool of distinct descriptions and extra aliases cycled deterministically by index.
    #[serde(default)]
    pub variants: Vec<DynamicDropVariant>,
}

/// One atmospheric variant inside a [`DynamicDropTemplate`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DynamicDropVariant {
    pub description: String,
    #[serde(default)]
    pub alias: String,
}

impl DynamicDropCatalog {
    pub fn is_empty(&self) -> bool {
        self.templates.is_empty()
    }

    /// Normalizes a raw archetype or actor ID into a canonical template archetype if matched.
    pub fn normalize_archetype<'a>(&'a self, raw: &'a str) -> &'a str {
        let lower = raw.trim().to_ascii_lowercase();
        for template in &self.templates {
            if template.archetype.eq_ignore_ascii_case(&lower)
                || template
                    .match_keywords
                    .iter()
                    .any(|kw| lower.contains(&kw.to_ascii_lowercase()))
            {
                return template.archetype.as_str();
            }
        }
        raw
    }

    /// Finds the template governing `archetype` (exact or keyword-normalized).
    pub fn template_for(&self, archetype: &str) -> Option<&DynamicDropTemplate> {
        let normalized = self.normalize_archetype(archetype);
        self.templates
            .iter()
            .find(|t| t.archetype.eq_ignore_ascii_case(normalized))
    }

    /// Generates a single uniquely-identified drop item for `archetype`.
    pub fn generate_single(&self, archetype: &str, index: usize) -> Option<ItemDefinition> {
        let template = self.template_for(archetype)?;
        let prefix = if self.id_prefix.is_empty() {
            "drop"
        } else {
            self.id_prefix.as_str()
        };
        let item_id = format!("{prefix}-{}-{}", template.archetype, Uuid::new_v4());
        Some(build_item_from_template(&item_id, template, index))
    }

    /// Generates `count` uniquely-identified drop items for `archetype`.
    pub fn generate_batch(
        &self,
        archetype: &str,
        count: usize,
        start_index: usize,
    ) -> Vec<ItemDefinition> {
        let mut items = Vec::with_capacity(count);
        for i in 0..count {
            if let Some(item) = self.generate_single(archetype, start_index + i + 1) {
                items.push(item);
            }
        }
        items
    }

    /// Reconstructs an item definition for an unregistered dynamic ID matching `id_prefix`.
    pub fn reconstruct_for_id(&self, raw_id: &str) -> Option<ItemDefinition> {
        if self.id_prefix.is_empty() || self.templates.is_empty() {
            return None;
        }
        let clean_id = raw_id.trim();
        let lower = clean_id.to_ascii_lowercase();
        let prefix_lower = self.id_prefix.to_ascii_lowercase();
        let dash_prefix = format!("{prefix_lower}-");
        let under_prefix = format!("{prefix_lower}_");
        if !lower.starts_with(&dash_prefix)
            && !lower.starts_with(&under_prefix)
            && !lower.contains(&prefix_lower)
        {
            return None;
        }

        let rest = lower
            .strip_prefix(&dash_prefix)
            .or_else(|| lower.strip_prefix(&under_prefix))
            .unwrap_or(&lower);

        let template = self
            .templates
            .iter()
            .find(|t| {
                rest.contains(&t.archetype.to_ascii_lowercase())
                    || t.match_keywords
                        .iter()
                        .any(|kw| rest.contains(&kw.to_ascii_lowercase()))
            })
            .or_else(|| {
                self.default_archetype
                    .as_deref()
                    .and_then(|arch| self.template_for(arch))
            })
            .or_else(|| self.templates.first())?;

        let index = clean_id
            .split(['_', '-'])
            .next_back()
            .filter(|s| !s.is_empty() && s.chars().all(|c| c.is_ascii_digit()))
            .and_then(|num| num.parse::<usize>().ok())
            .unwrap_or(1);

        Some(build_item_from_template(clean_id, template, index))
    }
}

fn build_item_from_template(
    item_id: &str,
    template: &DynamicDropTemplate,
    index: usize,
) -> ItemDefinition {
    let idx = index.max(1);
    let idx_str = idx.to_string();

    let (description, variant_alias) = if !template.variants.is_empty() {
        let variant = &template.variants[(idx - 1) % template.variants.len()];
        (
            variant.description.clone(),
            (!variant.alias.is_empty()).then_some(variant.alias.clone()),
        )
    } else {
        (
            template
                .default_description
                .clone()
                .unwrap_or_else(|| format!("Remains of {}.", template.label)),
            None,
        )
    };

    let mut aliases = template.aliases.clone();
    if let Some(alias) = variant_alias
        && !aliases.iter().any(|a| a.eq_ignore_ascii_case(&alias))
    {
        aliases.push(alias);
    }
    for pattern in &template.indexed_aliases {
        let rendered = pattern.replace("{index}", &idx_str);
        if !aliases.iter().any(|a| a.eq_ignore_ascii_case(&rendered)) {
            aliases.push(rendered);
        }
    }
    if !aliases.iter().any(|a| a.eq_ignore_ascii_case(item_id)) {
        aliases.push(item_id.to_string());
        let lower = item_id.to_ascii_lowercase();
        if lower != item_id {
            aliases.push(lower);
        }
    }

    let mut tags = template.tags.clone();
    for pattern in &template.indexed_tags {
        let rendered = pattern.replace("{index}", &idx_str);
        if !tags.iter().any(|t| t.eq_ignore_ascii_case(&rendered)) {
            tags.push(rendered);
        }
    }
    if !tags.iter().any(|t| t.eq_ignore_ascii_case(item_id)) {
        tags.push(item_id.to_string());
    }

    ItemDefinition {
        id: item_id.to_string(),
        label: template.label.clone(),
        description,
        aliases,
        tags,
        recycle_xp: template.recycle_xp,
        ..Default::default()
    }
}
