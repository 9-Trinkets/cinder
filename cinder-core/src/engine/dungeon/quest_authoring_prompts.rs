//! Focused, positive-only prompts, parser, and deterministic fallback for
//! engine-owned Standalone and Sequel Guild commissions.

use super::quest_authoring::{QuestAuthoringMode, QuestAuthoringRequest};
use super::quests::{GeneratedCommissionSpec, QuestSiteDraft};
use super::spec::extract_json_object;

pub const QUEST_AUTHOR_SYSTEM_PROMPT: &str = "\
You write one concise, atmospheric Guild Commission Board contract for a fantasy dungeon-crawler RPG.
Match the assigned patron, archetype, and target floor exactly.
Refer to the guild simply as \"the Guild\" or \"the Adventurers' Guild\".
Write all item, site, and creature names in natural Title Case (never snake_case).
Never include mechanical numbers or jargon (HP, MP, damage, level, EXP, Gold).
Respond ONLY with a single valid JSON object matching the exact schema requested.";

/// Builds a tiny, single-purpose prompt for either a Standalone commission or
/// a direct Sequel to one completed commission.
pub fn build_quest_authoring_prompt(request: &QuestAuthoringRequest) -> String {
    let landmarks = if request.surface_landmarks.is_empty() {
        "Surface settlement above the dungeon".to_string()
    } else {
        request.surface_landmarks.join(", ")
    };
    let floor_context = request
        .source_floor_summary
        .as_deref()
        .map(|s| format!("Recent Floor Explored: {s}\n"))
        .unwrap_or_default();
    let chronicle = if request.chronicle_highlights.is_empty() {
        String::new()
    } else {
        format!(
            "Recent World Lore & Deeds:\n- {}\n",
            request.chronicle_highlights.join("\n- ")
        )
    };
    let avoid_titles = if request.existing_titles.is_empty() {
        String::new()
    } else {
        format!(
            "Existing Commission Titles (pick a distinct title): {}\n",
            request.existing_titles.join(", ")
        )
    };

    match &request.mode {
        QuestAuthoringMode::Standalone { archetype, patron } => {
            let patron_line = match patron {
                Some(p) if !p.bio.is_empty() => format!("Patron: {} — {}", p.name, p.bio),
                Some(p) => format!("Patron: {}", p.name),
                None => {
                    "Patron: Invent one concise surface townsfolk name and role (<Role> <Name>)."
                        .to_string()
                }
            };
            let include_patron_field = patron.is_none();
            let (task_rule, schema) = archetype_task_and_schema(
                archetype,
                request.target_floor,
                include_patron_field,
                false,
            );
            format!(
                "Surface Landmarks: {landmarks}\n\
Target Floor: Floor {floor}\n\
Locale: {locale}\n\
{patron_line}\n\
{floor_context}{chronicle}{avoid_titles}\n\
Task: {task_rule}\n\
Write a fresh standalone Guild Commission from this patron's perspective.\n\n\
Return ONLY a valid JSON object matching this exact schema:\n\
{schema}",
                floor = request.target_floor,
                locale = request.locale,
            )
        }
        QuestAuthoringMode::Sequel {
            archetype,
            parent_title,
            parent_story,
            parent_lore,
            existing_arc_title,
            chain_step,
            patron,
            ..
        } => {
            let patron_line = if patron.bio.is_empty() {
                format!("Patron: {}", patron.name)
            } else {
                format!("Patron: {} — {}", patron.name, patron.bio)
            };
            let arc_line = match existing_arc_title.as_deref() {
                Some(arc) => format!("Story Arc: \"{arc}\" (Part {chain_step})"),
                None => format!(
                    "Story Arc: Part {chain_step} (coin one concise arc_title uniting Part 1 and Part {chain_step})"
                ),
            };
            let include_arc_field = existing_arc_title.is_none();
            let (task_rule, schema) = archetype_task_and_schema(
                archetype,
                request.target_floor,
                false,
                include_arc_field,
            );
            format!(
                "Surface Landmarks: {landmarks}\n\
Target Floor: Floor {floor}\n\
Locale: {locale}\n\
{patron_line}\n\
{arc_line}\n\
Prior Completed Commission (Part {}): \"{parent_title}\"\n\
Prior Premise: {parent_story}\n\
What Was Discovered: {parent_lore}\n\
{floor_context}{avoid_titles}\n\
Task: {task_rule}\n\
Write a direct sequel from {} that immediately builds on what was just discovered in \"{parent_title}\".\n\n\
Return ONLY a valid JSON object matching this exact schema:\n\
{schema}",
                chain_step.saturating_sub(1),
                patron.name,
                floor = request.target_floor,
                locale = request.locale,
            )
        }
    }
}

