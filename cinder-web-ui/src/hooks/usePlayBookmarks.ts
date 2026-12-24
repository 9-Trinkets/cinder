import * as api from '../api'
import type { MessageKey } from '../i18n/strings'
import { toErrorMessage } from '../utils/error'
import type { AppendableLine } from './useTranscriptScroll'

type Translate = (key: MessageKey, vars?: Record<string, string | number>) => string

interface UsePlayBookmarksOptions {
  token: string | null
  id: string | undefined
  t: Translate
  showToast: (message: string, variant?: 'info' | 'error') => void
  setPanelBusy: (busy: boolean) => void
  clearPacingState: () => void
  clearMovie: () => void
  replaceLines: (items: AppendableLine[]) => void
  onApplySnapshot: (snap: api.UiSnapshot) => void
  setShowMenu: (show: boolean) => void
}

export function usePlayBookmarks({
  token,
  id,
  t,
  showToast,
  setPanelBusy,
  clearPacingState,
  clearMovie,
  replaceLines,
  onApplySnapshot,
  setShowMenu,
}: UsePlayBookmarksOptions) {
  async function doCreateBookmark(label?: string): Promise<api.BookmarkInfo | null> {
    if (!token || !id) return null
    try {
      const b = await api.createBookmark(token, id, label)
      showToast(t('hud.bookmarkPlaced'), 'info')
      return b
    } catch (err: unknown) {
      showToast(toErrorMessage(err, t('hud.failedPlaceBookmark')), 'error')
      return null
    }
  }

  async function doResumeBookmark(bookmarkId: string): Promise<boolean> {
    if (!token || !id) return false
    setPanelBusy(true)
    try {
      const res = await api.resumeBookmark(token, bookmarkId)
      clearPacingState()
      clearMovie()
      replaceLines(
        res.lines.map(l => ({
          text: l.text,
          kind: l.kind as api.LineKind,
          speaker: l.speaker,
          target: l.target,
        })),
      )
      onApplySnapshot(res.snapshot)
      setShowMenu(false)
      showToast(t('hud.bookmarkReturned'), 'info')
      return true
    } catch (err: unknown) {
      showToast(toErrorMessage(err, t('hud.failedReturnBookmark')), 'error')
      return false
    } finally {
      setPanelBusy(false)
    }
  }

  async function doDeleteBookmark(bookmarkId: string): Promise<boolean> {
    if (!token) return false
    try {
      await api.deleteBookmark(token, bookmarkId)
      showToast(t('hud.bookmarkDeleted'), 'info')
      return true
    } catch (err: unknown) {
      showToast(toErrorMessage(err, t('hud.failedDeleteBookmark')), 'error')
      return false
    }
  }

  return { doCreateBookmark, doResumeBookmark, doDeleteBookmark }
}
