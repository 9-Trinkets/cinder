import { Fragment, memo } from 'react'
import type { LineKind } from '../api'
import { useI18n } from '../i18n'

export type { LineKind }

export interface Line {
  text: string
  key: number
  kind: LineKind
  speaker?: string
  target?: string
}

type SegmentKind = 'plain' | 'match' | 'interactable'

type TextSegment = {
  text: string
  kind: SegmentKind
}

type Emphasis = 'normal' | 'bold' | 'italic'

type StyledSpan = {
  text: string
  emphasis: Emphasis
}

// Matches **bold** or *italic* without crossing newlines or matching lone/spaced asterisks (e.g. `2 * 3`).
const INLINE_EMPHASIS_RE = /\*\*([^\s*](?:[^\n*]*[^\s*])?)\*\*|\*([^\s*](?:[^\n*]*[^\s*])?)\*/g

function parseInlineEmphasis(text: string): StyledSpan[] {
  if (!text.includes('*')) return [{ text, emphasis: 'normal' }]

  const spans: StyledSpan[] = []
  let lastIdx = 0
  INLINE_EMPHASIS_RE.lastIndex = 0
  let match: RegExpExecArray | null

  while ((match = INLINE_EMPHASIS_RE.exec(text)) !== null) {
    if (match.index > lastIdx) {
      spans.push({ text: text.slice(lastIdx, match.index), emphasis: 'normal' })
    }
    if (match[1] !== undefined) {
      spans.push({ text: match[1], emphasis: 'bold' })
    } else if (match[2] !== undefined) {
      spans.push({ text: match[2], emphasis: 'italic' })
    }
    lastIdx = match.index + match[0].length
  }

  if (lastIdx < text.length) {
    spans.push({ text: text.slice(lastIdx), emphasis: 'normal' })
  }
  return spans.length > 0 ? spans : [{ text, emphasis: 'normal' }]
}

function splitByQuery(text: string, query: string): TextSegment[] {
  if (!query) return [{ text, kind: 'plain' }]

  const lower = text.toLowerCase()
  const qLower = query.toLowerCase()
  const parts: TextSegment[] = []
  let lastIdx = 0

  let idx = lower.indexOf(qLower, lastIdx)
  while (idx !== -1) {
    if (idx > lastIdx) {
      parts.push({ text: text.slice(lastIdx, idx), kind: 'plain' })
    }
    parts.push({ text: text.slice(idx, idx + query.length), kind: 'match' })
    lastIdx = idx + query.length
    idx = lower.indexOf(qLower, lastIdx)
  }
  if (lastIdx < text.length) {
    parts.push({ text: text.slice(lastIdx), kind: 'plain' })
  }
  return parts
}

function isWordChar(char: string | undefined): boolean {
  if (!char) return false
  return /[a-zA-Z0-9_]/.test(char)
}

function findLabelIndex(text: string, lowerText: string, label: string): number {
  const labelLower = label.toLowerCase()
  const labelLen = label.length
  if (labelLen === 0) return -1

  const checkStartBoundary = isWordChar(label[0])
  const checkEndBoundary = isWordChar(label[labelLen - 1])

  let startPos = 0
  while (startPos <= text.length - labelLen) {
    const idx = lowerText.indexOf(labelLower, startPos)
    if (idx === -1) return -1

    const startOk = !checkStartBoundary || idx === 0 || !isWordChar(text[idx - 1])
    const endOk = !checkEndBoundary || idx + labelLen === text.length || !isWordChar(text[idx + labelLen])

    if (startOk && endOk) {
      return idx
    }

    startPos = idx + 1
  }

  return -1
}

function splitSegmentByLabels(
  segment: TextSegment,
  labels: string[],
): TextSegment[] {
  if (segment.kind !== 'plain' || labels.length === 0) return [segment]

  let earliestIndex = -1
  let matchedLabel: string | null = null
  const lower = segment.text.toLowerCase()
  for (const label of labels) {
    if (!label) continue
    const idx = findLabelIndex(segment.text, lower, label)
    if (
      idx !== -1 &&
      (earliestIndex === -1 ||
        idx < earliestIndex ||
        (idx === earliestIndex && matchedLabel !== null && label.length > matchedLabel.length))
    ) {
      earliestIndex = idx
      matchedLabel = label
    }
  }
  if (matchedLabel === null || earliestIndex === -1) return [segment]

  const parts: TextSegment[] = []
  if (earliestIndex > 0) {
    parts.push(
      ...splitSegmentByLabels(
        { text: segment.text.slice(0, earliestIndex), kind: 'plain' },
        labels,
      ),
    )
  }
  parts.push({
    text: segment.text.slice(earliestIndex, earliestIndex + matchedLabel.length),
    kind: 'interactable',
  })
  const rest = segment.text.slice(earliestIndex + matchedLabel.length)
  if (rest) {
    parts.push(...splitSegmentByLabels({ text: rest, kind: 'plain' }, labels))
  }
  return parts
}