/// Parses the LLM JSON into a `GeneratedCommissionSpec` and stamps engine-owned
/// fields (`archetype`, `patron_name`, `follows_quest_id`, `arc_title`) so the
/// model cannot drift them.
pub fn parse_quest_authoring_spec(
    raw: &str,
    request: &QuestAuthoringRequest,
) -> Result<GeneratedCommissionSpec, String> {
    let slice = extract_json_object(raw, "quest author")?;
    let mut spec: GeneratedCommissionSpec =
        serde_json::from_str(slice).map_err(|e| format!("invalid quest authoring JSON: {e}"))?;

    spec.archetype = request.mode.archetype().to_string();
    if let Some(patron) = request.mode.patron() {
        spec.patron_name = patron.name.clone();
    }
    match &request.mode {
        QuestAuthoringMode::Standalone { .. } => {
            spec.arc_id.clear();
            spec.arc_title.clear();
            spec.follows_quest_id.clear();
        }
        QuestAuthoringMode::Sequel {
            parent_quest_id,
            existing_arc_title,
            ..
        } => {
            spec.follows_quest_id = parent_quest_id.clone();
            if let Some(arc) = existing_arc_title {
                spec.arc_title = arc.clone();
            }
        }
    }
    if spec.title.trim().is_empty() || spec.story.trim().is_empty() {
        return Err("quest author response missing title or story".to_string());
    }
    Ok(spec)
}

