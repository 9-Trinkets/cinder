import type { Page } from './admin'
import { reqAuth } from './client'

export interface GenerationAttempt {
  id: string
  operation_id: string
  owner_id: string
  play_id: string | null
  play_exists: boolean
  pack_id: string
  operation: string
  recorded_at: number
  duration_ms: number
  outcome: 'succeeded' | 'failed' | 'cancelled'
  failure_category: string | null
  reason: string | null
  stage: string | null
}

export interface GenerationDashboard {
  metrics: {
    total: number
    succeeded: number
    failed: number
    cancelled: number
    median_ms: number | null
    p95_ms: number | null
  }
  reasons: { reason: string; count: number }[]
  observed: { pack_id: string; operation: string }[]
  attempts: Page<GenerationAttempt>
}

export function loadGeneration(token: string, search: string, signal: AbortSignal) {
  return reqAuth<GenerationDashboard>(`/admin/generation?${search}`, token, { signal })
}
