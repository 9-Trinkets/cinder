const configuredBase = import.meta.env.VITE_API_BASE_URL?.trim()
const BASE = configuredBase
  ? configuredBase.replace(/\/+$/, '') + '/api'
  : '/api'

export function gameTicksWebSocketUrl(
  playId: string,
  token: string,
  intervalMs: number,
) {
  const url = new URL(
    `${BASE}/games/${encodeURIComponent(playId)}/ws`,
    window.location.origin,
  )
  url.protocol = url.protocol === 'https:' ? 'wss:' : 'ws:'
  url.searchParams.set('token', token)
  url.searchParams.set('tick_ms', intervalMs.toString())
  return url.toString()
}

export class ApiError extends Error {
  constructor(readonly status: number, message: string) {
    super(message)
  }
}

type RequestOptions = RequestInit & { redirectOnUnauthorized?: boolean }

export async function req<T>(path: string, init?: RequestOptions): Promise<T> {
  const { redirectOnUnauthorized = true, ...options } = init ?? {}
  const res = await fetch(`${BASE}${path}`, {
    ...options,
    headers: {
      'Content-Type': 'application/json',
      ...init?.headers,
    },
  })
  if (!res.ok) {
    const text = await res.text().catch(() => res.statusText)
    if (res.status === 401 && redirectOnUnauthorized) {
      localStorage.removeItem('token')
      localStorage.removeItem('playerId')
      if (window.location.pathname !== '/login') {
        window.location.assign('/login')
      }
    }
    throw new ApiError(res.status, text || `HTTP ${res.status}`)
  }
  return res.json()
}

export async function reqAuth<T>(
  path: string,
  token: string,
  init?: RequestOptions,
): Promise<T> {
  return req<T>(path, {
    ...init,
    headers: {
      Authorization: `Bearer ${token}`,
      ...init?.headers,
    },
  })
}
