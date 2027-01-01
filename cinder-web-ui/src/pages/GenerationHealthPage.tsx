import { useEffect, useState, type ComponentProps, type FormEvent } from 'react'
import { Link, useSearchParams } from 'react-router-dom'
import { ApiError } from '../api/client'
import { loadGeneration, type GenerationDashboard } from '../api/generation'
import { useAuth } from '../auth'
import Button from '../components/Button'
import Skeleton from '../components/Skeleton'
import { Breakdown, MetricStrip } from '../components/observatory/Metrics'
import { useI18n } from '../i18n'

const outcomes = ['succeeded', 'failed', 'cancelled'] as const
const field = 'block w-full rounded border border-subtle bg-overlay text-text px-3 py-2 mt-1'
const link = 'text-foam underline decoration-foam/40 underline-offset-4'
const heading = 'mb-3 text-lg font-semibold'

function FilterSelect(props: ComponentProps<'select'>) {
  return (
    <span className="relative block">
      <select {...props} className={`${field} appearance-none pr-9 forced-colors:appearance-auto`} />
      <svg aria-hidden="true" viewBox="0 0 16 16" fill="none" stroke="currentColor" strokeWidth="1.5"
        className="pointer-events-none absolute right-3 top-1/2 size-4 -translate-y-1/2 text-muted forced-colors:hidden">
        <path d="m4 6 4 4 4-4" />
      </svg>
    </span>
  )
}

export default function GenerationHealthPage() {
  const { token } = useAuth()
  const [params] = useSearchParams()
  const search = params.toString()
  return token ? <GenerationHealth key={JSON.stringify([token, search])} token={token} /> : null
}

