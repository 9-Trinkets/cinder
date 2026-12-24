import { useEffect, useRef } from 'react'
import * as api from '../api'
import type { Line } from '../components/TranscriptLine'
import type { MessageKey } from '../i18n/strings'
import { toErrorMessage } from '../utils/error'
import { type PendingLine, chunkPacedLines } from './playUtils'

type Translate = (key: MessageKey, vars?: Record<string, string | number>) => string

export type PlayLocationState = {
  title?: string
  intro_text?: string
  intro_lines?: api.NarrativeLine[]
  intro_paced?: boolean
} | null

interface UsePlayBootstrapOptions {
  token: string | null
  id: string | undefined
  playState: PlayLocationState
  t: Translate
  showToast: (message: string, variant?: 'info' | 'error') => void
  allocateKey: () => number
  setLines: React.Dispatch<React.SetStateAction<Line[]>>
  setPacedChunks: React.Dispatch<React.SetStateAction<PendingLine[][]>>
  setInitializing: (initializing: boolean) => void
  onApplySnapshot: (snap: api.UiSnapshot) => void
  applyCommandResponse: (res: api.CommandResponse, behavior?: ScrollBehavior) => void
}

function toPendingLines(raw: api.NarrativeLine[]): PendingLine[] {
  return raw
    .filter(line => line.text.trim())
    .map(line => ({
      text: line.text,
      kind: line.kind,
      speaker: line.speaker,
      target: line.target,
    }))
}

export function usePlayBootstrap({
  token,
  id,
  playState,
  t,
  showToast,
  allocateKey,
  setLines,
  setPacedChunks,
  setInitializing,
  onApplySnapshot,
  applyCommandResponse,
}: UsePlayBootstrapOptions) {
  const initialized = useRef(false)

  useEffect(() => {
    if (initialized.current || !token || !id) return
    initialized.current = true
    setInitializing(true)

    const titleEntries: Line[] = []
    if (playState?.title) {
      titleEntries.push({ text: `== ${playState.title} ==`, kind: 'heading', key: allocateKey() })
    }
    setLines(titleEntries)

    const hydrateLines = (pending: PendingLine[], shouldPace: boolean): boolean => {
      if (shouldPace && pending.length > 1) {
        const chunks = chunkPacedLines(pending)
        if (chunks.length > 1) {
          setLines([
            ...titleEntries,
            ...chunks[0].map(line => ({ ...line, key: allocateKey() })),
          ])
          setPacedChunks(chunks.slice(1))
          return true
        }
      }
      setLines([
        ...titleEntries,
        ...pending.map(line => ({ ...line, key: allocateKey() })),
      ])
      return false
    }

    api
      .fetchPlayUi(token, id)
      .then(onApplySnapshot)
      .catch(() => {})

    api
      .fetchTranscript(token, id)
      .then(transcript => {
        if (transcript.length > 0) {
          const pending = toPendingLines(transcript)
          const shouldPaceIntro =
            Boolean(playState?.intro_paced) && !pending.some(line => line.kind === 'player')
          hydrateLines(pending, shouldPaceIntro)
          setInitializing(false)
          return false
        }
        if (playState?.intro_lines && playState.intro_lines.length > 0) {
          const pending = toPendingLines(playState.intro_lines)
          if (hydrateLines(pending, Boolean(playState.intro_paced))) {
            setInitializing(false)
            return false
          }
        } else if (playState?.intro_text) {
          setLines([
            ...titleEntries,
            ...playState.intro_text
              .split(/\n\s*\n/)
              .map(paragraph => paragraph.trim())
              .filter(Boolean)
              .map(paragraph => ({
                text: paragraph,
                kind: 'narration' as const,
                key: allocateKey(),
              })),
          ])
        }
        return true
      })
      .catch(() => true)
      .then(shouldLook => {
        if (!shouldLook) return
        api
          .runCommand(token, id, 'look')
          .then(res => {
            applyCommandResponse(res, 'auto')
          })
          .catch(err => {
            showToast(toErrorMessage(err, t('hud.failedToLoad')), 'error')
          })
          .finally(() => setInitializing(false))
      })
  }, [token, id])
}
