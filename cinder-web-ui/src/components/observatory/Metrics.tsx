import type { ReactNode } from 'react'

export function MetricStrip({ metrics }: { metrics: { label: string; value: ReactNode }[] }) {
  return (
    <dl className="grid grid-cols-2 gap-4 border-y border-subtle py-4 sm:grid-cols-4">
      {metrics.map(({ label, value }) => (
        <div key={label} className="min-w-0">
          <dt className="font-mono text-xs text-muted">{label}</dt>
          <dd className="mt-1 text-2xl font-semibold tabular-nums">{value}</dd>
        </div>
      ))}
    </dl>
  )
}

export function Breakdown({ rows, empty, maximum }: {
  rows: { label: string; count: number; link: ReactNode }[]
  empty: string
  maximum?: number
}) {
  const scale = maximum ?? Math.max(1, ...rows.map(row => row.count))
  return rows.length ? (
    <ul className="space-y-3">
      {rows.map(({ label, count, link }) => (
        <li key={label}>
          <div className="mb-1 flex justify-between gap-3 text-sm">
            <span className="min-w-0 break-words">{link}</span><span className="font-mono">{count}</span>
          </div>
          <div aria-hidden="true" className="h-1.5 overflow-hidden rounded bg-overlay">
            <div className="h-full bg-foam" style={{ width: `${scale ? 100 * count / scale : 0}%` }} />
          </div>
        </li>
      ))}
    </ul>
  ) : <p className="text-sm text-muted">{empty}</p>
}
