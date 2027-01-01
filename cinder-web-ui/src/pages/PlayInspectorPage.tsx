import { useEffect, useState } from 'react'
import { Link, useParams, useSearchParams } from 'react-router-dom'
import { ApiError } from '../api/client'
import {
  inspectionOverview, inspectionSections, inspectSection,
  type InspectionData, type InspectionSection, type InspectionSource, type InspectorOverview,
} from '../api/inspector'
import { useAuth } from '../auth'
import Button from '../components/Button'
import Skeleton from '../components/Skeleton'
import { useI18n } from '../i18n'
import { CampaignView, CompletedQuests, TranscriptView, WorldView } from './inspector/InspectionViews'
import MemoryView from './inspector/MemoryView'
import OpportunityView from './inspector/OpportunityView'

const linkStyle = 'text-foam underline decoration-foam/40 underline-offset-4 hover:decoration-foam'

type Load<T> = { data: T } | { status: number }

function useInspection<T>(read: (signal: AbortSignal) => Promise<T>, requestKey: string) {
  const [result, setResult] = useState<Load<T>>()
  const [attempt, setAttempt] = useState(0)
  useEffect(() => {
    const request = new AbortController()
    read(request.signal).then(data => {
      if (!request.signal.aborted) setResult({ data })
    }).catch((error: unknown) => {
      if (!request.signal.aborted) setResult({ status: error instanceof ApiError ? error.status : 0 })
    })
    return () => request.abort()
    // The request key represents the inputs to read.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [requestKey, attempt])
  return { result, retry: () => { setResult(undefined); setAttempt(value => value + 1) } }
}

interface SnapshotRef {
  token: string
  owner: string
  snapshotId: string
  source: InspectionSource
}

export default function PlayInspectorPage({ source }: { source: InspectionSource }) {
  const { token } = useAuth()
  const { id, snapshotId } = useParams()
  return token && id && snapshotId
    ? <Inspector key={JSON.stringify([token, id, source, snapshotId])}
        token={token} owner={id} source={source} snapshotId={snapshotId} />
    : null
}

function Inspector({ token, owner, source, snapshotId }: SnapshotRef) {
  const { locale, t } = useI18n()
  const [params] = useSearchParams()
  const requested = params.get('view')
  const section = inspectionSections.find(value => value === requested)
  const offset = Number(params.get('lineOffset') ?? 0)
  const lineOffset = Number.isInteger(offset) && offset > 0 && offset <= 0xffffffff ? offset : 0
  const { result, retry } = useInspection<InspectorOverview>(
    signal => inspectionOverview(token, owner, source, snapshotId, signal), snapshotId,
  )
  const back = new URLSearchParams(params)
  back.delete('view')
  back.delete('lineOffset')

  function sectionLink(view?: InspectionSection, offset = 0) {
    const next = new URLSearchParams(back)
    if (view) next.set('view', view)
    if (offset > 0) next.set('lineOffset', String(offset))
    return { search: next.toString() }
  }

  const data = result && 'data' in result ? result.data : null
  const bookmark = source === 'bookmarks'
  const heading = t(bookmark ? 'admin.bookmarkInspector' : 'admin.inspector')
  return (
    <main className="min-h-screen bg-surface text-text font-prose">
      <div className="max-w-5xl mx-auto px-4 sm:px-8 py-8 sm:py-12">
        <nav aria-label={t('admin.navigation')} className="text-xs font-mono">
          <Link to={{ pathname: `/admin/users/${owner}`, search: back.toString() }} className={linkStyle}>
            {t(bookmark ? 'admin.backToBookmarks' : 'admin.backToPlays')}
          </Link>
        </nav>
        <header className="mt-8 mb-6 border-b border-foam/40 pb-5">
          <p className="text-foam font-mono text-xs uppercase tracking-[0.22em]">{heading}</p>
          <h1 className="text-3xl sm:text-4xl font-bold mt-2 break-words">
            {data ? (bookmark ? data.play.bookmark_label?.trim() || t('admin.untitledBookmark') : data.play.pack_id) : heading}
          </h1>
          {data && (
            <>
              <p className="mt-2 text-muted">
                {t(bookmark ? 'admin.bookmarkedFor' : 'admin.savedFor', {
                  name: data.play.username,
                  date: new Intl.DateTimeFormat(locale, { dateStyle: 'medium', timeStyle: 'short' }).format(data.play.last_saved_at * 1000),
                })}
              </p>
              <p className="mt-1 font-mono text-xs text-muted break-all">
                {bookmark ? `${data.play.pack_id} · ` : ''}{snapshotId} · {data.play.locale}
              </p>
            </>
          )}
        </header>
        {!result && <Loading bookmark={bookmark} />}
        {result && 'status' in result && <LoadError status={result.status} retry={retry} bookmark={bookmark} />}
        {data && !data.can_inspect && <p role="alert">{t('admin.inspectionDenied')}</p>}
        {data?.can_inspect && (
          <>
            <nav aria-label={heading} className="flex flex-wrap gap-2 mb-5">
              {inspectionSections.filter(view => view !== 'campaign' || data.campaign_applicable).map(view => (
                <Link key={view} to={sectionLink(view)} aria-current={view === section ? 'page' : undefined}
                  className={`px-3 py-1.5 text-sm border rounded ${view === section
                    ? 'text-foam border-foam/60 bg-pine/10'
                    : 'border-subtle text-muted hover:text-text'}`}>
                  {t(`admin.view.${view}`)}
                </Link>
              ))}
            </nav>
            <p className="text-sm text-muted mb-6">{t('admin.audited')}</p>
            {section && (section !== 'campaign' || data.campaign_applicable) && (
              <Section key={`${section}:${lineOffset}`} token={token} owner={owner} source={source} snapshotId={snapshotId}
                section={section} offset={lineOffset} sectionLink={sectionLink} />
            )}
          </>
        )}
      </div>
    </main>
  )
}

function Section({ token, owner, source, snapshotId, section, offset, sectionLink }: SnapshotRef & {
  section: InspectionSection
  offset: number
  sectionLink: (view?: InspectionSection, offset?: number) => { search: string }
}) {
  const { t } = useI18n()
  const { result, retry } = useInspection<InspectionData>(
    signal => inspectSection(token, owner, source, snapshotId, section, offset, signal), `${section}:${offset}`,
  )
  const bookmark = source === 'bookmarks'
  if (!result) return <Loading bookmark={bookmark} />
  if ('status' in result) return <LoadError status={result.status} retry={retry} sensitive bookmark={bookmark} />
  const data = result.data
  return (
    <section aria-labelledby="inspector-section">
      <h2 id="inspector-section" className="text-2xl font-bold mb-3">{t(`admin.view.${section}`)}</h2>
      {!('kind' in data) ? (
        <>
          <TranscriptView rows={data.rows} offset={offset} />
          {(offset > 0 || data.has_more) && (
            <nav aria-label={t('admin.pagination')} className="flex gap-5 mt-5 text-sm">
              {offset > 0 && <Link className={linkStyle} to={sectionLink(section, Math.max(0, offset - 25))}>{t('admin.newerLines')}</Link>}
              {data.has_more && <Link className={linkStyle} to={sectionLink(section, offset + data.rows.length)}>{t('admin.olderLines')}</Link>}
            </nav>
          )}
        </>
      ) : data.kind === 'quests' ? <CompletedQuests data={data} />
        : data.kind === 'campaign' ? <CampaignView charter={data.charter} />
        : data.kind === 'world' ? <WorldView world={data.snapshot} bookmark={bookmark} />
        : data.kind === 'memory' ? <MemoryView memory={data.snapshot} bookmark={bookmark} />
        : data.kind === 'opportunities' ? <>
          <OpportunityView data={data.snapshot} />
          {(offset > 0 || data.snapshot.page.has_more) && (
            <nav aria-label={t('admin.pagination')} className="flex gap-5 mt-5 text-sm">
              {offset > 0 && <Link className={linkStyle} to={sectionLink(section, Math.max(0, offset - 25))}>{t('admin.previous')}</Link>}
              {data.snapshot.page.has_more && <Link className={linkStyle} to={sectionLink(section, offset + data.snapshot.page.rows.length)}>{t('admin.next')}</Link>}
            </nav>
          )}
        </>
        : <p className="text-muted">{t('admin.snapshotUnavailable')}</p>}
    </section>
  )
}

function Loading({ bookmark }: { bookmark: boolean }) {
  const { t } = useI18n()
  return <div role="status" aria-label={t(bookmark ? 'admin.loadingBookmark' : 'admin.loadingPlay')}><Skeleton lines={4} /></div>
}

function LoadError({ status, retry, sensitive, bookmark }: { status: number; retry: () => void; sensitive?: boolean; bookmark: boolean }) {
  const { t } = useI18n()
  return (
    <div role="alert" className="border-l-2 border-love pl-4">
      <p>{t(status === 403 ? (sensitive ? 'admin.inspectionDenied' : 'admin.denied')
        : status === 404 ? (bookmark ? 'admin.bookmarkNotFound' : 'admin.playNotFound')
        : bookmark ? 'admin.bookmarkError' : 'admin.playError')}</p>
      {status !== 403 && status !== 404 && <Button onClick={retry} className="mt-3">{t('admin.retry')}</Button>}
    </div>
  )
}
