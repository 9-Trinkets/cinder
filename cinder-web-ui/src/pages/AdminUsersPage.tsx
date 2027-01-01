import { useEffect, useState, type FormEvent } from 'react'
import { Link, useLocation, useParams, useSearchParams } from 'react-router-dom'
import { ApiError } from '../api/client'
import { directory, playedPacks, userPlays, type DirectoryUser, type Page, type PlaySummary } from '../api/admin'
import { useAuth } from '../auth'
import Button from '../components/Button'
import Skeleton from '../components/Skeleton'
import { useI18n } from '../i18n'

type Result =
  | { kind: 'users'; packs: string[]; page: Page<DirectoryUser> }
  | { kind: 'plays'; name: string; page: Page<PlaySummary> }
  | { kind: 'error'; status: number }

const linkStyle = 'text-foam underline decoration-foam/40 underline-offset-4 hover:decoration-foam'
const fieldStyle = 'block w-full rounded border border-subtle bg-overlay text-text px-3 py-2'
const pageSize = 25

export default function AdminUsersPage() {
  const { token } = useAuth()
  const { pathname, search } = useLocation()
  return token ? <AdminDirectory key={JSON.stringify([token, pathname, search])} token={token} /> : null
}

function AdminDirectory({ token }: { token: string }) {
  const { id } = useParams()
  const { pathname } = useLocation()
  const [params, setParams] = useSearchParams()
  const { locale, t } = useI18n()
  const [result, setResult] = useState<Result>()
  const [attempt, setAttempt] = useState(0)
  const q = params.get('q') ?? ''
  const pack = params.get('pack') ?? ''
  const requestedOffset = Number(params.get(id ? 'playOffset' : 'offset') ?? 0)
  const offset = Number.isInteger(requestedOffset) && requestedOffset > 0 && requestedOffset <= 0xffffffff
    ? requestedOffset : 0
  const dateFormat = new Intl.DateTimeFormat(locale, { dateStyle: 'medium', timeStyle: 'short' })

  useEffect(() => {
    const request = new AbortController()
    const { signal } = request
    const data: Promise<Result> = id
      ? userPlays(token, id, offset, signal)
          .then(({ user, plays }) => ({ kind: 'plays', name: user.username, page: plays }))
      : Promise.all([directory(token, q, pack, offset, signal), playedPacks(token, signal)])
          .then(([page, packs]) => ({ kind: 'users', page, packs }))
    data.then(value => {
      if (!signal.aborted) setResult(value)
    }).catch((error: unknown) => {
      if (!signal.aborted) setResult({ kind: 'error', status: error instanceof ApiError ? error.status : 0 })
    })
    return () => request.abort()
  }, [token, id, q, pack, offset, attempt])

  function pageLink(next: number) {
    const target = new URLSearchParams(params)
    const key = id ? 'playOffset' : 'offset'
    if (next) target.set(key, String(next))
    else target.delete(key)
    return { pathname, search: target.toString() }
  }

  function applyFilters(event: FormEvent<HTMLFormElement>) {
    event.preventDefault()
    const fields = new FormData(event.currentTarget)
    const next = new URLSearchParams()
    for (const key of ['q', 'pack']) {
      const value = String(fields.get(key) ?? '').trim()
      if (value) next.set(key, value)
    }
    setParams(next)
  }

  const directoryParams = new URLSearchParams(params)
  directoryParams.delete('playOffset')
  const backToUsers = { pathname: '/admin/users', search: directoryParams.toString() }

  return (
    <main className="min-h-screen bg-surface text-text font-prose">
      <div className="max-w-5xl mx-auto px-4 sm:px-8 py-8 sm:py-12">
        <nav aria-label={t('admin.navigation')} className="flex items-center gap-3 text-xs font-mono">
          <Link to="/games" className={linkStyle}>{t('common.library')}</Link>
          {id && <Link to={backToUsers} className={linkStyle}>{t('admin.users')}</Link>}
        </nav>
        <header className="mt-8 mb-7 pb-6 border-b border-foam/40">
          <p className="text-foam text-xs font-mono uppercase tracking-[0.22em]">{t('admin.observatory')}</p>
          <h1 className="mt-2 text-3xl sm:text-4xl font-bold break-words">
            {result?.kind === 'plays' ? result.name : t(id ? 'admin.plays' : 'admin.users')}
          </h1>
          <p className="mt-2 text-muted">{t(id ? 'admin.playsDescription' : 'admin.directoryDescription')}</p>
        </header>
        {!result ? <div role="status" aria-label={t('admin.loading')}><Skeleton lines={4} /></div> : null}
        {result?.kind === 'error' && (
          <div role="alert" className="border-l-2 border-love pl-4">
            <p>{t(result.status === 403 ? 'admin.denied' : result.status === 404 ? 'admin.userNotFound' : 'admin.error')}</p>
            {result.status !== 403 && result.status !== 404 && (
              <Button className="mt-3" onClick={() => { setResult(undefined); setAttempt(value => value + 1) }}>
                {t('admin.retry')}
              </Button>
            )}
          </div>
        )}
        {result?.kind === 'users' && (
          <>
            <form onSubmit={applyFilters} className="grid sm:grid-cols-[1fr_1fr_auto] items-end gap-3 mb-6">
              <label className="text-sm">{t('admin.username')}
                <input name="q" type="search" defaultValue={q} maxLength={255} className={`${fieldStyle} mt-1`} />
              </label>
              <label className="text-sm">{t('admin.pack')}
                <span className="relative mt-1 block">
                  <select name="pack" defaultValue={pack} className={`${fieldStyle} appearance-none pr-9 forced-colors:appearance-auto`}>
                    <option value="">{t('admin.allPacks')}</option>
                    {pack && !result.packs.includes(pack) && <option>{pack}</option>}
                    {result.packs.map(value => <option key={value}>{value}</option>)}
                  </select>
                  <svg aria-hidden="true" viewBox="0 0 16 16" fill="none" stroke="currentColor" strokeWidth="1.5"
                    className="pointer-events-none absolute right-3 top-1/2 size-4 -translate-y-1/2 text-muted forced-colors:hidden">
                    <path d="m4 6 4 4 4-4" />
                  </svg>
                </span>
              </label>
              <Button type="submit" size="md">{t('admin.search')}</Button>
            </form>
            <SummaryTable headings={['admin.username', 'admin.joined', 'admin.savedPlays', 'admin.lastActivity']}
              empty={t('admin.noUsers')}>
              {result.page.rows.map(({ user, play_count, last_activity_at }) => (
                <tr key={user.id}>
                  <th scope="row" className="text-left font-normal">
                    <Link className={linkStyle} to={{ pathname: `/admin/users/${user.id}`, search: params.toString() }}>
                      {user.username}
                    </Link>
                  </th>
                  <td>{dateFormat.format(user.created_at * 1000)}</td>
                  <td>{play_count}</td>
                  <td>{last_activity_at === null ? '—' : dateFormat.format(last_activity_at * 1000)}</td>
                </tr>
              ))}
            </SummaryTable>
          </>
        )}
        {result?.kind === 'plays' && (
          <SummaryTable headings={['admin.pack', 'admin.status', 'admin.started', 'admin.lastActivity']}
            empty={t('admin.noPlays')}>
            {result.page.rows.map(play => (
              <tr key={play.id}>
                <th scope="row" className="text-left font-normal">
                  <Link className={linkStyle}
                    to={{ pathname: `/admin/users/${id}/plays/${play.id}`, search: params.toString() }}>
                    {play.pack_id}
                  </Link>
                  <small className="block text-muted font-mono mt-1">{play.id}</small>
                </th>
                <td>{t(`admin.status.${play.status}`)}</td>
                <td>{dateFormat.format(play.started_at * 1000)}</td>
                <td>{dateFormat.format(play.last_activity_at * 1000)}</td>
              </tr>
            ))}
          </SummaryTable>
        )}
        {result && result.kind !== 'error' && (offset > 0 || result.page.has_more) && (
          <nav aria-label={t('admin.pagination')} className="flex gap-5 mt-5 text-sm">
            {offset > 0 && <Link className={linkStyle} to={pageLink(Math.max(0, offset - pageSize))}>{t('admin.previous')}</Link>}
            {result.page.has_more && <Link className={linkStyle} to={pageLink(offset + result.page.rows.length)}>{t('admin.next')}</Link>}
          </nav>
        )}
      </div>
    </main>
  )
}

function SummaryTable({ headings, empty, children }: {
  headings: Parameters<ReturnType<typeof useI18n>['t']>[0][]
  empty: string
  children: React.ReactNode[]
}) {
  const { t } = useI18n()
  if (!children.length) return <p className="border-y border-subtle py-5 text-muted">{empty}</p>
  return (
    <div className="overflow-x-auto">
      <table className="w-full text-sm whitespace-nowrap [&_th]:px-3 [&_td]:px-3 [&_td]:py-3">
        <thead className="bg-overlay font-mono text-xs text-muted">
          <tr>{headings.map(heading => <th key={heading} scope="col" className="text-left py-3">{t(heading)}</th>)}</tr>
        </thead>
        <tbody className="divide-y divide-subtle border-b border-subtle">{children}</tbody>
      </table>
    </div>
  )
}
