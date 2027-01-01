use std::collections::{BTreeMap, BTreeSet};

use cinder_core::{
    content::{loader, types::ContentPack},
    engine::{
        campaign::CampaignCharter,
        dungeon::{WorldFact, quests::QuestStatus},
        opportunities::Opportunity,
        runtime::CinderRuntime,
        state::{ActorStance, ConversationMemoryLine, GamePhase, WorldState},
    },
};
use serde::Serialize;
use sqlx::FromRow;

use super::super::{PAGE_SIZE, Page};
use super::Section;

#[derive(FromRow)]
pub(super) struct SavedState {
    pack_id: String,
    locale: String,
    state: String,
}

#[derive(Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub(super) enum SavedSection {
    Unavailable,
    Campaign {
        charter: Option<CampaignCharter>,
    },
    Quests {
        rows: Vec<CompletedQuest>,
        authored_available: bool,
    },
    World {
        snapshot: Box<WorldSnapshot>,
    },
    Memory {
        snapshot: Box<MemorySnapshot>,
    },
    Opportunities {
        snapshot: OpportunitySnapshot,
    },
}

impl SavedState {
    pub(super) fn project(self, section: Section, offset: u32) -> SavedSection {
        let Ok(state) = serde_json::from_str::<WorldState>(&self.state) else {
            return SavedSection::Unavailable;
        };
        if matches!(section, Section::Campaign) {
            return SavedSection::Campaign {
                charter: state.generated_world.campaign,
            };
        }
        if matches!(section, Section::Memory) {
            return SavedSection::Memory {
                snapshot: Box::new(MemorySnapshot::from(state)),
            };
        }
        if matches!(section, Section::Opportunities) {
            return SavedSection::Opportunities {
                snapshot: OpportunitySnapshot::new(&state, offset),
            };
        }
        let content = self.load_content(&state);
        match section {
            Section::Quests => SavedSection::Quests {
                rows: completed_quests(&state, content.as_ref()),
                authored_available: content.is_some(),
            },
            Section::World => SavedSection::World {
                snapshot: Box::new(WorldSnapshot::new(&state, content.as_ref())),
            },
            _ => unreachable!("transcript is stored separately"),
        }
    }
}

#[derive(Serialize)]
pub(super) struct OpportunitySnapshot {
    presented: usize,
    selected: usize,
    resolved: usize,
    skill_usage: Vec<SkillUsage>,
    page: Page<Opportunity>,
}

#[derive(Serialize)]
struct SkillUsage {
    id: String,
    label: String,
    uses: u32,
}

impl OpportunitySnapshot {
    fn new(state: &WorldState, offset: u32) -> Self {
        let mut records: Vec<_> = state.opportunities.records().collect();
        let presented = records
            .iter()
            .filter(|row| row.presented_turn.is_some())
            .count();
        let selected = records.iter().filter(|row| row.selection.is_some()).count();
        let resolved = records.iter().filter(|row| row.outcome.is_some()).count();
        records.sort_by_cached_key(|row| {
            let latest = row
                .presented_turn
                .max(row.selection.as_ref().map(|selection| selection.turn))
                .max(row.outcome.as_ref().map(|outcome| outcome.turn));
            (
                std::cmp::Reverse(latest),
                row.source.as_str(),
                row.id.as_str(),
            )
        });
        let rows = records
            .into_iter()
            .skip(offset as usize)
            .take(PAGE_SIZE as usize + 1)
            .cloned()
            .collect();
        let mut skill_usage: Vec<_> = state
            .skill_usage
            .records()
            .map(|(id, usage)| SkillUsage {
                id: id.into(),
                label: usage.label.clone(),
                uses: usage.uses,
            })
            .collect();
        skill_usage.sort_unstable_by(|a, b| b.uses.cmp(&a.uses).then_with(|| a.id.cmp(&b.id)));
        Self {
            presented,
            selected,
            resolved,
            skill_usage,
            page: Page::new(rows),
        }
    }
}

impl SavedState {
    fn load_content(&self, state: &WorldState) -> Option<ContentPack> {
        if !loader::available_packs().contains(&self.pack_id) {
            return None;
        }
        let mut content = loader::load_named_pack(&self.pack_id, Some(&self.locale)).ok()?;
        state.generated_world.apply_to(&mut content);
        Some(content)
    }
}

#[derive(Serialize)]
pub(super) struct MemorySnapshot {
    conversations: BTreeMap<String, ConversationSnapshot>,
    personal_memories: BTreeMap<String, Vec<String>>,
    rumors: Vec<String>,
    facts: Vec<WorldFact>,
    deeds: Vec<String>,
}

#[derive(Default, Serialize)]
struct ConversationSnapshot {
    summary: Option<String>,
    lines: Vec<ConversationMemoryLine>,
}

impl From<WorldState> for MemorySnapshot {
    fn from(state: WorldState) -> Self {
        let mut conversations: BTreeMap<_, _> = state
            .conversation_memory
            .into_iter()
            .map(|(pair, lines)| {
                (
                    pair,
                    ConversationSnapshot {
                        summary: None,
                        lines,
                    },
                )
            })
            .collect();
        for (pair, summary) in state.conversation_summaries {
            if let Some(summary) = summary.summary {
                conversations.entry(pair).or_default().summary = Some(summary);
            }
        }
        let chronicle = state.generated_world.chronicle;
        Self {
            conversations,
            personal_memories: chronicle.personal_memories,
            rumors: chronicle.rumors,
            facts: chronicle.facts,
            deeds: chronicle.player_ledger,
        }
    }
}

#[derive(Serialize)]
pub(super) struct CompletedQuest {
    id: String,
    title: String,
    recorded_outcome: Option<String>,
    authored_note: Option<String>,
    follows_quest_id: Option<String>,
}

