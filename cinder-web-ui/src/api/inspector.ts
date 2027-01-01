import type { Page } from './admin'
import { reqAuth } from './client'

export interface InspectorOverview {
  play: { username: string; pack_id: string; locale: string; last_saved_at: number }
  campaign_applicable: boolean
  can_inspect: boolean
}

export const inspectionSections = ['transcript', 'quests', 'campaign', 'world'] as const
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
  recorded_outcome: string | null
  authored_note: string | null
  follows_quest_id: string | null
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

export type InspectionData =
  | Page<TranscriptLine>
  | { kind: 'unavailable' }
  | { kind: 'quests'; rows: CompletedQuest[]; authored_available: boolean }
  | { kind: 'campaign'; charter: CampaignCharter | null }
  | { kind: 'world'; snapshot: WorldSnapshot }

function playPath(owner: string, play: string) {
  return `/admin/users/${encodeURIComponent(owner)}/plays/${encodeURIComponent(play)}`
}

export function inspectionOverview(token: string, owner: string, play: string, signal: AbortSignal) {
  return reqAuth<InspectorOverview>(playPath(owner, play), token, { signal })
}

export function inspectSection(
  token: string, owner: string, play: string, section: InspectionSection, offset: number, signal: AbortSignal,
) {
  return reqAuth<InspectionData>(`${playPath(owner, play)}/${section}?offset=${offset}`, token, { signal })
}
