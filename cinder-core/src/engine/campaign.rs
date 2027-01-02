use crate::content::types::ContentPack;
use crate::engine::dungeon::{
    ChronicleDelta, StoryArc, WorldChronicle, WorldFact, WorldFactKind, WorldFactVisibility,
};
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

mod initialization;
pub(crate) use initialization::initialize;

const MAX_TITLE_CHARS: usize = 100;
const MAX_OPENING_CHARS: usize = 650;
const MAX_CAST_ROLE_CHARS: usize = 120;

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
    pub reserved_actor_names: Vec<String>,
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
            reserved_actor_names: content
                .actors
                .iter()
                .map(|actor| actor.name.trim().to_string())
                .collect(),
        }
    }
}

pub(crate) fn build_prompt(request: &CampaignRequest) -> String {
    let entry = r#"{"statement":"...","topics":["..."]}"#;
    let actor = r#"{"name":"...","role":"Guild cartographer","goal":"...","connection":"..."}"#;
    let arc = r#"{"title":"...","premise":"..."}"#;
    format!(
        "Locale: {}\nVariation seed: {}\nGuild template: {}\n\
        Established places: {}\nReserved actor names (do not reuse for the new cast): {}\n\n\
        Naming briefs for the three cast slots, in order:\n{}\n\
        Coin a short given name for each slot using its opening sound and rhythm. Treat these \
        as sound cues, not literal spellings; adapt to the requested language and script. \
        Give the three names distinct sounds rather than variants of one familiar fantasy name.\n\n\
        Use this JSON shape:\n\
        {{\"title\":\"...\",\"opening\":\"...\",\"lore\":{{\
        \"peoples\":{entry},\"deity\":{entry},\"faith\":{entry},\"realms\":{entry},\
        \"organization\":{entry},\"history\":{entry},\"dungeon_account\":{entry},\
        \"dungeon_secret\":{entry},\"creature\":{entry}}},\
        \"cast\":[{actor},{actor},{actor}],\"arcs\":[{arc},{arc},{arc}]}}\n\
        Fill all nine lore keys. Keep schema keys in English; localize the prose. Each entry needs \
        a statement of at most 350 characters and 1-8 recognizable topics of at most 80 characters \
        each that a player might ask about. \
        Do not return a lore array or add kind, id, or visibility to a lore entry. Name at least two \
        peoples and two realms in their respective entries. Give the faith a practice and describe \
        a creature's behavior rather than stats. The dungeon_secret is private; never put it into \
        the public dungeon_account or the opening. Write a title of at most {MAX_TITLE_CHARS} \
        characters and one public opening paragraph of 2-3 concise sentences (at most \
        {MAX_OPENING_CHARS} characters total) to hook the player just before \
        the existing Guild introduction. Supply exactly three new recurring characters discoverable \
        underground; give them ties to the world and one another. Each name must be distinct and \
        unreserved (max 40 characters, given name only, no comma or epithet). For every cast \
        member, fill role with a short, localized occupation or epithet like \"Guild cartographer\". \
        No sentences, backstory, or empty roles. Aim for 2-5 words and never exceed \
        {MAX_CAST_ROLE_CHARS} characters. Put motivations in goal and relationships in \
        connection; each has a 250-character limit. Do not \
        supply IDs; the engine assigns them. Supply exactly three unresolved arcs in this order: \
        personal stakes, faction conflict, deeper mystery. Each arc title may have at most \
        {MAX_TITLE_CHARS} characters and each premise at most 350 characters. Link each to lore \
        or cast; never prescribe its ending.",
        request.locale,
        request.seed,
        request.guild_template,
        request.surface_places.join(", "),
        request.reserved_actor_names.join(", "),
        super::naming::npc_name_briefs(request.seed, 3),
    )
}

#[derive(Deserialize)]
struct CampaignDraft {
    title: String,
    opening: String,
    lore: LoreDraft,
    cast: [CharacterDraft; 3],
    arcs: [ArcDraft; 3],
}

#[derive(Deserialize)]
struct CharacterDraft {
    name: String,
    role: String,
    goal: String,
    connection: String,
}

#[derive(Deserialize)]
struct ArcDraft {
    title: String,
    premise: String,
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
        title: draft.title.trim().to_string(),
        opening: draft.opening.trim().to_string(),
        cast: draft
            .cast
            .into_iter()
            .enumerate()
            .map(|(index, actor)| CampaignCharacter {
                id: format!("cast_{}", index + 1),
                name: actor.name.trim().to_string(),
                role: actor.role,
                goal: actor.goal,
                connection: actor.connection,
            })
            .collect(),
        arcs: ["arc_personal", "arc_faction", "arc_mystery"]
            .into_iter()
            .zip(draft.arcs)
            .map(|(id, arc)| CampaignArc {
                id: id.into(),
                title: arc.title,
                premise: arc.premise,
            })
            .collect(),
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
        for (field, text, max) in [
            ("title", &self.title, MAX_TITLE_CHARS),
            ("opening", &self.opening, MAX_OPENING_CHARS),
        ] {
            let len = text.trim().chars().count();
            match len {
                0 => return Err(format!("campaign {field} is blank")),
                n if n > max => {
                    return Err(format!(
                        "campaign {field} is {n} characters; maximum is {max}"
                    ));
                }
                _ => {}
            }
        }
        let mut ids = BTreeSet::new();
        self.validate_lore(&mut ids)?;
        self.validate_cast(content, &mut ids)?;
        if self.arcs.len() != 3
            || self.arcs.iter().any(|arc| {
                !insert_id(&mut ids, &arc.id)
                    || !valid_text(&arc.title, MAX_TITLE_CHARS)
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
        if !(3..=6).contains(&self.cast.len()) {
            return Err(format!(
                "campaign cast has {} characters; expected 3 to 6",
                self.cast.len()
            ));
        }
        for (index, actor) in self.cast.iter().enumerate() {
            let slot = index + 1;
            if !insert_id(ids, &actor.id) || content.actor(&actor.actor_id()).is_some() {
                return Err(format!(
                    "campaign character {slot} has an invalid or conflicting id"
                ));
            }
            match actor.role.trim().chars().count() {
                0 => return Err(format!("campaign character {slot} role is blank")),
                n if n > MAX_CAST_ROLE_CHARS => {
                    return Err(format!(
                        "campaign character {slot} role is {n} characters; maximum is {MAX_CAST_ROLE_CHARS}"
                    ));
                }
                _ => {}
            }
            for (field, value, max) in [
                ("name", &actor.name, 40),
                ("goal", &actor.goal, 250),
                ("connection", &actor.connection, 250),
            ] {
                if !valid_text(value, max) {
                    return Err(format!(
                        "campaign character {slot} {field} must be nonempty and at most {max} characters"
                    ));
                }
            }
            if actor.name.contains(',') {
                return Err(format!(
                    "campaign character {slot} name contains a comma; put epithets in role"
                ));
            }
            if !names.insert(actor.name.trim().to_lowercase()) {
                return Err(format!(
                    "campaign character {slot} uses a duplicate or reserved name: {:?}",
                    actor.name
                ));
            }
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
                    tension: String::new(),
                    involved_actors: Vec::new(),
                    clues: Vec::new(),
                    resolution: None,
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
#[path = "campaign_tests.rs"]
mod tests;