/// Deterministic offline fallback matching the exact `QuestAuthoringRequest`.
pub fn fallback_quest_commission(request: &QuestAuthoringRequest) -> GeneratedCommissionSpec {
    let floor = request.target_floor;
    let patron_name = request
        .mode
        .patron()
        .map(|p| p.name.clone())
        .unwrap_or_else(|| "Guild Archivist".to_string());
    let (story_prefix, arc_title, follows_quest_id) = match &request.mode {
        QuestAuthoringMode::Standalone { .. } => (
            format!("{patron_name} reviewed recent reports from the Labyrinth"),
            String::new(),
            String::new(),
        ),
        QuestAuthoringMode::Sequel {
            parent_quest_id,
            parent_title,
            existing_arc_title,
            ..
        } => (
            format!("Building directly on what you uncovered in \"{parent_title}\", {patron_name}"),
            existing_arc_title
                .clone()
                .unwrap_or_else(|| parent_title.clone()),
            parent_quest_id.clone(),
        ),
    };

    let mut spec = match request.mode.archetype() {
        "investigate_site" => GeneratedCommissionSpec {
            archetype: "investigate_site".to_string(),
            title: format!("Echoes Carved on Floor {floor}"),
            patron_name: patron_name.clone(),
            story: format!(
                "{story_prefix} and needs a delver to examine twin inscribed markers deeper on Floor {floor}."
            ),
            sites: vec![
                QuestSiteDraft {
                    label: "Cracked Boundary Stele".to_string(),
                    inspect_text: "A basalt pillar scored with deep vertical survey marks."
                        .to_string(),
                    clue: "The stele dates this stratum centuries before the surface city was walled."
                        .to_string(),
                },
                QuestSiteDraft {
                    label: "Sunken Waystone Plinth".to_string(),
                    inspect_text: "A half-buried ring of carved brass and pale stone.".to_string(),
                    clue: "Matching runes confirm the Labyrinth's floors were linked by deliberate seals."
                        .to_string(),
                },
            ],
            lore_fact_id: format!("survey_tablets_floor_{floor}"),
            lore_topics: vec![patron_name, "Boundary Stele".to_string()],
            lore_statement: format!(
                "Ancient survey tablets on Floor {floor} show the Labyrinth's strata were sealed long before the Guild was founded."
            ),
            ..Default::default()
        },
        "deliver_parcel" => GeneratedCommissionSpec {
            archetype: "deliver_parcel".to_string(),
            title: format!("Sealed Dispatch for Floor {floor}"),
            patron_name: patron_name.clone(),
            story: format!(
                "{story_prefix} needs a wax-sealed brass cipher lens carried down to Scout Talia on Floor {floor}."
            ),
            target_label: "Wax-Sealed Cipher Lens".to_string(),
            target_description: "A cushioned brass case sealed with Guild wax.".to_string(),
            recipient_name: "Scout Talia".to_string(),
            recipient_role_hint: format!("a Guild scout mapping Floor {floor}"),
            delivery_note:
                "Scout Talia breaks the wax seal with quiet relief, checking the lens against her lantern."
                    .to_string(),
            lore_fact_id: format!("cipher_lens_floor_{floor}"),
            lore_topics: vec![patron_name, "Scout Talia".to_string()],
            lore_statement: format!(
                "Guild scouts on Floor {floor} rely on brass cipher lenses to read hidden markings in shifting stone."
            ),
            ..Default::default()
        },
        "avenge_foe" => GeneratedCommissionSpec {
            archetype: "avenge_foe".to_string(),
            title: format!("Hunt the Stalker of Floor {floor}"),
            patron_name: patron_name.clone(),
            story: format!(
                "{story_prefix} posted a bounty on a scarred predator prowling Floor {floor} that ambushed recent scouts."
            ),
            quarry_name: format!("Ash-Scarred Stalker of Floor {floor}"),
            quarry_inspect:
                "A scarred apex hunter prowling the passages, its hide marked by broken blades."
                    .to_string(),
            target_label: "Scarred Stalker Crest".to_string(),
            target_description:
                "A notched bone crest claimed from the predator—unmistakable proof for the Guild Hall."
                    .to_string(),
            lore_fact_id: format!("stalker_of_floor_{floor}"),
            lore_topics: vec![patron_name, format!("Floor {floor}")],
            lore_statement: format!(
                "A scarred apex predator haunted the passages of Floor {floor} until it was finally brought down."
            ),
            ..Default::default()
        },
        "gather_flora" => GeneratedCommissionSpec {
            archetype: "gather_flora".to_string(),
            title: format!("Deep-Root Specimens of Floor {floor}"),
            patron_name: patron_name.clone(),
            story: format!(
                "{story_prefix} needs two fresh stems of pale cave-bloom harvested from Floor {floor}."
            ),
            target_label: "Pale Cave-Bloom".to_string(),
            target_description: "A translucent blossom prized for restorative tinctures.".to_string(),
            location_label: "Pale Cave-Bloom Cluster".to_string(),
            location_inspect: "Delicate silver-white blossoms clinging to damp stonework."
                .to_string(),
            required_count: 2,
            lore_fact_id: format!("cave_bloom_floor_{floor}"),
            lore_topics: vec![patron_name, "Pale Cave-Bloom".to_string()],
            lore_statement: format!(
                "Pale cave-blooms growing on Floor {floor} distill into potent draughts for deep expeditions."
            ),
            ..Default::default()
        },
        "gather_monster_drop" => GeneratedCommissionSpec {
            archetype: "gather_monster_drop".to_string(),
            title: format!("Glimmer Shards of Floor {floor}"),
            patron_name: patron_name.clone(),
            story: format!(
                "{story_prefix} seeks three crystalline shards shed by the beasts roaming Floor {floor}."
            ),
            target_label: "Resonant Carapace Shard".to_string(),
            target_description: "A faceted mineral shard pulsing faintly with stored mana."
                .to_string(),
            required_count: 3,
            lore_fact_id: format!("glimmer_shards_floor_{floor}"),
            lore_topics: vec![patron_name, "Resonant Carapace Shard".to_string()],
            lore_statement: format!(
                "Creatures on Floor {floor} calcify ambient Labyrinth mana into resonant carapace shards."
            ),
            ..Default::default()
        },
        _ => GeneratedCommissionSpec {
            archetype: "retrieve_memento".to_string(),
            title: format!("The Silver Compass of Floor {floor}"),
            patron_name: patron_name.clone(),
            story: format!(
                "{story_prefix} believes a vanished expedition's silver compass still lies hidden on Floor {floor}."
            ),
            target_label: "Tarnished Wayfinder Compass".to_string(),
            target_description: "A dented silver compass etched with a Guild scout's initials."
                .to_string(),
            location_label: "Weathered Scout's Satchel".to_string(),
            location_inspect: "A torn canvas satchel wedged beside the masonry.".to_string(),
            discovery_note:
                "Inside the folded flap rests a tarnished silver compass wrapped in oilcloth."
                    .to_string(),
            lore_fact_id: format!("compass_of_floor_{floor}"),
            lore_topics: vec![patron_name, "Wayfinder Compass".to_string()],
            lore_statement: format!(
                "An earlier Guild expedition reached Floor {floor} before losing its silver wayfinder compass."
            ),
            ..Default::default()
        },
    };
    spec.arc_title = arc_title;
    spec.follows_quest_id = follows_quest_id;
    spec
}