function GenerationHealth({ token }: { token: string }) {
  const { locale, t } = useI18n()
  const [params, setParams] = useSearchParams()
  const [result, setResult] = useState<GenerationDashboard | number>()
  const [retry, setRetry] = useState(0)
  const search = params.toString()
  const group = params.get('group')
  const owner = params.get('owner')
  const offset = Number(params.get('offset') ?? 0)
  const [pack, setPack] = useState(params.get('pack') ?? '')
  const date = new Intl.DateTimeFormat(locale, { dateStyle: 'medium', timeStyle: 'short' })

  useEffect(() => {
    const request = new AbortController()
    loadGeneration(token, search, request.signal)
      .then(data => { if (!request.signal.aborted) setResult(data) })
      .catch((error: unknown) => {
        if (!request.signal.aborted) setResult(error instanceof ApiError ? error.status : 0)
      })
    return () => request.abort()
  }, [token, search, retry])

  function change(values: Record<string, string | null>, nextOffset = 0) {
    const next = new URLSearchParams(params)
    next.delete('offset')
    for (const [key, value] of Object.entries(values)) {
      if (value) next.set(key, value)
      else next.delete(key)
    }
    if (nextOffset) next.set('offset', String(nextOffset))
    return { search: next.toString() }
  }

  function apply(event: FormEvent<HTMLFormElement>) {
    event.preventDefault()
    const values = new FormData(event.currentTarget)
    setParams(change(Object.fromEntries(['pack', 'operation', 'outcome', 'reason']
      .map(key => [key, String(values.get(key) ?? '').trim()]))).search)
  }

  const data = typeof result === 'object' ? result : null
  const packs = data ? [...new Set(data.observed.map(row => row.pack_id))] : []
  const operations = data ? [...new Set(data.observed.filter(row => !pack || row.pack_id === pack)
    .map(row => row.operation))] : []
  const selected = params.get('operation') ?? ''
  const appliedOperation = pack === (params.get('pack') ?? '') ? selected : ''
  const ms = (value: number | null) => value === null ? '—' : t('generation.ms', { value: value.toLocaleString(locale) })
  const metrics = data?.metrics
  const completed = metrics ? metrics.succeeded + metrics.failed : 0
  const rate = metrics && completed ? new Intl.NumberFormat(locale, { style: 'percent', maximumFractionDigits: 1 })
    .format(metrics.succeeded / completed) : '—'

  return (
    <main className="min-h-screen bg-surface text-text font-prose">
      <div className="max-w-6xl mx-auto px-4 sm:px-8 py-8 sm:py-12">
        <nav aria-label={t('admin.navigation')} className="font-mono text-xs">
          <Link to="/admin" className={link}>{t('admin.observatory')}</Link>
        </nav>
        <header className="mt-8 mb-6">
          <p className="font-mono text-xs uppercase tracking-widest text-foam">{t('generation.window')}</p>
          <h1 className="mt-1 text-3xl font-bold sm:text-4xl">{t('generation.title')}</h1>
          <p className="mt-2 text-muted">{t('generation.description')}</p>
        </header>
        {result === undefined && <div role="status" aria-label={t('admin.loading')}><Skeleton lines={4} /></div>}
        {typeof result === 'number' && (
          <div role="alert" className="border-l-2 border-love pl-4">
            <p>{t(result === 403 ? 'admin.denied' : 'generation.error')}</p>
            {result !== 403 && <Button className="mt-3" onClick={() => { setResult(undefined); setRetry(n => n + 1) }}>{t('admin.retry')}</Button>}
          </div>
        )}
        {data && metrics && (
          <>
            {group && <p className="mb-4 break-all font-mono text-sm">
              {t('generation.group')}: {group} {' · '}
              <Link className={link} to={change({ group: null, owner: null })}>{t('generation.clearGroup')}</Link>
            </p>}
            <form onSubmit={apply} className="mb-5 grid items-end gap-3 sm:grid-cols-[repeat(4,minmax(0,1fr))_auto]">
              <label className="text-sm">{t('admin.pack')}
                <FilterSelect name="pack" value={pack} onChange={event => setPack(event.target.value)}>
                  <option value="">{t('admin.allPacks')}</option>
                  {pack && !packs.includes(pack) && <option>{pack}</option>}
                  {packs.map(value => <option key={value}>{value}</option>)}
                </FilterSelect>
              </label>
              <label className="text-sm">{t('generation.operation')}
                <FilterSelect key={pack} name="operation" defaultValue={appliedOperation}>
                  <option value="">{t('generation.all')}</option>
                  {appliedOperation && !operations.includes(appliedOperation) && <option>{appliedOperation}</option>}
                  {operations.map(value => <option key={value}>{value}</option>)}
                </FilterSelect>
              </label>
              <label className="text-sm">{t('generation.outcome')}
                <FilterSelect name="outcome" defaultValue={params.get('outcome') ?? ''}>
                  <option value="">{t('generation.all')}</option>
                  {outcomes.map(value => <option key={value} value={value}>{t(`generation.${value}`)}</option>)}
                </FilterSelect>
              </label>
              <label className="text-sm">{t('generation.reason')}
                <input name="reason" className={field} maxLength={128} defaultValue={params.get('reason') ?? ''} />
              </label>
              <Button type="submit" size="md">{t('generation.apply')}</Button>
            </form>
            <MetricStrip metrics={[
              { label: t('generation.total'), value: metrics.total.toLocaleString(locale) },
              { label: t('generation.successRate'), value: rate },
              { label: t('generation.median'), value: ms(metrics.median_ms) },
              { label: t('generation.p95'), value: ms(metrics.p95_ms) },
            ]} />
            <div className="my-7 grid gap-6 sm:grid-cols-2">
              <section>
                <h2 className={heading}>{t('generation.outcomes')}</h2>
                <Breakdown maximum={metrics.total} empty={t('generation.empty')} rows={outcomes.flatMap(value => metrics[value] ? [{
                  label: value, count: metrics[value], link: <Link className={link} to={change({ outcome: value }, 0)}>{t(`generation.${value}`)}</Link>,
                }] : [])} />
              </section>
              <section>
                <h2 className={heading}>{t('generation.failures')}</h2>
                <Breakdown maximum={metrics.failed} empty={t('generation.noFailures')} rows={data.reasons.map(row => ({
                  label: row.reason, count: row.count,
                  link: <Link className={`${link} font-mono text-xs`} to={change({ outcome: 'failed', reason: row.reason })}>{row.reason}</Link>,
                }))} />
              </section>
            </div>
            <section>
              <h2 className={heading}>{t('generation.attempts')}</h2>
              {!data.attempts.rows.length ? <p className="text-muted">{t('generation.empty')}</p> : (
                <div className="overflow-x-auto">
                  <table className="w-full text-left text-sm whitespace-nowrap [&_th]:px-3 [&_td]:px-3 [&_td]:py-3">
                    <thead className="bg-overlay text-muted">
                      <tr>{(['completedAt', 'operation', 'outcome', 'latency', 'reason', 'links'] as const)
                        .map(key => <th key={key} scope="col" className="py-2">{t(`generation.${key}`)}</th>)}</tr>
                    </thead>
                    <tbody className="divide-y divide-subtle">
                      {data.attempts.rows.map(attempt => (
                        <tr key={attempt.id}>
                          <td>{date.format(attempt.recorded_at * 1000)}<small className="block text-muted font-mono">{attempt.id}</small></td>
                          <td>{attempt.pack_id} / {attempt.operation}</td>
                          <td>{t(`generation.${attempt.outcome}`)}</td>
                          <td>{ms(attempt.duration_ms)}</td>
                          <td>{attempt.reason ?? '—'}{attempt.stage && <small className="block text-muted">{attempt.failure_category} · {attempt.stage}</small>}</td>
                          <td>
                            <Link className={link} to={change({
                              group: attempt.operation_id, owner: attempt.owner_id,
                              pack: attempt.pack_id, operation: attempt.operation, outcome: null, reason: null,
                            })}>{t('generation.operationAttempts')}</Link>
                            {attempt.play_exists && attempt.play_id && (
                              <Link className={`${link} ml-3`} to={`/admin/users/${attempt.owner_id}/plays/${attempt.play_id}`}>{t('generation.play')}</Link>
                            )}
                          </td>
                        </tr>
                      ))}
                    </tbody>
                  </table>
                </div>
              )}
              {(offset > 0 || data.attempts.has_more) && (
                <nav aria-label={t('admin.pagination')} className="mt-5 flex gap-5 text-sm">
                  {offset > 0 && <Link className={link} to={change({}, Math.max(0, offset - 25))}>{t('admin.previous')}</Link>}
                  {data.attempts.has_more && <Link className={link} to={change({}, offset + data.attempts.rows.length)}>{t('admin.next')}</Link>}
                </nav>
              )}
            </section>
          </>
        )}
      </div>
    </main>
  )
}
