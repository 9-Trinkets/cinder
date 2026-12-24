import { useCallback, useRef, useState } from 'react'
import * as api from '../api'
import { type PendingLine, chunkPacedLines, extractResponseLines } from './playUtils'
import type { AppendableLine } from './useTranscriptScroll'

interface UsePacedDeliveryOptions {
  appendLines: (items: AppendableLine[], behavior?: ScrollBehavior) => void
  onCommitSnapshot: (snap: api.UiSnapshot) => void
  onSetGameOver: (gameOver: boolean) => void
  refreshSnapshot: () => void
}

export function usePacedDelivery({
  appendLines,
  onCommitSnapshot,
  onSetGameOver,
  refreshSnapshot,
}: UsePacedDeliveryOptions) {
  const [movie, setMovie] = useState<api.MovieData | null>(null)
  const [movieFrame, setMovieFrame] = useState(0)
  const [pacedChunks, setPacedChunks] = useState<PendingLine[][]>([])
  const [pendingMovie, setPendingMovie] = useState<api.MovieData | null>(null)
  const pendingSnapshotRef = useRef<api.UiSnapshot | null>(null)
  const pendingNeedsRefreshRef = useRef(false)
  const pendingGameOverRef = useRef(false)

  const isPacing = pacedChunks.length > 0 || pendingMovie !== null

  function clearPacingState() {
    setPacedChunks([])
    setPendingMovie(null)
    pendingSnapshotRef.current = null
    pendingNeedsRefreshRef.current = false
    pendingGameOverRef.current = false
  }

  function clearMovie() {
    setMovie(null)
    setMovieFrame(0)
  }

  function commitPendingAfterPacing() {
    if (pendingSnapshotRef.current) {
      const snap = pendingSnapshotRef.current
      pendingSnapshotRef.current = null
      pendingNeedsRefreshRef.current = false
      onCommitSnapshot(snap)
    } else if (pendingNeedsRefreshRef.current) {
      pendingNeedsRefreshRef.current = false
      refreshSnapshot()
    }
    if (pendingGameOverRef.current) {
      pendingGameOverRef.current = false
      onSetGameOver(true)
    }
  }

  function applyCommandResponse(res: api.CommandResponse, behavior: ScrollBehavior = 'auto') {
    const responseLines = extractResponseLines(res)
    const shouldPace = Boolean(res.paced) && responseLines.length > 1
    const chunks = shouldPace
      ? chunkPacedLines(responseLines)
      : responseLines.length > 0
        ? [responseLines]
        : []
    const hasQueuedChunks = chunks.length > 1
    const gateMovie = Boolean(res.movie && responseLines.length > 0)

    if (chunks.length > 0) {
      appendLines(chunks[0], behavior)
    }

    if (hasQueuedChunks || gateMovie) {
      setPacedChunks(chunks.slice(1))
      setPendingMovie(gateMovie ? res.movie : null)
      if (res.ui_snapshot) {
        pendingSnapshotRef.current = res.ui_snapshot
        pendingNeedsRefreshRef.current = false
      } else {
        pendingSnapshotRef.current = null
        pendingNeedsRefreshRef.current = true
      }
      if (res.game_over) {
        pendingGameOverRef.current = true
      }
      return
    }

    if (res.ui_snapshot) {
      onCommitSnapshot(res.ui_snapshot)
    } else {
      refreshSnapshot()
    }
    if (res.movie) {
      setMovie(res.movie)
      setMovieFrame(0)
    }
    onSetGameOver(res.game_over)
  }

  const advancePaced = useCallback(() => {
    if (pacedChunks.length > 0) {
      const [next, ...rest] = pacedChunks
      appendLines(next, 'smooth')
      setPacedChunks(rest)
      if (rest.length === 0 && !pendingMovie) {
        commitPendingAfterPacing()
      }
      return
    }
    if (pendingMovie) {
      const nextMovie = pendingMovie
      setPendingMovie(null)
      setMovie(nextMovie)
      setMovieFrame(0)
    }
  }, [pacedChunks, pendingMovie])

  const skipPaced = useCallback(() => {
    if (pacedChunks.length > 0) {
      const allRemaining = pacedChunks.flat()
      appendLines(allRemaining, 'smooth')
      setPacedChunks([])
      if (!pendingMovie) {
        commitPendingAfterPacing()
      }
    }
  }, [pacedChunks, pendingMovie])

  function closeMovie() {
    const closedMovie = movie
    clearMovie()

    if (closedMovie && closedMovie.narrative_lines.length > 0) {
      const postLines: PendingLine[] = closedMovie.narrative_lines
        .filter(l => l.text.trim())
        .map(l => ({
          text: l.text,
          kind: l.kind,
          speaker: l.speaker,
          target: l.target,
        }))
      const chunks =
        closedMovie.paced && postLines.length > 1
          ? chunkPacedLines(postLines)
          : postLines.length > 0
            ? [postLines]
            : []
      if (chunks.length > 0) {
        appendLines(chunks[0], 'auto')
      }
      if (chunks.length > 1) {
        if (pendingSnapshotRef.current) {
          const snap = pendingSnapshotRef.current
          pendingSnapshotRef.current = null
          pendingNeedsRefreshRef.current = false
          onCommitSnapshot(snap)
        } else {
          refreshSnapshot()
        }
        setPacedChunks(chunks.slice(1))
        return
      }
    }

    if (pendingSnapshotRef.current || pendingNeedsRefreshRef.current || pendingGameOverRef.current) {
      commitPendingAfterPacing()
    } else {
      refreshSnapshot()
    }
  }

  return {
    movie,
    movieFrame,
    setMovieFrame,
    setPacedChunks,
    isPacing,
    pacedRemainingCount: pacedChunks.length,
    clearPacingState,
    clearMovie,
    applyCommandResponse,
    advancePaced,
    skipPaced,
    closeMovie,
  }
}
