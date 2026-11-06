import { memo, type CSSProperties } from 'react'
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

type SegmentKind = 'plain' | 'match' | 'crafted' | 'interactable'

type TextSegment = {
  text: string
  kind: SegmentKind
}

type LabelHighlight = {
  label: string
  kind: Exclude<SegmentKind, 'plain' | 'match'>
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
  highlights: LabelHighlight[],
): TextSegment[] {
  if (segment.kind !== 'plain' || highlights.length === 0) return [segment]

  let earliestIndex = -1
  let matched: LabelHighlight | null = null
  const lower = segment.text.toLowerCase()
  for (const highlight of highlights) {
    if (!highlight.label) continue
    const idx = findLabelIndex(segment.text, lower, highlight.label)
    if (
      idx !== -1 &&
      (earliestIndex === -1 ||
        idx < earliestIndex ||
        (idx === earliestIndex && matched !== null && highlight.label.length > matched.label.length))
    ) {
      earliestIndex = idx
      matched = highlight
    }
  }
  if (matched === null || earliestIndex === -1) return [segment]

  const parts: TextSegment[] = []
  if (earliestIndex > 0) {
    parts.push(
      ...splitSegmentByLabels(
        { text: segment.text.slice(0, earliestIndex), kind: 'plain' },
        highlights,
      ),
    )
  }
  parts.push({
    text: segment.text.slice(earliestIndex, earliestIndex + matched.label.length),
    kind: matched.kind,
  })
  const rest = segment.text.slice(earliestIndex + matched.label.length)
  if (rest) {
    parts.push(...splitSegmentByLabels({ text: rest, kind: 'plain' }, highlights))
  }
  return parts
}

export function extractOccupantLabels(text: string): string[] {
  const occupantPattern = /(?:Here with you|People here|Your party|這裡的人)[：:]\s*([^.\n。]+)/gi
  const labels: string[] = []
  let match: RegExpExecArray | null
  while ((match = occupantPattern.exec(text)) !== null) {
    const listStr = match[1].trim()
    const items = listStr.split(/,\s*|，\s*/)
    for (const item of items) {
      const cleaned = item
        .replace(/\s*\(.*?\)/g, '')
        .replace(/\s*（.*?）/g, '')
        .replace(/\s*[×xX]\s*\d+/g, '')
        .trim()
      if (cleaned) {
        labels.push(cleaned)
      }
    }
  }
  return labels
}

export function HighlightedText({
  text,
  query,
  craftedLabels = [],
  interactableLabels = [],
}: {
  text: string
  query: string
  craftedLabels?: string[]
  interactableLabels?: string[]
}) {
  const occupantLabels = extractOccupantLabels(text)
  const allInteractable = occupantLabels.length > 0
    ? Array.from(new Set([...interactableLabels, ...occupantLabels]))
    : interactableLabels

  const highlights: LabelHighlight[] = [
    ...craftedLabels.map(label => ({ label, kind: 'crafted' as const })),
    ...allInteractable.map(label => ({ label, kind: 'interactable' as const })),
  ]
  const parts = splitByQuery(text, query).flatMap(part =>
    splitSegmentByLabels(part, highlights),
  )

  return (
    <>
      {parts.map((part, i) => {
        if (part.kind === 'match') {
          return <mark key={i} className="bg-gold/30 text-text rounded px-0.5">{part.text}</mark>
        }
        if (part.kind === 'crafted') {
          return <span key={i} className="font-medium" style={{ color: 'var(--color-crafted-highlight)' }}>{part.text}</span>
        }
        if (part.kind === 'interactable') {
          return <span key={i} className="font-medium" style={{ color: 'var(--color-crafted-highlight)' }}>{part.text}</span>
        }
        return <span key={i}>{part.text}</span>
      })}
    </>
  )
}

