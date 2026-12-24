import { useCallback, useEffect, useRef, useState } from 'react'
import * as api from '../api'
import type { Line } from '../components/TranscriptLine'

export type AppendableLine = {
  text: string
  kind: api.LineKind
  speaker?: string
  target?: string
}

export function useTranscriptScroll(busyLabel: string | null) {
  const [lines, setLines] = useState<Line[]>([])
  const bottomRef = useRef<HTMLDivElement>(null)
  const transcriptRef = useRef<HTMLDivElement>(null)
  const nextKey = useRef(1)
  const autoScrollRef = useRef(true)
  const scrollBehaviorRef = useRef<ScrollBehavior>('auto')
  const lastProgrammaticScrollRef = useRef(0)

  const queueScroll = useCallback((behavior: ScrollBehavior) => {
    scrollBehaviorRef.current = behavior
  }, [])

  const allocateKey = useCallback(() => nextKey.current++, [])

  const appendLines = useCallback(
    (items: AppendableLine[], behavior: ScrollBehavior = 'auto') => {
      if (items.length === 0) return
      if (behavior === 'smooth') {
        autoScrollRef.current = true
      }
      queueScroll(behavior)
      setLines(prev => [
        ...prev,
        ...items.map(item => ({
          text: item.text,
          kind: item.kind,
          speaker: item.speaker,
          target: item.target,
          key: nextKey.current++,
        })),
      ])
    },
    [queueScroll],
  )

  const replaceLines = useCallback((items: AppendableLine[]) => {
    setLines(
      items.map(item => ({
        text: item.text,
        kind: item.kind,
        speaker: item.speaker,
        target: item.target,
        key: nextKey.current++,
      })),
    )
  }, [])

  const handleTranscriptScroll = useCallback((e: React.UIEvent<HTMLDivElement>) => {
    if (Date.now() - lastProgrammaticScrollRef.current < 600) return
    const el = e.currentTarget
    const distanceFromBottom = el.scrollHeight - el.scrollTop - el.clientHeight
    autoScrollRef.current = distanceFromBottom < 80
  }, [])

  useEffect(() => {
    if (!autoScrollRef.current) return
    const behavior = scrollBehaviorRef.current
    lastProgrammaticScrollRef.current = Date.now()

    const doScroll = () => {
      if (behavior === 'smooth') {
        bottomRef.current?.scrollIntoView({ behavior: 'smooth' })
      } else if (transcriptRef.current) {
        transcriptRef.current.scrollTop = transcriptRef.current.scrollHeight
      } else {
        bottomRef.current?.scrollIntoView()
      }
    }

    doScroll()
    scrollBehaviorRef.current = 'auto'

    const rafId = requestAnimationFrame(() => {
      if (autoScrollRef.current) {
        doScroll()
      }
    })
    const timer = setTimeout(() => {
      if (autoScrollRef.current) {
        doScroll()
      }
    }, 120)

    return () => {
      cancelAnimationFrame(rafId)
      clearTimeout(timer)
    }
  }, [lines, busyLabel])

  return {
    lines,
    setLines,
    bottomRef,
    transcriptRef,
    autoScrollRef,
    allocateKey,
    queueScroll,
    appendLines,
    replaceLines,
    handleTranscriptScroll,
  }
}
