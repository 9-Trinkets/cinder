use crate::content::types::ContentPack;
use crate::engine::dialogue::DialogueGenerator;
use crate::engine::dungeon::{
    ChronicleDelta, StoryArc, WorldChronicle, WorldFact, WorldFactKind, WorldFactVisibility,
};
use crate::engine::state::WorldState;
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CampaignCharter {
    pub title: String,
    pub opening: String,
    pub lore: Vec<CampaignLore>,
    pub cast: Vec<CampaignCharacter>,
    pub arcs: Vec<CampaignArc>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CampaignLore {
    pub id: String,
    pub kind: CampaignLoreKind,
    pub statement: String,
    pub topics: Vec<String>,
    pub visibility: WorldFactVisibility,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CampaignLoreKind {
    People,
    Deity,
    Faith,
    Realm,
    Organization,
    History,
    Dungeon,
    Creature,
}

impl CampaignLoreKind {
    const ALL: [Self; 8] = [
        Self::People,
        Self::Deity,
        Self::Faith,
        Self::Realm,
        Self::Organization,
        Self::History,
        Self::Dungeon,
        Self::Creature,
    ];

    fn fact_kind(self) -> WorldFactKind {
        match self {
            Self::People | Self::Creature => WorldFactKind::Species,
            Self::Deity => WorldFactKind::Mythology,
            Self::Faith | Self::Organization => WorldFactKind::Institution,
            Self::Realm | Self::Dungeon => WorldFactKind::Location,
            Self::History => WorldFactKind::History,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CampaignCharacter {
    pub id: String,
    pub name: String,
    pub role: String,
    pub goal: String,
    pub connection: String,
}

impl CampaignCharacter {
    pub(crate) fn actor_id(&self) -> String {
        format!("npc_campaign_{}", self.id)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CampaignArc {
    pub id: String,
    pub title: String,
    pub premise: String,
}

pub struct CampaignRequest {
    pub seed: u64,
    pub locale: String,
    pub guild_template: String,
    pub surface_places: Vec<String>,
    pub surface_residents: Vec<String>,
}

impl CampaignRequest {
    pub(crate) fn new(content: &ContentPack, seed: u64, guild_template: String) -> Self {
        Self {
            seed,
            locale: content.locale.clone(),
            guild_template,
            surface_places: content
                .rooms
                .iter()
                .map(|room| room.title.clone())
                .collect(),
            surface_residents: content
                .actors
                .iter()
                .filter(|actor| !actor.is_offstage())
                .map(|actor| actor.name.clone())
                .collect(),
        }
    }
}

pub(crate) const SYSTEM_PROMPT: &str = "\
You are the Campaign Designer for a fantasy dungeon crawler. Invent the world before play begins; \
do not generate a floor, quests, game rules, or an outcome for the player. Treat the supplied Guild \
template, places, and residents as established. Create a tight set of connected conflicts, not an \
encyclopedia. Use the requested locale. Return only one JSON object.";

pub(crate) fn initialize(
    content: &ContentPack,
    state: &mut WorldState,
    designer: &dyn DialogueGenerator,
    seed: u64,
) -> Result<(), String> {
    let Some(config) = content
        .settings
        .dungeon
        .as_ref()
        .filter(|config| config.generates_campaign())
    else {
        return Ok(());
    };
    let request = CampaignRequest::new(content, seed, config.campaign_template.clone());
    let charter = designer
        .generate_campaign(&request)
        .and_then(|charter| {
            charter.validate(content)?;
            Ok(charter)
        })
        .map_err(|error| {
            eprintln!("[cinder] Campaign Designer failed: {error}");
            "campaign generation failed".to_string()
        })?;
    state.generated_world.chronicle = charter.seed_chronicle();
    state.generated_world.campaign = Some(charter);
    Ok(())
}

pub(crate) fn build_prompt(request: &CampaignRequest) -> String {
    let entry = r#"{"statement":"...","topics":["..."]}"#;
    format!(
        "Locale: {}\nVariation seed: {}\nGuild template: {}\n\
        Established places: {}\nEstablished residents: {}\n\n\
        Use this JSON shape:\n\
        {{\"title\":\"...\",\"opening\":\"...\",\"lore\":{{\
        \"peoples\":{entry},\"deity\":{entry},\"faith\":{entry},\"realms\":{entry},\
        \"organization\":{entry},\"history\":{entry},\"dungeon_account\":{entry},\
        \"dungeon_secret\":{entry},\"creature\":{entry}}},\
        \"cast\":[{{\"id\":\"...\",\"name\":\"...\",\"role\":\"...\",\"goal\":\"...\",\"connection\":\"...\"}}],\
        \"arcs\":[{{\"id\":\"...\",\"title\":\"...\",\"premise\":\"...\"}}]}}\n\
        Fill all nine lore keys. Keep schema keys in English; localize the prose. Each entry needs \
        a statement of at most 350 characters and recognizable topics a player might ask about. \
        Do not return a lore array or add kind, id, or visibility to a lore entry. Name at least two \
        peoples and two realms in their respective entries. Give the faith a practice and describe \
        a creature's behavior rather than stats. The dungeon_secret is private; never put it into \
        the public dungeon_account or the opening. Use unique lower_snake_case ids for cast and \
        arcs. Write a short public opening paragraph before the existing Guild introduction. \
        Supply 3-6 recurring delvers, rivals, or traders \
        discoverable underground, with distinct short given names not used by surface residents. \
        Give them ties to the world and one another. Supply three unresolved arcs: personal stakes, \
        a faction conflict, and a deeper mystery. Link each to lore or cast; never prescribe its ending.",
        request.locale,
        request.seed,
        request.guild_template,
        request.surface_places.join(", "),
        request.surface_residents.join(", "),
    )
}

#[derive(Deserialize)]
struct CampaignDraft {
    title: String,
    opening: String,
    lore: LoreDraft,
    cast: Vec<CampaignCharacter>,
    arcs: Vec<CampaignArc>,
}

#[derive(Deserialize)]
struct LoreDraft {
    peoples: LoreEntry,
    deity: LoreEntry,
    faith: LoreEntry,
    realms: LoreEntry,
    organization: LoreEntry,
    history: LoreEntry,
    dungeon_account: LoreEntry,
    dungeon_secret: LoreEntry,
    creature: LoreEntry,
}

#[derive(Deserialize)]
struct LoreEntry {
    statement: String,
    topics: Vec<String>,
}

pub(crate) fn parse_draft(response: &str) -> Result<CampaignCharter, String> {
    use CampaignLoreKind::*;
    let draft: CampaignDraft = serde_json::from_str(response)
        .map_err(|error| format!("invalid Campaign Designer draft: {error}"))?;
    let lore = draft.lore;
    Ok(CampaignCharter {
        title: draft.title,
        opening: draft.opening,
        cast: draft.cast,
        arcs: draft.arcs,
        lore: [
            ("world_peoples", People, lore.peoples),
            ("world_deity", Deity, lore.deity),
            ("world_faith", Faith, lore.faith),
            ("world_realms", Realm, lore.realms),
            ("world_organization", Organization, lore.organization),
            ("world_history", History, lore.history),
            ("world_dungeon_account", Dungeon, lore.dungeon_account),
            ("world_dungeon_secret", Dungeon, lore.dungeon_secret),
            ("world_creature", Creature, lore.creature),
        ]
        .into_iter()
        .map(|(id, kind, entry)| CampaignLore {
            id: id.into(),
            kind,
            statement: entry.statement,
            topics: entry.topics,
            visibility: if id == "world_dungeon_secret" {
                WorldFactVisibility::GmOnly
            } else {
                WorldFactVisibility::Public
            },
        })
        .collect(),
    })
}

impl CampaignCharter {
    pub(crate) fn validate(&self, content: &ContentPack) -> Result<(), String> {
        if !valid_text(&self.title, 100) || !valid_text(&self.opening, 650) {
            return Err("campaign needs a concise title and public opening".into());
        }
        let mut ids = BTreeSet::new();
        self.validate_lore(&mut ids)?;
        self.validate_cast(content, &mut ids)?;
        if self.arcs.len() != 3
            || self.arcs.iter().any(|arc| {
                !insert_id(&mut ids, &arc.id)
                    || !valid_text(&arc.title, 100)
                    || !valid_text(&arc.premise, 350)
            })
        {
            return Err("campaign needs three distinct, actionable arc seeds".into());
        }
        Ok(())
    }

    fn validate_lore(&self, ids: &mut BTreeSet<String>) -> Result<(), String> {
        if self.lore.len() > 16 {
            return Err(format!(
                "campaign has {} lore entries; maximum is 16",
                self.lore.len()
            ));
        }
        for kind in CampaignLoreKind::ALL {
            if !self.lore.iter().any(|fact| fact.kind == kind) {
                return Err(format!("campaign lore is missing the {kind:?} category"));
            }
        }
        for visibility in [WorldFactVisibility::Public, WorldFactVisibility::GmOnly] {
            if !self
                .lore
                .iter()
                .any(|fact| fact.kind == CampaignLoreKind::Dungeon && fact.visibility == visibility)
            {
                return Err(format!("campaign is missing {visibility:?} dungeon lore"));
            }
        }
        for fact in &self.lore {
            if !insert_id(ids, &fact.id)
                || !valid_text(&fact.statement, 350)
                || !(1..=8).contains(&fact.topics.len())
                || fact.topics.iter().any(|topic| !valid_text(topic, 80))
            {
                return Err(format!(
                    "campaign lore entry {:?} has an invalid id, statement, or topics",
                    fact.id
                ));
            }
        }
        Ok(())
    }

    fn validate_cast(
        &self,
        content: &ContentPack,
        ids: &mut BTreeSet<String>,
    ) -> Result<(), String> {
        let mut names: BTreeSet<_> = content
            .actors
            .iter()
            .map(|actor| actor.name.trim().to_lowercase())
            .collect();
        if !(3..=6).contains(&self.cast.len())
            || self.cast.iter().any(|actor| {
                !insert_id(ids, &actor.id)
                    || !valid_text(&actor.name, 40)
                    || actor.name.contains(',')
                    || !names.insert(actor.name.trim().to_lowercase())
                    || content.actor(&actor.actor_id()).is_some()
                    || !valid_text(&actor.role, 120)
                    || !valid_text(&actor.goal, 250)
                    || !valid_text(&actor.connection, 250)
            })
        {
            return Err("campaign has invalid or conflicting recurring characters".into());
        }
        Ok(())
    }

    pub(crate) fn seed_chronicle(&self) -> WorldChronicle {
        WorldChronicle {
            arcs: self
                .arcs
                .iter()
                .map(|arc| StoryArc {
                    id: arc.id.clone(),
                    title: arc.title.clone(),
                    premise: arc.premise.clone(),
                    stage: "foreshadowed".into(),
                    clues: Vec::new(),
                })
                .collect(),
            facts: self
                .lore
                .iter()
                .map(|fact| WorldFact {
                    id: format!("campaign_{}", fact.id),
                    topics: fact.topics.clone(),
                    statement: fact.statement.clone(),
                    kind: fact.kind.fact_kind(),
                    visibility: fact.visibility,
                    introduced_on_floor: 0,
                })
                .collect(),
            ..Default::default()
        }
    }

    pub(crate) fn apply_floor_delta(
        &self,
        chronicle: &mut WorldChronicle,
        floor: u32,
        delta: &ChronicleDelta,
    ) {
        let mut delta = delta.clone();
        delta.fact_updates.retain(|fact| {
            !fact
                .id
                .trim_start_matches(|ch: char| !ch.is_ascii_alphanumeric())
                .to_ascii_lowercase()
                .strip_prefix("campaign")
                .is_some_and(|suffix| suffix.starts_with(|ch: char| !ch.is_ascii_alphanumeric()))
        });
        chronicle.apply_delta(floor, &delta);
        for arc in &mut chronicle.arcs {
            if let Some(original) = self.arcs.iter().find(|original| original.id == arc.id) {
                arc.title.clone_from(&original.title);
                arc.premise.clone_from(&original.premise);
            }
        }
    }
}

fn valid_text(value: &str, max: usize) -> bool {
    !value.trim().is_empty() && value.chars().count() <= max
}

fn insert_id(ids: &mut BTreeSet<String>, id: &str) -> bool {
    id.len() <= 32
        && id.starts_with(|ch: char| ch.is_ascii_lowercase())
        && !id.ends_with('_')
        && !id.contains("__")
        && id
            .bytes()
            .all(|ch| ch.is_ascii_lowercase() || ch.is_ascii_digit() || ch == b'_')
        && ids.insert(id.to_owned())
}

pub(crate) fn format_debut_cast(cast: &[CampaignCharacter]) -> String {
    if cast.is_empty() {
        return "Introduce an original character with actor_id: null and a distinct name.".into();
    }
    let cast = cast
        .iter()
        .map(|actor| {
            format!(
                "- [{}] {}: {}. Goal: {}. Connection: {}.",
                actor.actor_id(),
                actor.name,
                actor.role,
                actor.goal,
                actor.connection
            )
        })
        .collect::<Vec<_>>()
        .join("\n");
    format!(
        "Campaign characters available for their debut:\n{cast}\n\
            Choose one if they fit this floor and its assigned profile. Use their exact actor_id and \
            name, preserving their role, goal, and ties. Otherwise introduce an original character \
            with actor_id: null and a distinct name. Never reveal GM-only lore in a greeting."
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::test_fixtures::minimal_test_pack;
    use serde_json::{Value, json};

    fn example_draft() -> Value {
        let pack = minimal_test_pack();
        let prompt = build_prompt(&CampaignRequest::new(&pack, 1, "Guild".into()));
        let schema = prompt
            .lines()
            .find(|line| line.starts_with(r#"{"title":"#))
            .unwrap();
        let mut draft: Value =
            serde_json::from_str(schema).expect("prompt includes valid example JSON");
        draft["cast"] = json!(["Saela", "Ilven", "Raeth"].map(|name| json!({
            "id": name.to_lowercase(), "name": name, "role": "delver", "goal": "Find the gate", "connection": "Works for the Guild"
        })));
        draft["arcs"] = json!(["trader", "oath", "buried_gate"].map(|id| json!({
            "id": id, "title": "The buried gate", "premise": "A chartered expedition is missing."
        })));
        draft
    }

    #[test]
    fn the_prompt_shape_passes_lore_validation_without_extra_entries() {
        let mut draft = example_draft();
        draft["lore"]["dungeon_secret"] = json!({
            "statement": "The gate protects a reservoir.",
            "topics": ["gate"],
            "visibility": "public",
        });
        let charter = parse_draft(&draft.to_string()).unwrap();
        charter.validate(&minimal_test_pack()).unwrap();
        let chronicle = charter.seed_chronicle();
        assert!(chronicle.facts.iter().any(|fact| {
            fact.statement == "The gate protects a reservoir."
                && fact.visibility == WorldFactVisibility::GmOnly
        }));
    }

    #[test]
    fn an_incomplete_draft_reports_the_missing_section() {
        let mut draft = example_draft();
        draft["lore"].as_object_mut().unwrap().remove("deity");
        assert!(
            parse_draft(&draft.to_string())
                .unwrap_err()
                .contains("missing field `deity`")
        );
    }
}
