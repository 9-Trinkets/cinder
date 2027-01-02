use super::chronicle_facts::{WorldFact, WorldFactKind, WorldFactUpdate, WorldFactVisibility};
use super::quest_storyteller::{SurfaceResidentBrief, collect_surface_residents};
use super::quests::{
    GeneratedCommissionSpec, GeneratedQuarryFlavor, GeneratedQuest, QuestObjective, QuestSiteDraft,
    QuestStatus, materialize_floor_quests, quest_kind_str,
};
use super::quests_rescue;
use super::types::GeneratedFloor;
use crate::content::types::ContentPack;
use crate::engine::campaign::{CampaignCharacter, CampaignCharter, CampaignLore};
use crate::engine::dialogue::DialogueGenerator;
use crate::engine::gameplay_events::GameplayEventKind;
use crate::engine::generation::structured::{self, DraftError, GenerationError, ProviderRetry};
use crate::engine::narrative::{NarrativeLine, NarrativeLines};
use crate::engine::state::WorldState;
use serde::{Deserialize, Serialize};

mod continuity;
mod finale;
mod inspection;
#[cfg(test)]
mod tests;
mod validation;
mod warning;
pub use inspection::PlannedArcSnapshot;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ArcPlan {
    title: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    central_question: String,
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
    #[serde(default, skip_serializing_if = "Option::is_none")]
    delivery_recipient_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    warning: Option<warning::Warning>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
enum ArcQuestType {
    InvestigateSite,
    RetrieveMemento,
    AvengeFoe,
    GatherFlora,
    DeliverParcel,
    ReviveDelver,
}

impl ArcBeat {
    pub(super) fn archetype(&self) -> &'static str {
        match self.quest_type {
            ArcQuestType::InvestigateSite => "investigate_site",
            ArcQuestType::RetrieveMemento => "retrieve_memento",
            ArcQuestType::AvengeFoe => "avenge_foe",
            ArcQuestType::GatherFlora => "gather_flora",
            ArcQuestType::DeliverParcel => "deliver_parcel",
            ArcQuestType::ReviveDelver => "revive_delver",
        }
    }

    pub(super) fn uses_storyteller_slot(&self) -> bool {
        self.quest_type != ArcQuestType::ReviveDelver
    }

    pub(super) fn floor_brief(&self) -> String {
        if let Some(brief) = self.warning_brief() {
            return brief;
        }
        if !self.uses_storyteller_slot() {
            return format!(
                "Planned rescue: the engine places the body of {} in a room on this floor. Context: {}. Do not create this NPC, their body, or another commission about them.",
                self.target, self.objective,
            );
        }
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
        #[serde(default, skip_serializing_if = "Option::is_none")]
        artifact: Option<super::item_blueprints::GeneratedItemBlueprint>,
    },
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ActiveArc {
    ordinal: u32,
    plan: ArcPlan,
    quest_ids: Vec<String>,
    resolved: bool,
    #[serde(default, skip_serializing_if = "continuity::ArcHistory::is_empty")]
    history: continuity::ArcHistory,
}

#[derive(Clone, Serialize)]
pub struct ArcPlanningRequest {
    pub locale: String,
    pub ordinal: u32,
    pub lore: Vec<CampaignLore>,
    pub cast: Vec<CampaignCharacter>,
    pub surface_residents: Vec<SurfaceResidentBrief>,
    pub facts: Vec<WorldFact>,
    pub recent_deeds: Vec<String>,
    pub recent_arcs: Vec<String>,
    pub available_primary_lore_ids: Vec<String>,
    pub artifact_templates: Vec<super::item_blueprints::GeneratedItemTemplate>,
    pub can_revive_delvers: bool,
    history: continuity::ArcHistory,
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
        let mut request = Self::from_charter(content, state, charter, &world.chronicle.facts);
        request.ordinal = ordinal;
        if let Some(arc) = &world.active_arc {
            request.focus_on_successor(arc);
        }
        request.recent_deeds = world.chronicle.player_ledger.clone();
        request.recent_arcs = world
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
            });
        Some(request)
    }

    pub(crate) fn from_charter(
        content: &ContentPack,
        state: &WorldState,
        charter: &CampaignCharter,
        facts: &[WorldFact],
    ) -> Self {
        let history = continuity::ArcHistory::default();
        Self {
            locale: content.locale.clone(),
            ordinal: 1,
            lore: charter.lore.clone(),
            cast: charter.cast.clone(),
            surface_residents: collect_surface_residents(content, state),
            facts: facts.to_vec(),
            recent_deeds: Vec::new(),
            recent_arcs: Vec::new(),
            available_primary_lore_ids: history.primary_sources(&charter.lore),
            artifact_templates: finale::artifact_templates(content),
            can_revive_delvers: quests_rescue::can_plan(content, state),
            history,
        }
    }

    pub(crate) fn parse_plan(raw: &str) -> Result<ArcPlan, String> {
        let object = super::spec::extract_json_object(raw, "quest arc planner")
            .map_err(|_| "invalid quest arc JSON: expected an object".to_string())?;
        serde_json::from_str::<PlannerDraft>(object).map(PlannerDraft::into_plan).map_err(|error| {
            format!(
                "invalid quest arc JSON at line {}, column {}; check the schema and enum values",
                error.line(),
                error.column()
            )
        })
    }

    pub(crate) fn generate(
        &self,
        designer: &dyn DialogueGenerator,
    ) -> Result<ActiveArc, GenerationError> {
        structured::generate(
            1,
            ProviderRetry::Never,
            |feedback| designer.plan_quest_arc(self, feedback),
            |draft| self.accept(draft).map_err(DraftError::Validation),
        )
    }

    pub(crate) fn prompt(&self) -> String {
        let rescue_type = if self.can_revive_delvers {
            "|revive_delver"
        } else {
            ""
        };
        format!(
            "Plan one complete arc before any of its floors exist. Put exactly one ID from available_primary_lore_ids first in lore_ids and build the central question, beats, and finale around it. Other citations only provide context. If that source is a recent resolution's discovery, treat it as settled and ask what new consequence, danger, or opportunity it created. Never retell a resolved mystery, location, or discovery in new words; make the new question and its answer materially different. Build toward a discovery that reinterprets earlier clues. Localize prose. Leave exact rooms, routes, and floor numbers to the floor designers. Supply 2–4 beats before the finale, each with a distinct concrete discovery. The finale has its own threshold quest; the engine assigns its type. Express its discovery in the revelation. The target names the object, site, plant, quarry, or person. For deliver_parcel, it must exactly match an available surface resident's name. Never expose the finale in the title, objective, or target. Return only JSON:\n\
            The hidden chamber contains one claimable artifact that matters to the mystery. Use a template from artifact_templates; the engine sets all mechanics. Mention the artifact by its exact name in an earlier beat's discovery, without giving away where it is. On entering the chamber, explain its significance without saying the player already took it.\n\
            If revive_delver is available, use it when rescuing someone is central to a beat. Use at most one, before the threshold. Give the fallen delver a new name, not one from the cast or surface residents. The task is to recover their body and have them revived at a surface altar. Their survival is the immediate payoff; let what they learned point to a concrete lead deeper. Do not promise recruitment or reveal what they know before revival.\n\
            Carry the Warning uses deliver_parcel: a dungeon witness sends a written warning about a specific danger to a surface resident who can use it. Set target to that resident. For this pattern include \"warning\": {{\"label\":\"physical dispatch name, up to 100 characters\",\"message\":\"the warning itself, up to 350 characters\"}}. Omit warning for other beats. Leave the sender to the floor designer. The discovery is what the recipient confirms or points the player toward after handoff; do not claim the delivery already changed events or saved anyone.\n\
            {{\"title\":\"...\",\"central_question\":\"the new mystery this arc resolves\",\"lore_ids\":[\"primary_id\"],\"beats\":[{{\"quest_type\":\"investigate_site|retrieve_memento|avenge_foe|gather_flora|deliver_parcel{rescue_type}\",\"title\":\"...\",\"objective\":\"player-facing task\",\"target\":\"...\",\"discovery\":\"one durable fact established on completion\"}}],\"finale\":{{\"threshold\":{{\"title\":\"...\",\"objective\":\"study the threshold\",\"target\":\"...\",\"discovery\":\"the final discovery\"}},\"room_title\":\"...\",\"room_description\":\"describe the chamber from inside without listing loose items\",\"anticipation\":\"what the player experiences at the threshold before the passage opens; do not describe entering\",\"revelation\":\"a short paragraph revealing why the chamber and artifact matter, shown on first entry\",\"artifact\":{{\"name\":\"...\",\"description\":\"...\",\"template\":\"one listed artifact template\"}}}}}}\n\
            Copy IDs verbatim. Use 1–4 unique lore IDs total. Titles, targets, room_title, and artifact.name: 100 characters max. Central_question, objective, discovery, anticipation, and artifact.description: 350 max. Room_description and revelation: 500 max. All must be nonblank.\n{}",
            serde_json::to_string(self).expect("arc planning context is serializable")
        )
    }
}