// A spoken line: `Name: text`, `Name (to Other): text`, or the full-width forms.
const DIALOGUE_PATTERN =
  /^([\p{L}][\p{L}\p{N}_\s.'-]{0,63}?)(?:\s*(?:\(\s*(?:to\s+)?([^)]+)\)|（\s*(?:對\s*)?([^）]+)）))?\s*[:：]\s*(.*)$/su

const MATCHING_PAIRS: [string, string][] = [
  ['「', '」'],
  ['『', '』'],
  ['“', '”'],
  ['‘', '’'],
  ['«', '»'],
  ['‹', '›'],
]

function stripSingleOuterQuote(text: string): string {
  const trimmed = text.trim()
  if (trimmed.length < 2) return trimmed

  // Check matching asymmetric pairs
  for (const [open, close] of MATCHING_PAIRS) {
    if (trimmed.startsWith(open) && trimmed.endsWith(close)) {
      let depth = 0
      let closedEarly = false
      const chars = Array.from(trimmed)
      for (let i = 0; i < chars.length; i++) {
        const c = chars[i]
        if (c === open) {
          depth++
        } else if (c === close) {
          depth--
          if (depth === 0 && i < chars.length - 1) {
            closedEarly = true
            break
          }
        }
      }
      if (!closedEarly && depth === 0) {
        return chars.slice(1, -1).join('').trim()
      }
    }
  }

  // Check symmetric quotes (", ')
  for (const quote of ['"', "'"]) {
    if (trimmed.startsWith(quote) && trimmed.endsWith(quote)) {
      const chars = Array.from(trimmed)
      let count = 0
      for (const c of chars) {
        if (c === quote) count++
      }
      if (count === 2) {
        return chars.slice(1, -1).join('').trim()
      }
    }
  }

  return trimmed
}

export function stripOuterQuotes(text: string): string {
  let current = text.trim()
  for (let i = 0; i < 3; i++) {
    const next = stripSingleOuterQuote(current)
    if (next === current) break
    current = next
  }
  return current
}

// A single narration line that holds several paragraphs is shown paragraph by
// paragraph, so that a spoken paragraph still gets the speech style.
function paragraphsWithSpeech(line: Line): string[] | null {
  if (line.kind !== 'narration' || !/\n\s*\n/.test(line.text)) return null
  const paragraphs = line.text.split(/\n\s*\n/).map(p => p.trim()).filter(Boolean)
  if (paragraphs.length < 2) return null
  return paragraphs.some(p => DIALOGUE_PATTERN.test(p)) ? paragraphs : null
}

const TranscriptLine = memo(function TranscriptLine({
  line,
  searchQuery,
  craftedLabels,
  interactableLabels,
  channelHeaderLabel,
}: {
  line: Line
  searchQuery?: string
  craftedLabels?: string[]
  interactableLabels?: string[]
  channelHeaderLabel?: string
}) {
  const { t } = useI18n()

  const paragraphs = paragraphsWithSpeech(line)
  if (paragraphs) {
    return (
      <>
        {paragraphs.map((text, index) => (
          <TranscriptLine
            key={index}
            line={{ ...line, text }}
            searchQuery={searchQuery}
            craftedLabels={craftedLabels}
            interactableLabels={interactableLabels}
            channelHeaderLabel={channelHeaderLabel}
          />
        ))}
      </>
    )
  }

  // 1. Room Transition Banner (Heading)
  if (line.kind === 'heading') {
    const cleanHeading = line.text.replace(/^==\s*|\s*==$/g, '').trim()
    return (
      <div className="pt-8 pb-3 my-2">
        <div className="flex items-center gap-2 mb-1.5">
          <span className="text-[10px] font-mono uppercase tracking-widest text-muted">
            {t('hud.location')}
          </span>
        </div>
        <h2 className="text-xl sm:text-2xl font-bold font-prose text-text tracking-tight">
          <HighlightedText
            text={cleanHeading}
            query={searchQuery ?? ''}
            craftedLabels={[]}
            interactableLabels={[]}
          />
        </h2>
        <div className="h-px bg-gradient-to-r from-subtle/90 via-subtle/40 to-transparent mt-3" />
      </div>
    )
  }

  // 2. Channel / Handler Comms
  if (line.kind === 'channel') {
    const match = line.text.match(/^([^:：(（]+?)(?:\s*[(（]\s*(?:to\s+|對\s*)?([^)）]+)[)）])?\s*[:：]\s*(.*)$/s)
    const speaker = match ? match[1].trim() : t('hud.comms')
    const target = match?.[2]?.trim()
    const content = match ? match[3].trim() : line.text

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
            text={stripOuterQuotes(content)}
            query={searchQuery ?? ''}
            craftedLabels={craftedLabels ?? []}
            interactableLabels={[]}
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
            craftedLabels={craftedLabels ?? []}
            interactableLabels={interactableLabels ?? []}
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
          craftedLabels={craftedLabels ?? []}
          interactableLabels={interactableLabels ?? []}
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
          craftedLabels={craftedLabels ?? []}
          interactableLabels={interactableLabels ?? []}
        />
      </div>
    )
  }

  // 6. In-Room Character Dialogue (strictly typed kind === 'speech' or structured speaker)
  if (line.kind === 'speech' || line.speaker) {
    let speaker = line.speaker?.trim()
    let target = line.target?.trim()
    let speech = line.text

    if (!speaker) {
      const dialogueMatch = speech.match(DIALOGUE_PATTERN)
      if (dialogueMatch) {
        speaker = dialogueMatch[1].trim()
        target = (dialogueMatch[2] || dialogueMatch[3])?.trim()
        speech = dialogueMatch[4].trim()
      }
    }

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
            text={stripOuterQuotes(speech)}
            query={searchQuery ?? ''}
            craftedLabels={craftedLabels ?? []}
            interactableLabels={interactableLabels ?? []}
          />
        </div>
      </div>
    )
  }

  // 7. Standard Sensory Narration
  return (
    <div className="whitespace-pre-wrap text-base leading-[1.8] py-1 text-text font-prose">
      <HighlightedText
        text={line.text}
        query={searchQuery ?? ''}
        craftedLabels={craftedLabels ?? []}
        interactableLabels={interactableLabels ?? []}
      />
    </div>
  )
})

export default TranscriptLine
