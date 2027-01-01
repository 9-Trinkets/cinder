import { useEffect, useState } from 'react'
import { Link, useSearchParams } from 'react-router-dom'
import { playedPacks, playerChoices, type PlayerChoiceRow } from '../api/admin'
import { ApiError } from '../api/client'
import { useAuth } from '../auth'
import Button from '../components/Button'
import Skeleton from '../components/Skeleton'
import { useI18n } from '../i18n'

const groups = ['quest', 'skill', 'recruitment'] as const
const questTypes = ['investigation', 'vendetta', 'gathering', 'memento', 'delivery'] as const

export default function PlayerChoicesPage() {
  const { token } = useAuth()
  return token ? <PlayerChoices key={token} token={token} /> : null
}

function PlayerChoices({ token }: { token: string }) {
  const { t } = useI18n()
  const [search, setSearch] = useSearchParams()
  const [packList, setPackList] = useState<{ packs: string[] } | { denied: boolean } | null>(null)
  const [attempt, setAttempt] = useState(0)
  const packs = packList && 'packs' in packList ? packList.packs : []
  const requested = search.get('pack')
  const pack = requested && packs.includes(requested) ? requested : packs[0]

  useEffect(() => {
    const request = new AbortController()
    playedPacks(token, request.signal)
      .then(packs => { if (!request.signal.aborted) setPackList({ packs }) })
      .catch((error: unknown) => {
        if (!request.signal.aborted) setPackList({ denied: error instanceof ApiError && error.status === 403 })
      })
    return () => request.abort()
  }, [token, attempt])

  return (
    <main className="min-h-screen bg-surface text-text font-prose">
      <div className="max-w-5xl mx-auto px-4 sm:px-8 py-8 sm:py-12">
        <Link to="/admin" className="text-sm text-foam hover:underline focus-visible:outline-foam">
          &larr; {t('admin.observatory')}
        </Link>
        <header className="mt-5 mb-6 flex flex-wrap items-end justify-between gap-5 border-b border-foam/40 pb-5">
          <div>
            <h1 className="text-3xl font-bold tracking-tight sm:text-4xl">{t('choices.title')}</h1>
            <p className="mt-2 max-w-prose text-sm text-muted">{t('choices.description')}</p>
          </div>
          {pack && (
            <label className="grid gap-1 text-sm text-muted">
              {t('choices.pack')}
              <select value={pack} onChange={event => setSearch({ pack: event.target.value })}
                className="rounded border border-subtle bg-overlay px-3 py-2 text-text focus-visible:outline-foam">
                {packs.map(id => <option key={id} value={id}>{id}</option>)}
              </select>
            </label>
          )}
        </header>
        {!packList ? <ChoicesLoading /> : 'denied' in packList
          ? <ChoicesError denied={packList.denied} retry={() => { setPackList(null); setAttempt(value => value + 1) }} />
          : pack ? <ChoiceTable key={pack} token={token} pack={pack} /> : <p>{t('choices.noPlays')}</p>}
      </div>
    </main>
  )
}

function ChoicesLoading() {
  const { t } = useI18n()
  return <div role="status" aria-label={t('choices.loading')}><Skeleton lines={5} /></div>
}

function ChoicesError({ denied, retry }: { denied?: boolean; retry: () => void }) {
  const { t } = useI18n()
  return <div className="border-l-2 border-love pl-4">
    <p role="alert">{t(denied ? 'admin.denied' : 'choices.error')}</p>
    {!denied && <Button className="mt-3" onClick={retry}>{t('admin.retry')}</Button>}
  </div>
}

function ChoiceTable({ token, pack }: { token: string; pack: string }) {
  const { locale, t } = useI18n()
  const [result, setResult] = useState<PlayerChoiceRow[] | 'error' | 'denied' | null>(null)
  const [attempt, setAttempt] = useState(0)
  const count = new Intl.NumberFormat(locale)
  const percentage = new Intl.NumberFormat(locale, { style: 'percent', maximumFractionDigits: 1 })

  useEffect(() => {
    const request = new AbortController()
    playerChoices(token, pack, request.signal)
      .then(rows => { if (!request.signal.aborted) setResult(rows) })
      .catch((error: unknown) => {
        if (!request.signal.aborted) setResult(error instanceof ApiError && error.status === 403 ? 'denied' : 'error')
      })
    return () => request.abort()
  }, [token, pack, attempt])

  if (!result) return <ChoicesLoading />
  if (typeof result === 'string') return <ChoicesError denied={result === 'denied'} retry={() => { setResult(null); setAttempt(value => value + 1) }} />

  return (
    <div className="overflow-x-auto">
      <table className="w-full text-left text-sm tabular-nums" aria-describedby="choice-measurement">
        <caption id="choice-measurement" className="caption-bottom max-w-prose pt-4 text-pretty text-left text-xs leading-relaxed text-muted">
          {t('choices.method')}
        </caption>
        <thead className="border-b border-subtle text-xs text-muted">
          <tr>
            <th scope="col" className="px-3 py-3">{t('choices.option')}</th>
            <th scope="col" className="px-3 py-3 text-right">{t('choices.offered')}</th>
            <th scope="col" className="px-3 py-3 text-right">{t('choices.chosen')}</th>
            <th scope="col" className="px-3 py-3 text-right">{t('choices.rate')}</th>
          </tr>
        </thead>
        {groups.map(kind => {
          const rows = result.filter(row => row.kind === kind)
          return <tbody key={kind} className="divide-y divide-subtle">
            <tr className="bg-overlay/50">
              <th scope="rowgroup" colSpan={4} className="px-3 py-2.5 font-semibold text-foam">{t(`choices.group.${kind}`)}</th>
            </tr>
            {rows.length === 0 && <tr>
              <td colSpan={4} className="px-3 py-3 text-muted">{t(`choices.empty.${kind}`)}</td>
            </tr>}
            {rows.map(row => {
              const questType = kind === 'quest' && questTypes.find(type => type === row.group_id)
              const label = questType ? t(`choices.quest.${questType}`)
                : row.group_id === 'unclassified' && kind === 'recruitment' ? t('choices.unclassified') : row.label
              return <tr key={row.group_id}>
                <th scope="row" className="px-3 py-3 font-medium">{label}</th>
                <td className="px-3 py-3 text-right">{count.format(row.offered)}</td>
                <td className="px-3 py-3 text-right">
                  {count.format(row.matched)}
                  {row.chosen !== row.matched && <small className="block text-muted">{t('choices.total', { count: count.format(row.chosen) })}</small>}
                </td>
                <td className="px-3 py-3 text-right font-medium">{row.offered ? percentage.format(row.matched / row.offered) : '—'}</td>
              </tr>
            })}
          </tbody>
        })}
      </table>
    </div>
  )
}
