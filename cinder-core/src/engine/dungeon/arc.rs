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
mod draft;
mod finale;
mod inspection;
mod story;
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
    #[serde(default, skip_serializing_if = "Option::is_none")]
    story: Option<story::StoryOutline>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ArcBeat {
    quest_type: ArcQuestType,
    title: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    briefing: Option<String>,
    objective: String,
    target: String,
    discovery: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    delivery_recipient_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    warning: Option<warning::Warning>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    rescue: Option<super::quests::RescuedDelver>,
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
        let context = self.briefing.as_deref().unwrap_or(&self.objective);
        if !self.uses_storyteller_slot() {
            return format!(
                "Planned rescue: the engine places the body of {} in a room on this floor. Context: {}. Do not create this NPC, their body, or another commission about them.",
                self.target, context,
            );
        }
        format!(
            "Planned commission (first slot): {}. Objective: {}. Target: {}. Context: {context}. Fit it to the floor without changing the objective, revealing the discovery early, or linking other commissions to it.",
            self.archetype(),
            self.objective,
            self.target,
        )
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
enum ArcFinale {
    Aftermath {
        scene: String,
    },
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
    rescue_profiles: Vec<String>,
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
        let rescue_profiles = quests_rescue::profile_ids(content);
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
            can_revive_delvers: !rescue_profiles.is_empty()
                && quests_rescue::can_plan(content, state),
            rescue_profiles,
            history,
        }
    }

    pub(crate) fn parse_plan(raw: &str) -> Result<ArcPlan, String> {
        let object = super::spec::extract_json_object(raw, "quest arc planner")
            .map_err(|problem| format!("invalid quest arc JSON: {problem}"))?;
        let mut json = serde_json::Deserializer::from_str(object);
        let draft: PlannerDraft = serde_path_to_error::deserialize(&mut json).map_err(|error| {
            let path = error.path().to_string();
            let detail: String = error.inner().to_string().chars().take(240).collect();
            format!("invalid quest arc JSON at {path}: {detail}")
        })?;
        json.end()
            .map_err(|error| format!("invalid quest arc JSON: {error}"))?;
        Ok(draft.into_plan())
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
}

#[derive(Deserialize)]
struct PlannerDraft {
    title: String,
    central_question: String,
    lore_ids: Vec<String>,
    beats: Vec<draft::BeatDraft>,
    story: story::StoryOutline,
    finale: PlannerFinale,
}

#[derive(Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
enum PlannerFinale {
    Aftermath {
        scene: String,
    },
    UnlockLocation {
        threshold: ThresholdDraft,
        room_title: String,
        room_description: String,
        anticipation: String,
        revelation: String,
        artifact: finale::ArtifactDraft,
    },
}

#[derive(Deserialize)]
struct ThresholdDraft {
    title: String,
    site_label: String,
    briefing: String,
    objective: String,
    discovery: String,
}

impl PlannerDraft {
    fn into_plan(self) -> ArcPlan {
        let mut beats: Vec<_> = self.beats.into_iter().map(ArcBeat::from).collect();
        let finale = match self.finale {
            PlannerFinale::Aftermath { scene } => ArcFinale::Aftermath { scene },
            PlannerFinale::UnlockLocation {
                threshold,
                room_title,
                room_description,
                anticipation,
                revelation,
                artifact,
            } => {
                beats.push(ArcBeat {
                    quest_type: ArcQuestType::InvestigateSite,
                    title: threshold.title,
                    target: threshold.site_label,
                    briefing: Some(threshold.briefing),
                    objective: threshold.objective,
                    discovery: threshold.discovery,
                    delivery_recipient_id: None,
                    warning: None,
                    rescue: None,
                });
                ArcFinale::UnlockLocation {
                    room_title,
                    room_description,
                    anticipation,
                    revelation,
                    artifact: Some(artifact.into()),
                }
            }
        };
        ArcPlan {
            title: self.title,
            central_question: self.central_question,
            lore_ids: self.lore_ids,
            beats,
            finale,
            story: Some(self.story),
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
) -> Option<NarrativeLine> {
    let arc = state.generated_world.active_arc.as_ref()?;
    let beat = arc.ready_beat(&state.generated_world.quests)?;
    let step = arc.quest_ids.len() + 1;
    let arc_id = arc.id();
    let mut spec = draft
        .filter(|_| beat.uses_storyteller_slot())
        .unwrap_or_default();
    spec.archetype = beat.archetype().into();
    spec.title = beat.title.clone();
    spec.story = beat
        .briefing
        .clone()
        .unwrap_or_else(|| beat.objective.clone());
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
        quests_rescue::commission(
            &spec,
            floor.floor_number,
            content,
            id.clone(),
            beat.rescue.clone().map(Box::new),
        )?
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
    let briefing = beat.briefing.as_ref().map(|text| {
        NarrativeLine::note(
            Some(beat.title.clone()),
            format!("{text}\n\n{}", beat.objective),
        )
    });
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
    briefing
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
        finale::play(state, content, quest, lines);
    } else if beat.quest_type != ArcQuestType::InvestigateSite
        && let Some(lines) = lines
    {
        lines.0.push(finale::discovery_note(beat));
    }
    true
}
