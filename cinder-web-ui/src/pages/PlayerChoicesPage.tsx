import { useEffect, useState } from 'react'
import { Link, useSearchParams } from 'react-router-dom'
import { playedPacks, playerChoices, type PlayerChoicesDashboard } from '../api/admin'
import { ApiError } from '../api/client'
import { useAuth } from '../auth'
import Button from '../components/Button'
import FilterSelect from '../components/observatory/FilterSelect'
import Skeleton from '../components/Skeleton'
import { useI18n } from '../i18n'

import { titleize } from '../utils/text'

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
              <FilterSelect value={pack} onChange={event => setSearch({ pack: event.target.value })}>
                {packs.map(id => <option key={id} value={id}>{id}</option>)}
              </FilterSelect>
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
  const [result, setResult] = useState<PlayerChoicesDashboard | 'error' | 'denied' | null>(null)
  const [attempt, setAttempt] = useState(0)
  useEffect(() => {
    const request = new AbortController()
    playerChoices(token, pack, locale, request.signal)
      .then(sections => { if (!request.signal.aborted) setResult(sections) })
      .catch((error: unknown) => {
        if (!request.signal.aborted) setResult(error instanceof ApiError && error.status === 403 ? 'denied' : 'error')
      })
    return () => request.abort()
  }, [token, pack, locale, attempt])

  if (!result) return <ChoicesLoading />
  if (typeof result === 'string') return <ChoicesError denied={result === 'denied'} retry={() => { setResult(null); setAttempt(value => value + 1) }} />
  if (!result.quests && !result.sections.length) return <p className="text-sm text-muted">{t('choices.noData')}</p>

  return (
    <div className="space-y-6">
      {result.quests && <QuestCounts quests={result.quests} />}
      {result.sections.length > 0 && <ChoiceSections sections={result.sections} />}
    </div>
  )
}

function ChoiceSections({ sections }: { sections: PlayerChoicesDashboard['sections'] }) {
  const { locale, t } = useI18n()
  const count = new Intl.NumberFormat(locale)
  const percentage = new Intl.NumberFormat(locale, { style: 'percent', maximumFractionDigits: 1 })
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
        {sections.map(section => (
          <tbody key={section.id} className="divide-y divide-subtle">
            <tr className="bg-overlay/50">
              <th scope="rowgroup" colSpan={4} className="px-3 py-2.5 font-semibold text-foam">
                {section.label === section.id ? titleize(section.id) : section.label}
              </th>
            </tr>
            {section.options.length === 0 && <tr>
              <td colSpan={4} className="px-3 py-3 text-muted">{section.empty ?? t('choices.noData')}</td>
            </tr>}
            {section.options.map(row => (
              <tr key={row.group_id}>
                <th scope="row" className="px-3 py-3 font-medium">
                  {row.label === row.group_id ? titleize(row.group_id) : row.label}
                </th>
                <td className="px-3 py-3 text-right">{count.format(row.offered)}</td>
                <td className="px-3 py-3 text-right">
                  {count.format(row.matched)}
                  {row.chosen !== row.matched && <small className="block text-muted">{t('choices.total', { count: count.format(row.chosen) })}</small>}
                </td>
                <td className="px-3 py-3 text-right font-medium">{row.offered ? percentage.format(row.matched / row.offered) : '—'}</td>
              </tr>
            ))}
          </tbody>
        ))}
      </table>
    </div>
  )
}

function QuestCounts({ quests }: { quests: NonNullable<PlayerChoicesDashboard['quests']> }) {
  const { locale, t } = useI18n()
  const count = new Intl.NumberFormat(locale)
  return (
    <div className="overflow-x-auto">
      <table className="w-full text-left text-sm tabular-nums" aria-describedby="quest-count-method">
        <caption className="border-b border-subtle bg-overlay/50 px-3 py-2.5 text-left font-semibold text-foam">
          {quests.label ?? t('choices.questTypes')}
        </caption>
        <thead className="border-b border-subtle text-xs text-muted">
          <tr>
            <th scope="col" className="px-3 py-3">{t('choices.questType')}</th>
            <th scope="col" className="px-3 py-3 text-right">{t('choices.offered')}</th>
            <th scope="col" className="px-3 py-3 text-right">{t('choices.completed')}</th>
          </tr>
        </thead>
        <tbody className="divide-y divide-subtle">
          {quests.rows.length === 0 && <tr><td colSpan={3} className="px-3 py-3 text-muted">{t('choices.noQuests')}</td></tr>}
          {quests.rows.map(row => (
            <tr key={row.id}>
              <th scope="row" className="px-3 py-3 font-medium">{row.label === row.id ? titleize(row.id) : row.label}</th>
              <td className="px-3 py-3 text-right">{count.format(row.offered)}</td>
              <td className="px-3 py-3 text-right">{count.format(row.completed)}</td>
            </tr>
          ))}
        </tbody>
      </table>
      <p id="quest-count-method" className="mt-2 text-xs text-muted">{t('choices.questMethod')}</p>
    </div>
  )
}