pub(super) fn slugify_arc(input: &str) -> String {
    let mut out = String::new();
    let mut prev_sep = true;
    for ch in input.chars() {
        if ch.is_ascii_alphanumeric() {
            out.push(ch.to_ascii_lowercase());
            prev_sep = false;
        } else if !prev_sep {
            out.push('_');
            prev_sep = true;
        }
    }
    out.trim_matches('_').to_string()
}

fn archetype_task_and_schema(
    archetype: &str,
    floor: u32,
    include_patron: bool,
    include_arc_title: bool,
) -> (String, String) {
    let mut common = vec![
        r#""title": "Short evocative commission title""#.to_string(),
        r#""story": "2 sentences explaining why the patron needs this done""#.to_string(),
    ];
    if include_patron {
        common.push(r#""patron_name": "Concise <Role> <Name>""#.to_string());
    }
    if include_arc_title {
        common.push(
            r#""arc_title": "Short overarching title for this two-part story arc""#.to_string(),
        );
    }
    let common_str = common.join(", ");
    let lore = r#""lore_fact_id": "stable_snake_case_id", "lore_topics": ["topic 1", "topic 2"], "lore_statement": "One objective world-lore sentence revealed upon completion.""#;

    match archetype {
        "investigate_site" => (
            format!("Author a lore investigation with 2 sites to study on Floor {floor}."),
            format!(
                r#"{{{common_str}, "sites": [{{"label": "Title Case Site 1", "inspect_text": "1-2 sentences", "clue": "1-2 sentence revelation"}}, {{"label": "Title Case Site 2", "inspect_text": "1-2 sentences", "clue": "1-2 sentence revelation"}}], {lore}}}"#
            ),
        ),
        "deliver_parcel" => (
            format!("Author a sealed parcel delivery to a named dungeon NPC on Floor {floor}."),
            format!(
                r#"{{{common_str}, "target_label": "Title Case Parcel Name", "target_description": "1-2 sentences", "recipient_name": "Short Given Name", "recipient_role_hint": "short role phrase", "delivery_note": "1 sentence narration on handover", {lore}}}"#
            ),
        ),
        "retrieve_memento" => (
            format!("Author a lost keepsake hidden inside a pack or cache on Floor {floor}."),
            format!(
                r#"{{{common_str}, "target_label": "Title Case Keepsake Name", "target_description": "1-2 sentences", "location_label": "Title Case Cache Name", "location_inspect": "1-2 sentences", "discovery_note": "1 sentence narration when found", {lore}}}"#
            ),
        ),
        "avenge_foe" => (
            format!(
                "Author a vendetta against a named elite creature on Floor {floor} that drops a trophy."
            ),
            format!(
                r#"{{{common_str}, "quarry_name": "Title Case Quarry Name", "quarry_inspect": "1-2 sentences", "target_label": "Title Case Trophy Proof", "target_description": "1-2 sentences", {lore}}}"#
            ),
        ),
        "gather_flora" => (
            format!("Author harvesting 2-3 rare flora specimens growing on Floor {floor}."),
            format!(
                r#"{{{common_str}, "target_label": "Title Case Specimen Name", "target_description": "1-2 sentences", "location_label": "Title Case Plant Cluster", "location_inspect": "1-2 sentences", "required_count": 2, {lore}}}"#
            ),
        ),
        _ => (
            format!(
                "Author collecting 2-3 monster reagents dropped by creatures on Floor {floor}."
            ),
            format!(
                r#"{{{common_str}, "target_label": "Title Case Reagent Name", "target_description": "1-2 sentences", "required_count": 3, {lore}}}"#
            ),
        ),
    }
}
