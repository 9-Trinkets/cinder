use super::chronicle_facts::{WorldFact, WorldFactKind, WorldFactUpdate, WorldFactVisibility};
use super::quest_storyteller::{SurfaceResidentBrief, collect_surface_residents};
use super::quests::{
    GeneratedCommissionSpec, GeneratedQuarryFlavor, GeneratedQuest, QuestObjective, QuestSiteDraft,
    QuestStatus, materialize_floor_quests, quest_kind_str,
};
use super::types::GeneratedFloor;
use crate::content::types::{Condition, ContentPack, RoomDefinition, RoomExitDefinition};
use crate::engine::campaign::{CampaignCharacter, CampaignLore, CampaignLoreKind};
use crate::engine::dialogue::DialogueGenerator;
use crate::engine::gameplay_events::GameplayEventKind;
use crate::engine::narrative::{NarrativeLine, NarrativeLines};
use crate::engine::state::WorldState;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ArcPlan {
    title: String,
    lore_ids: Vec<String>,
    beats: Vec<ArcBeat>,
    finale: ArcFinale,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ArcBeat {
    quest_type: ArcQuestType,
    title: String,
    objective: String,
    target: String,
    discovery: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
enum ArcQuestType {
    InvestigateSite,
    RetrieveMemento,
    AvengeFoe,
    GatherFlora,
    DeliverParcel,
}

impl ArcBeat {
    pub(super) fn archetype(&self) -> &'static str {
        match self.quest_type {
            ArcQuestType::InvestigateSite => "investigate_site",
            ArcQuestType::RetrieveMemento => "retrieve_memento",
            ArcQuestType::AvengeFoe => "avenge_foe",
            ArcQuestType::GatherFlora => "gather_flora",
            ArcQuestType::DeliverParcel => "deliver_parcel",
        }
    }

    pub(super) fn floor_brief(&self) -> String {
        format!(
            "Planned commission (first slot): {}. Objective: {}. Target: {}. Fit it to the floor without changing the objective, revealing the discovery early, or linking other commissions to it.",
            self.archetype(),
            self.objective,
            self.target,
        )
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
enum ArcFinale {
    UnlockLocation {
        room_title: String,
        room_description: String,
        anticipation: String,
        revelation: String,
    },
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ActiveArc {
    ordinal: u32,
    plan: ArcPlan,
    quest_ids: Vec<String>,
    resolved: bool,
}

#[derive(Serialize)]
pub struct ArcPlanningRequest {
    pub locale: String,
    pub ordinal: u32,
    pub lore: Vec<CampaignLore>,
    pub cast: Vec<CampaignCharacter>,
    pub surface_residents: Vec<SurfaceResidentBrief>,
    pub facts: Vec<WorldFact>,
    pub recent_deeds: Vec<String>,
    pub recent_arcs: Vec<String>,
}

impl ArcPlanningRequest {
    pub(crate) fn for_world(content: &ContentPack, state: &WorldState) -> Option<Self> {
        let world = &state.generated_world;
        if !world.planned_quest_arcs {
            return None;
        }
        let charter = world.campaign.as_ref()?;
        let ordinal = match &world.active_arc {
            Some(arc) if !arc.resolved => return None,
            Some(arc) => arc.ordinal.checked_add(1)?,
            None => 1,
        };
        Some(Self {
            locale: content.locale.clone(),
            ordinal,
            lore: charter.lore.clone(),
            cast: charter.cast.clone(),
            surface_residents: collect_surface_residents(content, state),
            facts: world.chronicle.facts.clone(),
            recent_deeds: world.chronicle.player_ledger.clone(),
            recent_arcs: world
                .quests
                .iter()
                .rev()
                .filter(|quest| {
                    quest
                        .arc_id
                        .as_deref()
                        .is_some_and(|id| id.starts_with("planned_arc_"))
                })
                .filter_map(|quest| quest.arc_title.clone())
                .fold(Vec::new(), |mut titles, title| {
                    if titles.len() < 5 && !titles.contains(&title) {
                        titles.push(title);
                    }
                    titles
                }),
        })
    }

    pub(crate) fn parse_plan(raw: &str) -> Result<ArcPlan, String> {
        let object = super::spec::extract_json_object(raw, "quest arc planner")?;
        serde_json::from_str(object).map_err(|error| format!("invalid quest arc plan: {error}"))
    }

    pub(crate) fn generate(&self, designer: &dyn DialogueGenerator) -> Result<ActiveArc, String> {
        self.accept(designer.plan_quest_arc(self)?)
    }

    pub(crate) fn prompt(&self) -> String {
        format!(
            "Plan one complete arc before any of its floors exist. Cite at least one dungeon lore ID; you may also cite other lore or established facts below. Build toward a discovery that reinterprets earlier clues. Continue from settled deeds, but do not repeat a recent arc or undo a completed discovery. Localize prose. Leave exact rooms, routes, and floor numbers to the floor designers. Each beat advances the story with a distinct concrete discovery; the last beat investigates a threshold and reveals a hidden location. Express its final discovery in the revelation. For deliver_parcel, target must exactly match an available surface resident's name; for other types it names the object, site, plant, or quarry. Never expose the finale in the title, objective, or target. Return only JSON:\n\
            {{\"title\":\"...\",\"lore_ids\":[\"existing_id\"],\"beats\":[{{\"quest_type\":\"investigate_site|retrieve_memento|avenge_foe|gather_flora|deliver_parcel\",\"title\":\"...\",\"objective\":\"player-facing task\",\"target\":\"...\",\"discovery\":\"one durable fact established on completion\"}}],\"finale\":{{\"kind\":\"unlock_location\",\"room_title\":\"...\",\"room_description\":\"...\",\"anticipation\":\"one short paragraph before the revelation\",\"revelation\":\"one short paragraph revealing the location and why it matters\"}}}}\n\
            Supply 3–5 beats, ending in investigate_site.\n{}",
            serde_json::to_string(self).expect("arc planning context is serializable")
        )
    }

    fn accept(&self, plan: ArcPlan) -> Result<ActiveArc, String> {
        if !valid_text(&plan.title, 100)
            || self
                .recent_arcs
                .iter()
                .any(|title| title.trim().to_lowercase() == plan.title.trim().to_lowercase())
            || !self.valid_lore(&plan.lore_ids)
            || !(3..=5).contains(&plan.beats.len())
            || plan.beats.last().map(|beat| beat.quest_type) != Some(ArcQuestType::InvestigateSite)
            || plan.beats.iter().any(|beat| {
                !valid_text(&beat.title, 100)
                    || !valid_text(&beat.target, 100)
                    || !valid_text(&beat.objective, 350)
                    || !valid_text(&beat.discovery, 350)
                    || (beat.quest_type == ArcQuestType::DeliverParcel
                        && !self
                            .surface_residents
                            .iter()
                            .any(|resident| resident.name.eq_ignore_ascii_case(beat.target.trim())))
            })
            || !plan.finale.valid()
        {
            return Err("invalid quest arc plan".into());
        }
        Ok(ActiveArc {
            ordinal: self.ordinal,
            plan,
            quest_ids: Vec::new(),
            resolved: false,
        })
    }

    fn valid_lore(&self, ids: &[String]) -> bool {
        (1..=4).contains(&ids.len())
            && self
                .lore
                .iter()
                .any(|lore| lore.kind == CampaignLoreKind::Dungeon && ids.contains(&lore.id))
            && ids.iter().all(|id| {
                self.lore.iter().any(|lore| lore.id == *id)
                    || self.facts.iter().any(|fact| fact.id == *id)
            })
    }
}

impl ArcFinale {
    fn valid(&self) -> bool {
        let Self::UnlockLocation {
            room_title,
            room_description,
            anticipation,
            revelation,
        } = self;
        valid_text(room_title, 100)
            && valid_text(room_description, 500)
            && valid_text(anticipation, 350)
            && valid_text(revelation, 500)
    }
}

fn valid_text(text: &str, max: usize) -> bool {
    (1..=max).contains(&text.trim().chars().count())
}

impl ActiveArc {
    fn id(&self) -> String {
        format!("planned_arc_{}", self.ordinal)
    }

    pub(crate) fn ready_beat(&self, quests: &[GeneratedQuest]) -> Option<&ArcBeat> {
        if self.resolved
            || self.quest_ids.last().is_some_and(|id| {
                !quests
                    .iter()
                    .any(|quest| quest.id == *id && quest.status == QuestStatus::Completed)
            })
        {
            return None;
        }
        self.plan.beats.get(self.quest_ids.len())
    }
}

pub(crate) fn place_beat(
    state: &mut WorldState,
    content: &ContentPack,
    floor: &mut GeneratedFloor,
    quarry_flavors: &[GeneratedQuarryFlavor],
    unlocked_damage_kinds: &[String],
    draft: Option<GeneratedCommissionSpec>,
) -> Option<String> {
    let arc = state.generated_world.active_arc.as_ref()?;
    let beat = arc.ready_beat(&state.generated_world.quests)?;
    let step = arc.quest_ids.len() + 1;
    let arc_id = arc.id();
    let mut spec = draft.unwrap_or_default();
    spec.archetype = beat.archetype().into();
    spec.title = beat.title.clone();
    spec.story = beat.objective.clone();
    spec.target_label = beat.target.clone();
    spec.discovery_note.clear();
    spec.lore_statement.clear();
    spec.arc_id.clear();
    spec.arc_title.clear();
    spec.follows_quest_id.clear();
    match beat.quest_type {
        ArcQuestType::InvestigateSite => {
            let site = spec.sites.into_iter().next().unwrap_or_default();
            spec.sites = vec![QuestSiteDraft {
                label: beat.target.clone(),
                inspect_text: site.inspect_text,
                clue: if step == arc.plan.beats.len() {
                    beat.objective.clone()
                } else {
                    beat.discovery.clone()
                },
            }];
        }
        ArcQuestType::AvengeFoe => spec.quarry_name = beat.target.clone(),
        ArcQuestType::DeliverParcel => {
            spec.recipient_name = beat.target.clone();
            spec.delivery_note.clear();
            spec.delivery_destination_actor_id = collect_surface_residents(content, state)
                .into_iter()
                .find(|resident| resident.name.eq_ignore_ascii_case(beat.target.trim()))
                .map_or_else(String::new, |resident| resident.actor_id);
        }
        _ => {}
    }
    let id = format!("{arc_id}_beat_{step}");
    let mut quest = super::quests_spec::commission_from_spec_with_id(
        &spec,
        floor.floor_number,
        content,
        &state.generated_world.quests,
        id.clone(),
    )?;
    quest.status = QuestStatus::Active;
    quest.arc_id = Some(arc_id);
    quest.arc_title = Some(arc.plan.title.clone());
    quest.chain_step = Some(step as u32);
    quest.follows_quest_id = arc.quest_ids.last().cloned();
    quest.patron_actor_id = collect_surface_residents(content, state)
        .into_iter()
        .find(|resident| resident.name.eq_ignore_ascii_case(&quest.patron_name))
        .map(|resident| resident.actor_id);
    if super::quests_materialize::candidate_room_indices(floor).is_empty() {
        return None;
    }
    materialize_floor_quests(
        floor,
        std::slice::from_mut(&mut quest),
        content,
        quarry_flavors,
        unlocked_damage_kinds,
    );
    if step == arc.plan.beats.len() {
        attach_finale(floor, &quest, &arc.plan.finale)?;
    }
    state.emit_gameplay_event(GameplayEventKind::QuestAssigned {
        quest_id: id.clone(),
        quest_type: quest_kind_str(&quest),
        automatic: true,
    });
    state.generated_world.quests.push(quest);
    state
        .generated_world
        .active_arc
        .as_mut()?
        .quest_ids
        .push(id.clone());
    Some(id)
}

fn gate_id(quest_id: &str) -> String {
    format!("{quest_id}_passage_open")
}

fn attach_finale(
    floor: &mut GeneratedFloor,
    quest: &GeneratedQuest,
    finale: &ArcFinale,
) -> Option<()> {
    let QuestObjective::InvestigateSite { sites, .. } = &quest.objective else {
        return None;
    };
    let site = sites.last()?;
    let threshold = floor
        .rooms
        .iter_mut()
        .find(|room| room.features.iter().any(|feature| feature.id == site.id))?;
    let ArcFinale::UnlockLocation {
        room_title,
        room_description,
        ..
    } = finale;
    let room_id = format!("{}_chamber", quest.id);
    threshold.exits.push(RoomExitDefinition {
        room_id: room_id.clone(),
        label: room_title.clone(),
        aliases: Vec::new(),
        menu_label: None,
        when: vec![Condition::StoryVar(gate_id(&quest.id))],
    });
    let room = RoomDefinition {
        id: room_id,
        title: room_title.clone(),
        summary: room_description.clone(),
        inspect_text: room_description.clone(),
        safe: true,
        floor: threshold.floor.clone(),
        exits: vec![RoomExitDefinition {
            room_id: threshold.id.clone(),
            label: threshold.title.clone(),
            aliases: vec!["back".into()],
            menu_label: None,
            when: Vec::new(),
        }],
        ..Default::default()
    };
    floor.rooms.push(room);
    Some(())
}

pub(super) fn complete_beat(
    state: &mut WorldState,
    quest: &GeneratedQuest,
    lines: Option<&mut NarrativeLines>,
) -> bool {
    let Some(arc) = state.generated_world.active_arc.as_mut() else {
        return false;
    };
    if arc.resolved || arc.quest_ids.last() != Some(&quest.id) {
        return false;
    }
    let step = arc.quest_ids.len();
    let beat = &arc.plan.beats[step - 1];
    let finished = step == arc.plan.beats.len();
    state.generated_world.chronicle.record_fact(
        quest.target_floor,
        WorldFactUpdate {
            id: format!("{}_discovery", quest.id),
            topics: vec![arc.plan.title.clone(), beat.target.clone()],
            kind: WorldFactKind::History,
            statement: beat.discovery.clone(),
            visibility: WorldFactVisibility::Public,
        },
    );
    if finished {
        let ArcFinale::UnlockLocation {
            room_title,
            anticipation,
            revelation,
            ..
        } = &arc.plan.finale;
        arc.resolved = true;
        state.story_vars.set_unchecked(&gate_id(&quest.id), "true");
        if let Some(lines) = lines {
            lines.narration(anticipation.clone());
            lines.heading(room_title);
            lines.narration(revelation.clone());
            state.pending_paced_reveal = true;
        }
    } else if beat.quest_type != ArcQuestType::InvestigateSite
        && let Some(lines) = lines
    {
        lines.0.push(NarrativeLine::note(
            Some(beat.title.clone()),
            beat.discovery.clone(),
        ));
    }
    true
}