fn completed_quests(state: &WorldState, content: Option<&ContentPack>) -> Vec<CompletedQuest> {
    let commissions = &state.generated_world.quests;
    let mut rows: Vec<_> = commissions
        .iter()
        .filter(|quest| quest.status == QuestStatus::Completed)
        .map(|quest| CompletedQuest {
            id: quest.id.clone(),
            title: quest.title.clone(),
            recorded_outcome: quest
                .lore
                .as_ref()
                .map(|lore| lore.statement.clone())
                .filter(|outcome| !outcome.trim().is_empty()),
            authored_note: None,
            follows_quest_id: quest.follows_quest_id.clone(),
        })
        .collect();
    if let Some(content) = content {
        rows.extend(
            CinderRuntime::authored_quest_summaries(content, state)
                .into_iter()
                .filter(|quest| quest.status == "completed")
                .map(|quest| CompletedQuest {
                    id: quest.quest_id,
                    title: quest.title,
                    recorded_outcome: None,
                    authored_note: [quest.message, quest.summary]
                        .into_iter()
                        .find(|text| !text.trim().is_empty()),
                    follows_quest_id: None,
                }),
        );
    }
    rows
}

#[derive(Serialize)]
pub(super) struct WorldSnapshot {
    room_id: String,
    room_title: Option<String>,
    phase: GamePhase,
    turn: u32,
    day: u32,
    time: String,
    actors: Vec<ActorSnapshot>,
    content_available: bool,
    feature_states: BTreeMap<String, String>,
    explored_floors: Vec<Floor>,
}

#[derive(Serialize)]
struct Floor {
    number: u32,
    title: String,
}

impl WorldSnapshot {
    fn new(state: &WorldState, content: Option<&ContentPack>) -> Self {
        let actors = actor_ids(state, content)
            .into_iter()
            .map(|id| ActorSnapshot::new(state, content, id))
            .collect();
        Self {
            room_id: state.current_room_id.clone(),
            room_title: content
                .and_then(|pack| pack.room(&state.current_room_id))
                .map(|room| room.title.clone()),
            phase: state.phase.clone(),
            turn: state.clock.turn_number,
            day: state.current_day_number(),
            time: state.current_time_label(),
            actors,
            content_available: content.is_some(),
            feature_states: state.feature_states.clone(),
            explored_floors: state
                .generated_world
                .floors
                .iter()
                .map(|(&number, floor)| Floor {
                    number,
                    title: floor.title.clone(),
                })
                .collect(),
        }
    }
}

fn actor_ids<'a>(state: &'a WorldState, content: Option<&'a ContentPack>) -> BTreeSet<&'a str> {
    [state.player_actor_id.as_str()]
        .into_iter()
        .chain(
            content
                .into_iter()
                .flat_map(|pack| pack.actors.iter().map(|actor| actor.id.as_str())),
        )
        .chain(state.actors.spawned_actors.keys().map(String::as_str))
        .chain(state.actors.actor_room_overrides.keys().map(String::as_str))
        .chain(
            state
                .parties
                .values()
                .flat_map(|party| party.members.iter().map(String::as_str)),
        )
        .collect()
}

#[derive(Serialize)]
#[serde(rename_all = "snake_case")]
enum ActorStatus {
    Onstage,
    Offstage,
    Defeated,
    Unknown,
}

#[derive(Serialize)]
struct ActorSnapshot {
    id: String,
    name: Option<String>,
    room_id: Option<String>,
    status: ActorStatus,
    party_id: Option<String>,
    is_player: bool,
    stance: ActorStance,
    stats: BTreeMap<String, i32>,
    inventory: Vec<(String, u32)>,
    equipment: BTreeMap<String, String>,
}

impl ActorSnapshot {
    fn new(state: &WorldState, content: Option<&ContentPack>, id: &str) -> Self {
        let spawned = state.actors.spawned_actors.get(id);
        let name = content
            .and_then(|pack| state.actor_display_name(pack, id))
            .or_else(|| {
                state
                    .actors
                    .actor_name_overrides
                    .get(id)
                    .map(String::as_str)
            })
            .or_else(|| spawned.map(|actor| actor.name.as_str()));
        let is_player = state.is_player_actor(id);
        let room = if is_player {
            Some(state.current_room_id.as_str())
        } else {
            content
                .map(|pack| state.actor_current_room_id(pack, id))
                .or_else(|| {
                    state
                        .actors
                        .actor_room_overrides
                        .get(id)
                        .map(String::as_str)
                })
                .or_else(|| spawned.map(|actor| actor.room_id.as_str()))
        };
        let status = match content {
            Some(pack) if state.actor_is_defeated(id, &pack.settings.combat.health_stat_id) => {
                ActorStatus::Defeated
            }
            Some(pack) if state.actor_is_offstage(pack, id) => ActorStatus::Offstage,
            _ if room.is_some_and(|room| !room.is_empty()) => ActorStatus::Onstage,
            _ => ActorStatus::Unknown,
        };
        let inventory = if is_player {
            let mut items: Vec<_> = state
                .inventory
                .player_inventory
                .iter()
                .map(|(item, &count)| (item.clone(), count))
                .collect();
            items.sort_unstable();
            items
        } else {
            state.actor_inventory(id)
        };
        let party = if is_player {
            state.player_party()
        } else {
            state.party_of_actor(id)
        };
        Self {
            id: id.into(),
            name: name.map(str::to_owned),
            room_id: room.filter(|room| !room.is_empty()).map(str::to_owned),
            status,
            party_id: party.map(|party| party.id.clone()),
            is_player,
            stance: state.stance(id),
            stats: state.actor_stats_snapshot(id),
            inventory,
            equipment: state.actor_equipment(id).clone(),
        }
    }
}
