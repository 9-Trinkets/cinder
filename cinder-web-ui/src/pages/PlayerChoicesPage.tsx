import { useEffect, useState, type ReactNode } from 'react'
import { Link, useSearchParams } from 'react-router-dom'
import { playerChoices, type PlayerChoicesDashboard } from '../api/admin'
import { ApiError } from '../api/client'
import { useAuth } from '../auth'
import Button from '../components/Button'
import FilterSelect from '../components/observatory/FilterSelect'
import Skeleton from '../components/Skeleton'
import { useI18n } from '../i18n'
import { titleize } from '../utils/text'

type Result = PlayerChoicesDashboard | 'error' | 'denied'

export default function PlayerChoicesPage() {
  const { token } = useAuth()
  return token ? <PlayerChoices key={token} token={token} /> : null
}

function PlayerChoices({ token }: { token: string }) {
  const { locale, t } = useI18n()
  const [search, setSearch] = useSearchParams()
  const pack = search.get('pack') ?? ''
  const [attempt, setAttempt] = useState(0)
  const requestKey = JSON.stringify([pack, locale, attempt])
  const [response, setResponse] = useState<{ key: string; result: Result; packs: string[] } | null>(null)
  const result = response?.key === requestKey ? response.result : null
  const packs = response?.packs ?? []
  const selected = result && typeof result !== 'string' ? result.pack : (packs.includes(pack) ? pack : packs[0])

  useEffect(() => {
    const request = new AbortController()
    playerChoices(token, pack, locale, request.signal)
      .then(result => {
        if (!request.signal.aborted) setResponse({ key: requestKey, result, packs: result.packs })
      })
      .catch((error: unknown) => {
        if (request.signal.aborted) return
        const result = error instanceof ApiError && error.status === 403 ? 'denied' : 'error'
        setResponse(previous => ({ key: requestKey, result, packs: result === 'denied' ? [] : previous?.packs ?? [] }))
      })
    return () => request.abort()
  }, [token, pack, locale, requestKey])

  return (
    <main className="min-h-[100dvh] bg-surface text-text font-sans">
      <div className="mx-auto max-w-5xl px-4 py-8 sm:px-8 sm:py-12">
        <Link to="/admin" className="text-sm text-foam hover:underline focus-visible:outline-foam">
          &larr; {t('admin.observatory')}
        </Link>
        <header className="mt-5 mb-6 flex flex-wrap items-end justify-between gap-5 border-b border-foam/40 pb-5">
          <div>
            <h1 className="text-3xl font-bold tracking-tight sm:text-4xl">{t('choices.title')}</h1>
            <p className="mt-2 max-w-prose text-sm text-muted">{t('choices.description')}</p>
          </div>
          {selected && (
            <label className="grid gap-2 text-sm text-muted">
              {t('choices.pack')}
              <FilterSelect value={selected} onChange={event => setSearch({ pack: event.target.value })}>
                {packs.map(id => <option key={id} value={id}>{id}</option>)}
              </FilterSelect>
            </label>
          )}
        </header>
        {!result ? (
          <div role="status" aria-label={t('choices.loading')}><Skeleton lines={5} /></div>
        ) : result === 'denied' ? (
          <p role="alert">{t('admin.denied')}</p>
        ) : result === 'error' ? (
          <div className="border-l-2 border-love pl-4">
            <p role="alert">{t('choices.error')}</p>
            <Button className="mt-3" onClick={() => setAttempt(value => value + 1)}>{t('admin.retry')}</Button>
          </div>
        ) : result.quests.length || result.skills.length || result.recruitment.length ? (
          <ChoiceTable dashboard={result} />
        ) : (
          <p className="py-4 text-sm text-muted">{t('choices.empty')}</p>
        )}
      </div>
    </main>
  )
}

function ChoiceTable({ dashboard }: { dashboard: PlayerChoicesDashboard }) {
  const { locale, t } = useI18n()
  const count = new Intl.NumberFormat(locale)
  const percent = new Intl.NumberFormat(locale, { style: 'percent', maximumFractionDigits: 1 })
  const hasQuests = dashboard.quests.length > 0
  const hasChoices = dashboard.skills.length > 0 || dashboard.recruitment.length > 0
  const columns = 1 + (hasQuests ? 2 : 0) + (hasChoices ? 2 : 0)

  function choiceRows(rows: PlayerChoicesDashboard['skills']) {
    const total = rows.reduce((sum, row) => sum + row.count, 0)
    return rows.map(row => (
      <tr key={row.id}>
        <th scope="row" className="px-3 py-3 font-medium">
          {row.label ?? (row.id ? titleize(row.id) : t('choices.unknownJob'))}
        </th>
        {hasQuests && <><CountCell value={null} /><CountCell value={null} /></>}
        <CountCell value={count.format(row.count)} />
        <CountCell value={total ? percent.format(row.count / total) : null} />
      </tr>
    ))
  }

  return (
    <div className="overflow-x-auto">
      <table className="w-full text-left text-sm">
        <caption className="sr-only">{t('choices.title')}</caption>
        <thead className="border-b border-subtle text-xs text-muted">
          <tr>
            <th scope="col" className="px-3 py-3">{t('choices.option')}</th>
            {hasQuests && <>
              <th scope="col" className="px-3 py-3 text-right">{t('choices.offered')}</th>
              <th scope="col" className="px-3 py-3 text-right">{t('choices.completed')}</th>
            </>}
            {hasChoices && <>
              <th scope="col" className="px-3 py-3 text-right">{t('choices.chosen')}</th>
              <th scope="col" className="px-3 py-3 text-right">{t('choices.share')}</th>
            </>}
          </tr>
        </thead>
        {hasQuests && <RowGroup title={t('choices.quests')} columns={columns}>
          {dashboard.quests.map(row => (
            <tr key={row.id}>
              <th scope="row" className="px-3 py-3 font-medium">{titleize(row.id)}</th>
              <CountCell value={count.format(row.offered)} />
              <CountCell value={count.format(row.completed)} />
              {hasChoices && <><CountCell value={null} /><CountCell value={null} /></>}
            </tr>
          ))}
        </RowGroup>}
        {dashboard.skills.length > 0 && <RowGroup title={t('choices.skills')} columns={columns}>
          {choiceRows(dashboard.skills)}
        </RowGroup>}
        {dashboard.recruitment.length > 0 && <RowGroup title={t('choices.recruitment')} columns={columns}>
          {choiceRows(dashboard.recruitment)}
        </RowGroup>}
      </table>
    </div>
  )
}

function RowGroup({ title, columns, children }: { title: string; columns: number; children: ReactNode }) {
  return (
    <tbody className="divide-y divide-subtle">
      <tr className="bg-overlay/50">
        <th scope="rowgroup" colSpan={columns} className="px-3 py-2.5 font-semibold text-foam">{title}</th>
      </tr>
      {children}
    </tbody>
  )
}

function CountCell({ value }: { value: string | null }) {
  return <td className="px-3 py-3 text-right tabular-nums">{value ?? <span className="text-muted">&mdash;</span>}</td>
}
