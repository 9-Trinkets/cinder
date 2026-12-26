import { memo, useMemo, useRef, useState, type MutableRefObject, type ReactNode, type UIEvent } from 'react'
import TranscriptLine, { type Line } from './TranscriptLine'
import RoomCard from './RoomCard'
import Skeleton from './Skeleton'
import { useI18n } from '../i18n'

type TranscriptItem =
  | {
      type: 'room_card'
      key: number
      title: string
      body?: string
    }
  | {
      type: 'line'
      key: number
      line: Line
    }

function groupTranscriptLines(lines: Line[]): TranscriptItem[] {
  const items: TranscriptItem[] = []
  for (let i = 0; i < lines.length; i++) {
    const line = lines[i]

    if (line.kind === 'heading') {
      const cleanTitle = line.text.trim()
      const nextLine = lines[i + 1]

      if (nextLine && nextLine.kind === 'narration') {
        items.push({
          type: 'room_card',
          key: line.key,
          title: cleanTitle,
          body: nextLine.text,
        })
        i++ // Advance past the paired narration
        continue
      }

      items.push({
        type: 'room_card',
        key: line.key,
        title: cleanTitle,
      })
      continue
    }

    items.push({
      type: 'line',
      key: line.key,
      line,
    })
  }
  return items
}

function useStableLabels(labels: string[]): string[] {
  const ref = useRef<string[]>([])
  if (
    ref.current.length !== labels.length ||
    labels.some((label, i) => ref.current[i] !== label)
  ) {
    ref.current = labels
  }
  return ref.current
}

const TranscriptPane = memo(function TranscriptPane({
  title,
  lines,
  busyLabel,
  gameOver,
  transcriptRef,
  bottomRef,
  onScroll,
  interactableLabels,
  historyHighlightLabels,
  channelHeaderLabel,
  overlay,
}: {
  title?: string
  lines: Line[]
  busyLabel: string | null
  gameOver: boolean
  transcriptRef: MutableRefObject<HTMLDivElement | null>
  bottomRef: MutableRefObject<HTMLDivElement | null>
  onScroll: (event: UIEvent<HTMLDivElement>) => void
  interactableLabels?: string[]
  historyHighlightLabels?: string[]
  channelHeaderLabel?: string
  /** Covers the transcript while shown, such as a transition card. */
  overlay?: ReactNode
}) {
  const { t } = useI18n()
  const [searchOpen, setSearchOpen] = useState(false)
  const [searchQuery, setSearchQuery] = useState('')

  const previousRoomLabels = useStableLabels(historyHighlightLabels ?? [])
  const mergedActiveLabels = useMemo(() => {
    const active = interactableLabels ?? []
    const history = historyHighlightLabels ?? []
    if (history.length === 0) return active
    if (active.length === 0) return history
    const merged = Array.from(new Set([...active, ...history]))
    merged.sort()
    return merged
  }, [interactableLabels, historyHighlightLabels])
  const activeRoomLabels = useStableLabels(mergedActiveLabels)

  const transcriptItems = useMemo(() => groupTranscriptLines(lines), [lines])
  const lastRoomCardIndex = useMemo(() => {
    for (let i = transcriptItems.length - 1; i >= 0; i--) {
      if (transcriptItems[i].type === 'room_card') return i
    }
    return -1
  }, [transcriptItems])

  const matchCount = searchQuery
    ? lines.filter(l => l.text.toLowerCase().includes(searchQuery.toLowerCase())).length
    : 0

  return (
    <div className="relative flex-1 flex flex-col overflow-hidden">
      {searchOpen && (
        <div className="border-b border-subtle bg-surface/95 px-4 py-2 shrink-0">
          <div className="max-w-2xl mx-auto w-full flex items-center gap-2">
            <input
              type="text"
              value={searchQuery}
              onChange={e => setSearchQuery(e.target.value)}
              placeholder={t('hud.searchTranscriptPlaceholder')}
              autoFocus
              className="flex-1 px-3 py-1.5 rounded bg-overlay border border-subtle text-text text-sm placeholder-muted focus:outline-none focus:border-pine"
            />
            {searchQuery && (
              <span className="text-xs text-muted shrink-0">{matchCount === 1 ? t('hud.matchOne', { count: matchCount }) : t('hud.matchMany', { count: matchCount })}</span>
            )}
            <button
              onClick={() => { setSearchOpen(false); setSearchQuery('') }}
              aria-label={t('hud.closeSearch')}
              className="text-muted hover:text-text text-lg leading-none cursor-pointer"
            >
              &times;
            </button>
          </div>
        </div>
      )}

      {/* Outside the scroll area, so it never covers transcript text. */}
      {!searchOpen && lines.length > 0 && (
        <div className="shrink-0 px-4 sm:px-6 pt-2">
          <div className="max-w-2xl mx-auto w-full flex justify-end">
            <button
              onClick={() => setSearchOpen(true)}
              aria-label={t('hud.search')}
              className="text-muted hover:text-text text-xs bg-surface/90 px-2.5 py-1 rounded-md border border-subtle cursor-pointer shadow-xs transition-colors"
            >
              {t('hud.search')}
            </button>
          </div>
        </div>
      )}

      <div
        ref={transcriptRef}
        onScroll={onScroll}
        aria-live="polite"
        aria-label={t('hud.transcript')}
        className="flex-1 overflow-y-auto px-4 sm:px-6 py-6"
      >
        <div className="max-w-2xl mx-auto w-full space-y-4">
          {title && (
            <header className="pb-4 border-b border-subtle/60">
              <h1 className="text-2xl sm:text-3xl font-bold font-prose text-text tracking-tight">
                {title}
              </h1>
            </header>
          )}
          {transcriptItems.map((item, idx) =>
            item.type === 'room_card' ? (
              <RoomCard
                key={item.key}
                title={item.title}
                body={item.body}
                searchQuery={searchQuery}
                interactableLabels={idx === lastRoomCardIndex ? activeRoomLabels : previousRoomLabels}
              />
            ) : (
              <TranscriptLine
                key={item.key}
                line={item.line}
                searchQuery={searchQuery}
                channelHeaderLabel={channelHeaderLabel}
                interactableLabels={idx > lastRoomCardIndex ? activeRoomLabels : previousRoomLabels}
              />
            ),
          )}
          {busyLabel && lines.length === 0 && <Skeleton lines={4} className="mb-2" />}
          {busyLabel && (
            <div className="flex items-center gap-2.5 py-3 text-muted text-sm font-serif italic tracking-wide">
              <span className="inline-block w-1.5 h-1.5 rounded-full bg-accent/70 animate-pulse" />
              <span>{busyLabel}</span>
            </div>
          )}
          {gameOver && (
            <p className="text-love font-semibold text-center pt-4">{t('hud.theEnd')}</p>
          )}
          <div ref={bottomRef} />
        </div>
      </div>
      {overlay}
    </div>
  )
})

export default TranscriptPane
