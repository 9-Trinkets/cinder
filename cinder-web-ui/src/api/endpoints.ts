import { req, reqAuth } from './client'
import type {
  CommandResponse,
  LocaleItem,
  NarrativeLine,
  ThemeDefinition,
  UiSnapshot,
} from './snapshotTypes'

export interface AuthResponse {
  token: string
  player_id: string
}

export function signup(username: string, password: string) {
  return req<AuthResponse>('/auth/signup', {
    method: 'POST',
    body: JSON.stringify({ username, password }),
  })
}

export function login(username: string, password: string) {
  return req<AuthResponse>('/auth/login', {
    method: 'POST',
    body: JSON.stringify({ username, password }),
  })
}

export interface PlayInfo {
  play_id: string
  pack_id: string
  created_at: string
  updated_at: string
  title: string
  intro_text: string
  intro_lines?: NarrativeLine[]
  intro_paced?: boolean
  day_number: number
  current_room_name: string
}

export function createPlay(token: string, packId: string, locale?: string | null, operationId?: string) {
  return reqAuth<PlayInfo>('/games', token, {
    method: 'POST',
    body: JSON.stringify({ pack_id: packId, locale: locale ?? undefined, operation_id: operationId }),
  })
}

export function listPlays(token: string, locale?: string | null) {
  const query = locale ? `?locale=${encodeURIComponent(locale)}` : ''
  return reqAuth<PlayInfo[]>(`/games${query}`, token)
}

export function runCommand(token: string, playId: string, input: string, display?: string) {
  return reqAuth<CommandResponse>(`/games/${playId}/command`, token, {
    method: 'POST',
    body: JSON.stringify({ input, display }),
  })
}

export function generateFloor(token: string, playId: string, operationId: string) {
  return reqAuth<CommandResponse>(`/games/${playId}/generate-floor?operation_id=${encodeURIComponent(operationId)}`, token, {
    method: 'POST',
  })
}

export function recordOpportunityPresentation(token: string, playId: string, surface: string, ids: string[], context?: { panel: string; turn: number }, signal?: AbortSignal) {
  return reqAuth<null>(`/games/${encodeURIComponent(playId)}/opportunities/presentation`, token, {
    method: 'POST',
    body: JSON.stringify({ surface, ids, ...context }),
    signal,
    redirectOnUnauthorized: false,
  })
}

export function cancelTransition(token: string, playId: string) {
  return reqAuth<CommandResponse>(`/games/${playId}/cancel-transition`, token, {
    method: 'POST',
  })
}

export function fetchPlayUi(token: string, playId: string) {
  return reqAuth<UiSnapshot>(`/games/${playId}/ui`, token)
}

export function setLocale(token: string, playId: string, locale: string) {
  return reqAuth<CommandResponse>(`/games/${playId}/locale`, token, {
    method: 'POST',
    body: JSON.stringify({ locale }),
  })
}

export function fetchTranscript(token: string, playId: string) {
  return reqAuth<NarrativeLine[]>(`/games/${playId}/transcript`, token)
}

export function deletePlay(token: string, playId: string) {
  return reqAuth<void>(`/games/${playId}`, token, {
    method: 'DELETE',
  })
}

export interface PackInfo {
  id: string
  title: string
  tagline: string
  description: string
  theme: ThemeDefinition
  tags?: string[]
  generates_campaign?: boolean
  default_language: string
  locale_options: LocaleItem[]
}

export function listPacks(token: string, locale?: string | null) {
  const query = locale ? `?locale=${encodeURIComponent(locale)}` : ''
  return reqAuth<PackInfo[]>(`/packs${query}`, token)
}

export interface PlayerProfile {
  player_id: string
  username: string
  is_admin: boolean
  preferred_locale: string | null
  locale_options: LocaleItem[]
}

export function getMe(token: string, signal?: AbortSignal) {
  return reqAuth<PlayerProfile>('/me', token, { signal, cache: 'no-store' })
}

export function updateMe(token: string, preferredLocale: string | null) {
  return reqAuth<PlayerProfile>('/me', token, {
    method: 'PUT',
    body: JSON.stringify({ preferred_locale: preferredLocale }),
  })
}

export interface BookmarkInfo {
  id: string
  pack_id: string
  play_id?: string | null
  label: string
  turn_number: number
  current_room_name: string
  day_number: number
  time_label: string
  created_at: string
}

export interface ResumeBookmarkResponse {
  play_id: string
  snapshot: UiSnapshot
  lines: NarrativeLine[]
}

export function listGameBookmarks(token: string, playId: string, locale?: string | null) {
  const query = locale ? `?locale=${encodeURIComponent(locale)}` : ''
  return reqAuth<BookmarkInfo[]>(`/games/${playId}/bookmarks${query}`, token)
}

export function listPackBookmarks(token: string, packId: string, locale?: string | null) {
  const query = locale ? `?locale=${encodeURIComponent(locale)}` : ''
  return reqAuth<BookmarkInfo[]>(`/packs/${packId}/bookmarks${query}`, token)
}

export function createBookmark(token: string, playId: string, label?: string) {
  return reqAuth<BookmarkInfo>(`/games/${playId}/bookmarks`, token, {
    method: 'POST',
    body: JSON.stringify({ label }),
  })
}

export function resumeBookmark(token: string, bookmarkId: string) {
  return reqAuth<ResumeBookmarkResponse>(`/bookmarks/${bookmarkId}/resume`, token, {
    method: 'POST',
  })
}

export function deleteBookmark(token: string, bookmarkId: string) {
  return reqAuth<void>(`/bookmarks/${bookmarkId}`, token, {
    method: 'DELETE',
  })
}
