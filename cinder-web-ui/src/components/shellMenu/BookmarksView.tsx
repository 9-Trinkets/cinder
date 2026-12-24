import { useEffect, useState } from 'react'
import Modal from '../Modal'
import Button from '../Button'
import ConfirmDialog from '../ConfirmDialog'
import * as api from '../../api'
import type { BookmarkInfo, UiSnapshot } from '../../api'
import type { MenuView } from '../../hooks/playUtils'
import { formatClockLabel, useI18n } from '../../i18n'
import { MenuBackButton } from './MenuViews'

function fmtBookmarkDate(s: string): string {
  const d = new Date(s)
  if (!isNaN(d.getTime())) return d.toLocaleString()
  return s
}

export interface BookmarksViewProps {
  playId?: string
  token?: string
  t: UiSnapshot['ui_text']
  onViewChange: (v: MenuView) => void
  onClose: () => void
  onCreateBookmark?: (label?: string) => Promise<BookmarkInfo | null>
  onResumeBookmark?: (bookmarkId: string) => Promise<boolean>
  onDeleteBookmark?: (bookmarkId: string) => Promise<boolean>
  busy: boolean
}

export function BookmarksView({
  playId,
  token,
  t,
  onViewChange,
  onClose,
  onCreateBookmark,
  onResumeBookmark,
  onDeleteBookmark,
  busy,
}: BookmarksViewProps) {
  const { t: i18n, locale } = useI18n()
  const [bookmarks, setBookmarks] = useState<BookmarkInfo[]>([])
  const [loading, setLoading] = useState(true)
  const [creating, setCreating] = useState(false)
  const [actionBusy, setActionBusy] = useState(false)
  const [confirmResumeId, setConfirmResumeId] = useState<string | null>(null)
  const [confirmDeleteId, setConfirmDeleteId] = useState<string | null>(null)

  useEffect(() => {
    if (!token || !playId) {
      setLoading(false)
      return
    }
    let active = true
    setLoading(true)
    api
      .listGameBookmarks(token, playId, locale)
      .then(items => {
        if (active) setBookmarks(items)
      })
      .catch(() => {})
      .finally(() => {
        if (active) setLoading(false)
      })
    return () => {
      active = false
    }
  }, [token, playId, locale])

  async function handleCreate() {
    if (!onCreateBookmark || creating || busy || actionBusy) return
    setCreating(true)
    try {
      const created = await onCreateBookmark()
      if (created) {
        setBookmarks(prev => [created, ...prev])
      }
    } finally {
      setCreating(false)
    }
  }

  async function handleResume(bookmarkId: string) {
    if (!onResumeBookmark || actionBusy) return
    setActionBusy(true)
    try {
      const ok = await onResumeBookmark(bookmarkId)
      if (ok) {
        setConfirmResumeId(null)
        onClose()
      }
    } finally {
      setActionBusy(false)
    }
  }

  async function handleDelete(bookmarkId: string) {
    if (!onDeleteBookmark || actionBusy) return
    setActionBusy(true)
    try {
      const ok = await onDeleteBookmark(bookmarkId)
      if (ok) {
        setBookmarks(prev => prev.filter(b => b.id !== bookmarkId))
        setConfirmDeleteId(null)
      }
    } finally {
      setActionBusy(false)
    }
  }

  return (
    <Modal title={(t.bookmark_modal_title as string) || i18n('hud.bookmarks')} onClose={onClose}>
      <MenuBackButton onClick={() => onViewChange('main')} />

      <div className="mb-4">
        <Button
          variant="primary"
          size="sm"
          type="button"
          onClick={handleCreate}
          disabled={creating || busy || actionBusy || !onCreateBookmark}
          className="w-full py-2 text-xs font-semibold tracking-wide cursor-pointer flex items-center justify-center gap-1.5"
        >
          {creating
            ? i18n('hud.placingBookmark')
            : (t.create_bookmark_label as string) || i18n('hud.createBookmark')}
        </Button>
      </div>

      {loading ? (
        <div className="py-6 text-center text-xs text-muted">{i18n('hud.loadingBookmarks')}</div>
      ) : bookmarks.length === 0 ? (
        <p className="border-y border-subtle/40 py-6 text-center text-xs text-muted">
          {(t.bookmark_empty as string) || i18n('hud.noBookmarksTap')}
        </p>
      ) : (
        <div className="divide-y divide-subtle/40 border-t border-b border-subtle/40 max-h-72 overflow-y-auto">
          {bookmarks.map(b => (
            <div key={b.id} className="py-3 px-1 flex items-center justify-between gap-3 group">
              <div className="min-w-0 flex-1">
                <div className="flex items-center gap-2">
                  <span className="text-sm font-medium text-text truncate">
                    {b.current_room_name || i18n('hud.bookmark')}
                  </span>
                  {b.day_number !== null && b.day_number !== undefined && (
                    <span className="text-[10px] font-mono uppercase tracking-wider text-foam bg-pine/15 px-1.5 py-0.5 rounded border border-pine/30">
                      {i18n('hud.day', { day: b.day_number })}
                    </span>
                  )}
                </div>
                <p className="text-xs text-muted mt-0.5 truncate">
                  {[
                    b.turn_number !== null && b.turn_number !== undefined
                      ? i18n('hud.turnN', { n: b.turn_number })
                      : null,
                    formatClockLabel(b.time_label, locale),
                    fmtBookmarkDate(b.created_at),
                  ]
                    .filter(Boolean)
                    .join(' • ')}
                </p>
              </div>
              <div className="flex items-center gap-1.5 shrink-0">
                <button
                  type="button"
                  onClick={() => setConfirmResumeId(b.id)}
                  disabled={busy || actionBusy}
                  className="px-2.5 py-1 text-xs font-semibold rounded text-foam hover:bg-pine/20 border border-pine/30 transition-colors cursor-pointer"
                >
                  {i18n('hud.returnTo')}
                </button>
                <button
                  type="button"
                  onClick={() => setConfirmDeleteId(b.id)}
                  disabled={busy || actionBusy}
                  className="px-2 py-1 text-xs rounded text-muted hover:text-love transition-colors cursor-pointer"
                  title={i18n('hud.deleteBookmarkTitle')}
                >
                  ✕
                </button>
              </div>
            </div>
          ))}
        </div>
      )}

      {confirmResumeId && (
        <ConfirmDialog
          title={i18n('hud.confirmResumeTitle')}
          message={i18n('hud.confirmResumeMessage')}
          confirmLabel={i18n('hud.confirmReturnLabel')}
          onConfirm={() => handleResume(confirmResumeId)}
          onCancel={() => setConfirmResumeId(null)}
        />
      )}

      {confirmDeleteId && (
        <ConfirmDialog
          title={i18n('hud.confirmDeleteBookmarkTitle')}
          message={i18n('hud.confirmDeleteBookmarkMessage')}
          confirmLabel={i18n('hud.confirmDeleteLabel')}
          onConfirm={() => handleDelete(confirmDeleteId)}
          onCancel={() => setConfirmDeleteId(null)}
        />
      )}
    </Modal>
  )
}
