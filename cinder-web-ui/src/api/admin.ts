import { reqAuth } from './client'

interface AccountSummary {
  id: string
  username: string
  created_at: number
}

export interface DirectoryUser {
  user: AccountSummary
  play_count: number
  last_activity_at: number | null
}

export interface PlaySummary {
  id: string
  pack_id: string
  started_at: number
  last_activity_at: number
  status: 'active' | 'act_ended' | 'game_ended' | 'unknown'
}

export interface Page<T> {
  rows: T[]
  has_more: boolean
}

export function directory(token: string, q: string, pack: string, offset: number, signal: AbortSignal) {
  const params = new URLSearchParams({ q, pack, offset: String(offset) })
  return reqAuth<Page<DirectoryUser>>(`/admin/users?${params}`, token, { signal })
}

export function userPlays(token: string, id: string, offset: number, signal: AbortSignal) {
  return reqAuth<{ user: AccountSummary; plays: Page<PlaySummary> }>(
    `/admin/users/${encodeURIComponent(id)}?offset=${offset}`, token, { signal },
  )
}

export function playedPacks(token: string, signal: AbortSignal) {
  return reqAuth<string[]>('/admin/packs', token, { signal })
}
