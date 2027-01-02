import type { Page } from './admin'
import { reqAuth } from './client'

export interface InspectorOverview {
  play: { username: string; pack_id: string; locale: string; last_saved_at: number; bookmark_label: string | null }
  campaign_applicable: boolean
  can_inspect: boolean
}

export const inspectionSections = ['transcript', 'quests', 'campaign', 'world', 'memory'] as const
export type InspectionSection = typeof inspectionSections[number]

export interface TranscriptLine {
  turn_number: number
  role: string
  text: string
  speaker: string | null
  target: string | null
}

export interface CompletedQuest {
  id: string
  title: string
  arc_title: string | null
  chain_step: number | null
  recorded_outcome: string | null
  authored_note: string | null
  follows_quest_id: string | null
}

export interface StoryArcSnapshot {
  id: string
  title: string
  premise: string
  stage: string
  tension: string
  involved_actors: string[]
  clues: string[]
  resolution: string | null
  quests: {
    id: string
    title: string
    status: 'posted' | 'active' | 'completed' | 'failed'
    floor: number
    chain_step: number | null
    finale_location: string | null
  }[]
}

export interface CampaignCharter {
  title: string
  opening: string
  lore: { id: string; kind: string; statement: string; topics: string[]; visibility: string }[]
  cast: { id: string; name: string; role: string; goal: string; connection: string }[]
  arcs: { id: string; title: string; premise: string }[]
}

export interface ActorSnapshot {
  id: string
  name: string | null
  room_id: string | null
  status: 'onstage' | 'offstage' | 'defeated' | 'unknown'
  party_id: string | null
  is_player: boolean
  stance: 'neutral' | 'hostile' | 'allied'
  stats: Record<string, number>
  inventory: [string, number][]
  equipment: Record<string, string>
}

export interface WorldSnapshot {
  room_id: string
  room_title: string | null
  phase: 'active' | 'act_ended' | 'game_ended'
  turn: number
  day: number
  time: string
  actors: ActorSnapshot[]
  content_available: boolean
  feature_states: Record<string, string>
  explored_floors: { number: number; title: string }[]
}

export interface MemorySnapshot {
  conversations: Record<string, {
    summary: string | null
    lines: {
      turn_number: number
      speaker_name: string
      kind: 'speech' | 'action'
      target_label: string | null
      text: string
    }[]
  }>
  personal_memories: Record<string, string[]>
  rumors: string[]
  facts: {
    id: string
    statement: string
    kind: string
    visibility: 'public' | 'gm_only'
    topics: string[]
    introduced_on_floor: number
  }[]
  deeds: string[]
}

export type InspectionData =
  | Page<TranscriptLine>
  | { kind: 'unavailable' }
  | { kind: 'quests'; rows: CompletedQuest[]; story_arcs: StoryArcSnapshot[]; authored_available: boolean }
  | { kind: 'campaign'; charter: CampaignCharter | null }
  | { kind: 'world'; snapshot: WorldSnapshot }
  | { kind: 'memory'; snapshot: MemorySnapshot }

export type InspectionSource = 'plays' | 'bookmarks'

function snapshotPath(owner: string, source: InspectionSource, id: string) {
  return `/admin/users/${encodeURIComponent(owner)}/${source}/${encodeURIComponent(id)}`
}

export function inspectionOverview(token: string, owner: string, source: InspectionSource, id: string, signal: AbortSignal) {
  return reqAuth<InspectorOverview>(snapshotPath(owner, source, id), token, { signal })
}

export function inspectSection(
  token: string, owner: string, source: InspectionSource, id: string, section: InspectionSection, offset: number, signal: AbortSignal,
) {
  return reqAuth<InspectionData>(`${snapshotPath(owner, source, id)}/${section}?offset=${offset}`, token, { signal })
}