#[derive(Deserialize)]
struct PlannerDraft {
    title: String,
    central_question: String,
    lore_ids: Vec<String>,
    beats: Vec<ArcBeat>,
    finale: PlannerFinale,
}

#[derive(Deserialize)]
struct PlannerFinale {
    threshold: ThresholdDraft,
    room_title: String,
    room_description: String,
    anticipation: String,
    revelation: String,
    artifact: finale::ArtifactDraft,
}

#[derive(Deserialize)]
struct ThresholdDraft {
    title: String,
    target: String,
    objective: String,
    discovery: String,
}

impl PlannerDraft {
    fn into_plan(self) -> ArcPlan {
        let mut beats = self.beats;
        let ThresholdDraft {
            title,
            target,
            objective,
            discovery,
        } = self.finale.threshold;
        beats.push(ArcBeat {
            quest_type: ArcQuestType::InvestigateSite,
            title,
            target,
            objective,
            discovery,
            delivery_recipient_id: None,
            warning: None,
        });
        ArcPlan {
            title: self.title,
            central_question: self.central_question,
            lore_ids: self.lore_ids,
            beats,
            finale: ArcFinale::UnlockLocation {
                room_title: self.finale.room_title,
                room_description: self.finale.room_description,
                anticipation: self.finale.anticipation,
                revelation: self.finale.revelation,
                artifact: Some(self.finale.artifact.into()),
            },
        }
    }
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
    let mut spec = draft
        .filter(|_| beat.uses_storyteller_slot())
        .unwrap_or_default();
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
            beat.apply_delivery_route(&mut spec, &collect_surface_residents(content, state));
        }
        _ => {}
    }
    let id = format!("{arc_id}_beat_{step}");
    let mut quest = if beat.quest_type == ArcQuestType::ReviveDelver {
        quests_rescue::commission(&spec, floor.floor_number, content, id.clone())?
    } else {
        super::quests_spec::commission_from_spec_with_id(
            &spec,
            floor.floor_number,
            content,
            &state.generated_world.quests,
            id.clone(),
        )?
    };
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
        finale::attach(floor, &quest, &arc.plan.finale, content)?;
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

fn chamber_id(quest_id: &str) -> String {
    format!("{quest_id}_chamber")
}

pub(super) fn complete_beat(
    state: &mut WorldState,
    content: &ContentPack,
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
        state
            .generated_world
            .pending_arc_arrivals
            .insert(chamber_id(&quest.id), revelation.clone());
        if let Some(lines) = lines {
            lines
                .0
                .push(NarrativeLine::note(None, anticipation.clone()));
            let passage = content
                .render_message("quest.arc_passage_opened", &[("room_title", room_title)])
                .unwrap_or_else(|| format!("A passage opens to {room_title}."));
            lines.narration(passage);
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