export function HighlightedText({
  text,
  query,
  interactableLabels = [],
  allowEmphasis = true,
}: {
  text: string
  query: string
  interactableLabels?: string[]
  allowEmphasis?: boolean
}) {
  const spans = allowEmphasis
    ? parseInlineEmphasis(text)
    : [{ text, emphasis: 'normal' as const }]

  return (
    <>
      {spans.map((span, spanIdx) => {
        const parts = splitByQuery(span.text, query).flatMap(part =>
          splitSegmentByLabels(part, interactableLabels),
        )
        const content = parts.map((part, i) => {
          if (part.kind === 'match') {
            return <mark key={i} className="bg-gold/30 text-text rounded px-0.5">{part.text}</mark>
          }
          if (part.kind === 'interactable') {
            return <span key={i} className="font-medium" style={{ color: 'var(--color-crafted-highlight)' }}>{part.text}</span>
          }
          return <span key={i}>{part.text}</span>
        })

        if (span.emphasis === 'bold') {
          return <strong key={spanIdx} className="font-semibold text-text">{content}</strong>
        }
        if (span.emphasis === 'italic') {
          return <em key={spanIdx} className="italic">{content}</em>
        }
        return <Fragment key={spanIdx}>{content}</Fragment>
      })}
    </>
  )
}

const TranscriptLine = memo(function TranscriptLine({
  line,
  searchQuery,
  channelHeaderLabel,
}: {
  line: Line
  searchQuery?: string
  channelHeaderLabel?: string
}) {
  const { t } = useI18n()

  // 1. Room Transition Banner (Heading)
  if (line.kind === 'heading') {
    return (
      <div className="pt-8 pb-3 my-2">
        <div className="flex items-center gap-2 mb-1.5">
          <span className="text-[10px] font-mono uppercase tracking-widest text-muted">
            {t('hud.location')}
          </span>
        </div>
        <h2 className="text-xl sm:text-2xl font-bold font-prose text-text tracking-tight">
          <HighlightedText
            text={line.text.trim()}
            query={searchQuery ?? ''}
            allowEmphasis={false}
          />
        </h2>
        <div className="h-px bg-gradient-to-r from-subtle/90 via-subtle/40 to-transparent mt-3" />
      </div>
    )
  }

  // 2. Channel / Handler Comms
  if (line.kind === 'channel') {
    const speaker = line.speaker?.trim() || t('hud.comms')
    const target = line.target?.trim()

    return (
      <div className="my-3.5 pl-4 border-l-2 border-rose/60 font-prose">
        <span className="font-mono text-[10px] font-semibold tracking-widest uppercase text-rose block mb-1">
          {channelHeaderLabel
            ? channelHeaderLabel.replace('{speaker}', speaker)
            : t('hud.dispatch', { speaker })}
          {target && (
            <span className="ml-2 font-prose normal-case tracking-normal italic text-muted">
              {t('hud.toTarget', { target })}
            </span>
          )}
        </span>
        <div className="text-text text-base leading-[1.8] italic">
          <HighlightedText
            text={line.text}
            query={searchQuery ?? ''}
          />
        </div>
      </div>
    )
  }

  // 3. Player Command Echo
  if (line.kind === 'player') {
    const rawText = line.text.startsWith('>') ? line.text.slice(1).trim() : line.text
    return (
      <div className="my-2 py-0.5 font-mono text-xs text-muted/80 flex items-center gap-2">
        <span className="text-muted/40 select-none font-bold" aria-hidden="true">&rsaquo;</span>
        <span className="font-medium text-foam/90">
          <HighlightedText
            text={rawText}
            query={searchQuery ?? ''}
            allowEmphasis={false}
          />
        </span>
      </div>
    )
  }

  // 4. System / Teaching Line
  if (line.kind === 'system') {
    return (
      <div
        className="my-2 pl-3 py-1 border-l border-crt-glow/40 text-xs font-mono"
        style={{ color: 'var(--color-crt-glow)' }}
      >
        <HighlightedText
          text={line.text}
          query={searchQuery ?? ''}
        />
      </div>
    )
  }

  // 5. Error Feedback
  if (line.kind === 'error') {
    return (
      <div className="py-1 text-base leading-[1.8] text-muted font-prose italic">
        <HighlightedText
          text={line.text}
          query={searchQuery ?? ''}
        />
      </div>
    )
  }

  // 6. Written Note / Letter / Diary Excerpt
  if (line.kind === 'note') {
    const header = line.speaker?.trim()
    return (
      <div className="my-4 px-5 py-3.5 rounded-xl bg-overlay/50 border border-gold/25 border-l-2 border-l-gold/75 font-prose shadow-sm">
        {header && (
          <span className="font-mono text-[10px] font-semibold tracking-widest uppercase text-gold/90 block mb-1.5">
            {header}
          </span>
        )}
        <div className="whitespace-pre-wrap text-text/95 text-base leading-[1.8] italic">
          <HighlightedText
            text={line.text}
            query={searchQuery ?? ''}
          />
        </div>
      </div>
    )
  }

  // 7. In-Room Character Dialogue (strictly typed kind === 'speech' or structured speaker)
  if (line.kind === 'speech' || line.speaker) {
    const speaker = line.speaker?.trim()
    const target = line.target?.trim()

    return (
      <div className="my-3.5 pl-4 border-l-2 border-pine/60 font-prose">
        <div className="flex items-baseline gap-1.5 mb-1">
          {speaker && (
            <span className="font-mono text-[10px] font-semibold tracking-widest uppercase text-foam">
              {speaker}
            </span>
          )}
          {target && (
            <span className="font-prose text-xs text-muted italic">
              {t('hud.toTarget', { target })}
            </span>
          )}
        </div>
        <div className="whitespace-pre-wrap text-text text-base leading-[1.8]">
          <HighlightedText
            text={line.text}
            query={searchQuery ?? ''}
          />
        </div>
      </div>
    )
  }

  // 8. Standard Sensory Narration
  return (
    <div className="whitespace-pre-wrap text-base leading-[1.8] py-1 text-text font-prose">
      <HighlightedText
        text={line.text}
        query={searchQuery ?? ''}
      />
    </div>
  )
})

export default TranscriptLine
