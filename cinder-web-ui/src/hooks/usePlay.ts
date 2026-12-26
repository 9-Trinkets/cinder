import { useCallback, useEffect, useState, useRef, type FormEvent } from 'react'
import { useParams, useLocation } from 'react-router-dom'
import { useAuth } from '../auth'
import * as api from '../api'
import { useToast } from '../components/Toast'
import { useI18n } from '../i18n'
import { useNpcTicks } from './useNpcTicks'
import { toErrorMessage } from '../utils/error'
import type { Line } from '../components/TranscriptLine'
import { type MenuView, type QuickPanel, findPanelConfig } from './playUtils'
import { useTranscriptScroll } from './useTranscriptScroll'
import { usePacedDelivery } from './usePacedDelivery'
import { usePlayBookmarks } from './usePlayBookmarks'
import { type PlayLocationState, usePlayBootstrap } from './usePlayBootstrap'

export type { MenuView }

export function usePlay() {
  const { id } = useParams<{ id: string }>()
  const { token, logout } = useAuth()
  const { showToast } = useToast()
  const { t } = useI18n()
  const location = useLocation()
  const playState = location.state as PlayLocationState

  const [input, setInput] = useState('')
  const [gameOver, setGameOver] = useState(false)
  const [initializing, setInitializing] = useState(false)
  const [commandPending, setCommandPending] = useState(false)
  const [panelBusy, setPanelBusy] = useState(false)
  const [tickGenerating, setTickGenerating] = useState(false)
  const [tickSpeaker, setTickSpeaker] = useState<string | null>(null)
  const [showMenu, setShowMenu] = useState(false)
  const [quickPanel, setQuickPanel] = useState<QuickPanel>(null)
  const [activeMenu, setActiveMenu] = useState<api.ActiveMenuData | null>(null)
  const [menuSelections, setMenuSelections] = useState<Set<string>>(new Set())
  const [menuView, setMenuView] = useState<MenuView>('main')
  const [uiSnapshot, setUiSnapshot] = useState<api.UiSnapshot | null>(null)
  const [atSuggestions, setAtSuggestions] = useState<api.MenuOptionItem[] | null>(null)
  const [documentVisible, setDocumentVisible] = useState(document.visibilityState === 'visible')
  const [showExitConfirm, setShowExitConfirm] = useState(false)
  const [transitionError, setTransitionError] = useState<string | null>(null)

  const inputRef = useRef<HTMLInputElement>(null)
  const refreshInFlightRef = useRef(false)
  const refreshQueuedRef = useRef(false)
  const transitionInFlightRef = useRef<number | null>(null)
  const commandHistoryRef = useRef<string[]>([])
  const historyIndexRef = useRef<number | null>(null)
  const draftInputRef = useRef('')

  const pendingTransition = uiSnapshot?.pending_transition ?? null
  const busy = initializing || commandPending || panelBusy || pendingTransition !== null
  const tickLabel = tickSpeaker
    ? t('hud.isThinking', { speaker: tickSpeaker })
    : t('hud.thinking')
  const busyLabel = commandPending
    ? t('hud.sending')
    : panelBusy
      ? t('hud.updating')
      : initializing
        ? t('hud.loading')
        : tickGenerating
          ? tickLabel
          : null

  const applySnapshot = useCallback((snap: api.UiSnapshot) => {
    setUiSnapshot(snap)
    setActiveMenu(snap.active_menu ?? null)
    setGameOver(snap.game_over ?? false)
  }, [])

  const applySnapshotWithoutGameOver = useCallback((snap: api.UiSnapshot) => {
    setUiSnapshot(snap)
    setActiveMenu(snap.active_menu ?? null)
  }, [])

  function refreshSnapshot() {
    if (!token || !id) return
    if (refreshInFlightRef.current) {
      refreshQueuedRef.current = true
      return
    }
    refreshInFlightRef.current = true
    api
      .fetchPlayUi(token, id)
      .then(applySnapshot)
      .catch(() => {})
      .finally(() => {
        refreshInFlightRef.current = false
        if (refreshQueuedRef.current) {
          refreshQueuedRef.current = false
          refreshSnapshot()
        }
      })
  }

  const {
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
  } = useTranscriptScroll(busyLabel)

  const {
    movie,
    movieFrame,
    setMovieFrame,
    setPacedChunks,
    isPacing,
    pacedRemainingCount,
    clearPacingState,
    clearMovie,
    applyCommandResponse,
    advancePaced,
    skipPaced,
    closeMovie,
  } = usePacedDelivery({
    appendLines,
    onCommitSnapshot: applySnapshotWithoutGameOver,
    onSetGameOver: setGameOver,
    refreshSnapshot,
  })

  const { doCreateBookmark, doResumeBookmark, doDeleteBookmark } = usePlayBookmarks({
    token,
    id,
    t,
    showToast,
    setPanelBusy,
    clearPacingState,
    clearMovie,
    replaceLines,
    onApplySnapshot: applySnapshot,
    setShowMenu,
  })

  usePlayBootstrap({
    token,
    id,
    playState,
    t,
    showToast,
    allocateKey,
    setLines,
    setPacedChunks,
    setInitializing,
    onApplySnapshot: applySnapshot,
    applyCommandResponse,
  })

  const getPanelConfig = (panelName: string) => findPanelConfig(uiSnapshot, panelName, t)

  function focusInputToEnd() {
    requestAnimationFrame(() => {
      inputRef.current?.focus()
      inputRef.current?.setSelectionRange(
        inputRef.current.value.length,
        inputRef.current.value.length,
      )
    })
  }

  async function execCommand(cmd: string, displayCmd?: string) {
    if (!token || !id || commandPending || gameOver || isPacing) return
    clearPacingState()
    setActiveMenu(null)
    setMenuSelections(new Set())
    clearMovie()
    setQuickPanel(null)
    setCommandPending(true)
    autoScrollRef.current = true
    // An empty display means the content already shows what the player said.
    const cmdLine: Line | null =
      displayCmd === ''
        ? null
        : { text: `> ${displayCmd ?? cmd}`, kind: 'player', key: allocateKey() }
    queueScroll('smooth')
    if (cmdLine) setLines(prev => [...prev, cmdLine])
    try {
      const res = await api.runCommand(token, id, cmd, displayCmd)
      applyCommandResponse(res, 'smooth')
    } catch (err: unknown) {
      showToast(toErrorMessage(err, t('hud.requestFailed')), 'error')
    } finally {
      setCommandPending(false)
    }
  }

  async function toggleMenuOption(optionId: string) {
    if (!token || !id || commandPending || gameOver) return
    setMenuSelections(prev => {
      const next = new Set(prev)
      if (next.has(optionId)) {
        next.delete(optionId)
      } else {
        next.add(optionId)
      }
      return next
    })
    setCommandPending(true)
    try {
      const res = await api.runCommand(token, id, `toggle:${optionId}`)
      applyCommandResponse(res, 'smooth')
    } catch (err: unknown) {
      showToast(toErrorMessage(err, t('hud.requestFailed')), 'error')
    } finally {
      setCommandPending(false)
    }
  }

  function openMenu() {
    setQuickPanel(null)
    setMenuView('main')
    setShowMenu(true)
    if (token && id) {
      api
        .fetchPlayUi(token, id)
        .then(applySnapshotWithoutGameOver)
        .catch(() => {})
    }
  }

  async function runPanelCommand(
    command: (token: string, id: string) => Promise<api.CommandResponse>,
  ) {
    if (!token || !id) return
    setShowMenu(false)
    setPanelBusy(true)
    try {
      const res = await command(token, id)
      applyCommandResponse(res, 'smooth')
    } catch (err: unknown) {
      showToast(toErrorMessage(err, t('hud.requestFailed')), 'error')
    } finally {
      setPanelBusy(false)
    }
  }

  function doSwitchRoom(roomId: string) {
    if (!token || !id) return Promise.resolve()
    setShowMenu(false)
    return execCommand(`go ${roomId}`)
  }

  function doFollowActor(actorId: string | null) {
    if (!token || !id) return Promise.resolve()
    setShowMenu(false)
    return execCommand(actorId ? `follow ${actorId}` : 'unfollow')
  }

  function doChangeLocale(locale: string) {
    if (!token || !id) return Promise.resolve()
    return runPanelCommand((tok, playId) => api.setLocale(tok, playId, locale))
  }

  function doExit() {
    setShowExitConfirm(true)
  }

  /** A readable echo for a panel pick (e.g. 攻擊 白石魔像) instead of the raw command id. */
  function describePanelPick(panelName: string, option: api.PanelOptionData): string | undefined {
    const title = option.title?.trim()
    if (!title) return undefined
    if (panelName.startsWith('cast-target:')) {
      const skillId = panelName.slice('cast-target:'.length)
      const skillLabel =
        uiSnapshot?.skills?.find(s => s.id === skillId)?.label ??
        uiSnapshot?.panel_options?.cast?.find(o => o.id === skillId)?.title ??
        skillId
      return t('hud.castOn', { skill: skillLabel, target: title })
    }
    // List options carry their own line in the content, so nothing is echoed.
    if (getPanelConfig(panelName)?.layout === 'list') return ''
    const action =
      uiSnapshot?.action_bar_actions.find(a => a.panel === panelName || a.id === panelName) ??
      uiSnapshot?.overflow_actions.find(a => a.panel === panelName || a.id === panelName)
    return action?.label ? `${action.label} ${title}` : title
  }

  function handleSelectPanelOption(panelName: string, option: api.PanelOptionData) {
    if (option.panel) {
      setQuickPanel(option.panel)
      return
    }
    // Multi-select options toggle in place, so the panel stays open.
    if (option.command?.startsWith('toggle:')) {
      void toggleMenuOption(option.command.slice('toggle:'.length))
      return
    }
    const config = getPanelConfig(panelName)
    setQuickPanel(null)
    if (!config) {
      if (option.command) void execCommand(option.command, describePanelPick(panelName, option))
      return
    }
    switch (config.on_select) {
      case 'execute_command':
        if (option.command) void execCommand(option.command, describePanelPick(panelName, option))
        break
      case 'prefill_input':
        setInput(`@${option.title} `)
        setAtSuggestions(null)
        focusInputToEnd()
        break
    }
  }

  async function send(e: FormEvent) {
    e.preventDefault()
    if (!token || !id || commandPending || gameOver || isPacing) return
    let trimmed = input.trim()
    if (!trimmed) {
      if (
        activeMenu &&
        (activeMenu.max_selections ?? 0) > 0 &&
        menuSelections.size >= (activeMenu.min_selections || 1)
      ) {
        setInput('')
        await execCommand('done', t('hud.done'))
      }
      return
    }
    const displayInput = trimmed
    setAtSuggestions(null)
    setInput('')
    if (commandHistoryRef.current[commandHistoryRef.current.length - 1] !== displayInput) {
      commandHistoryRef.current.push(displayInput)
    }
    historyIndexRef.current = null
    draftInputRef.current = ''
    if (trimmed.startsWith('@')) {
      trimmed = 'talk to ' + trimmed.slice(1).trimStart()
    }
    if (trimmed === '?') {
      openMenu()
      return
    }
    const lowerInput = trimmed.toLowerCase()
    if (lowerInput === 'look' || lowerInput === 'l') {
      setQuickPanel(current => (current === 'look' ? null : 'look'))
      return
    }
    await execCommand(trimmed, displayInput)
    focusInputToEnd()
  }

  useEffect(() => {
    if (activeMenu?.max_selections && activeMenu.max_selections > 0) {
      setMenuSelections(new Set(activeMenu.selected_ids ?? []))
    } else {
      setMenuSelections(new Set())
    }
  }, [activeMenu])

  useEffect(() => {
    const onVisibilityChange = () => setDocumentVisible(document.visibilityState === 'visible')
    document.addEventListener('visibilitychange', onVisibilityChange)
    return () => document.removeEventListener('visibilitychange', onVisibilityChange)
  }, [])

  useEffect(() => {
    if (gameOver) {
      refreshSnapshot()
    }
  }, [gameOver])

  const handleTickStatus = useCallback((generating: boolean, actorName?: string) => {
    setTickGenerating(generating)
    setTickSpeaker(generating && actorName ? actorName : null)
  }, [])

  const runFloorGeneration = useCallback(
    async (floorNumber: number) => {
      if (!token || !id) return
      if (transitionInFlightRef.current === floorNumber) return
      transitionInFlightRef.current = floorNumber
      setTransitionError(null)
      try {
        const res = await api.generateFloor(token, id)
        applyCommandResponse(res, 'smooth')
      } catch (err: unknown) {
        setTransitionError(toErrorMessage(err, t('hud.requestFailed')))
      } finally {
        transitionInFlightRef.current = null
      }
    },
    [token, id, applyCommandResponse, t],
  )

  const retryTransition = useCallback(() => {
    if (!pendingTransition) return
    void runFloorGeneration(pendingTransition.floor_number)
  }, [pendingTransition, runFloorGeneration])

  const cancelPendingTransition = useCallback(async () => {
    if (!token || !id) return
    setTransitionError(null)
    transitionInFlightRef.current = null
    try {
      const res = await api.cancelTransition(token, id)
      applyCommandResponse(res, 'smooth')
    } catch (err: unknown) {
      showToast(toErrorMessage(err, t('hud.requestFailed')), 'error')
    }
  }, [token, id, applyCommandResponse, showToast, t])

  useEffect(() => {
    if (!pendingTransition) {
      setTransitionError(null)
      transitionInFlightRef.current = null
      return
    }
    if (transitionError !== null) return
    void runFloorGeneration(pendingTransition.floor_number)
  }, [pendingTransition?.floor_number, transitionError, runFloorGeneration])

  useNpcTicks({
    token,
    id,
    gameOver,
    documentVisible,
    intervalMs: uiSnapshot?.npc_tick_interval_ms ?? 0,
    blocked:
      busy ||
      movie !== null ||
      pendingTransition !== null ||
      isPacing ||
      activeMenu !== null ||
      showMenu ||
      quickPanel !== null ||
      !lines.some(l => l.kind === 'player'),
    inputValue: input,
    onTick: applyCommandResponse,
    onTickStatus: handleTickStatus,
  })

  return {
    id,
    token,
    logout,
    lines,
    input,
    setInput,
    gameOver,
    busy,
    busyLabel,
    uiSnapshot,
    menuView,
    setMenuView,
    quickPanel,
    setQuickPanel,
    showMenu,
    setShowMenu,
    showExitConfirm,
    setShowExitConfirm,
    movie,
    movieFrame,
    setMovieFrame,
    pendingTransition,
    transitionError,
    retryTransition,
    cancelPendingTransition,
    isPacing,
    pacedRemainingCount,
    advancePaced,
    skipPaced,
    atSuggestions,
    setAtSuggestions,
    bottomRef,
    transcriptRef,
    inputRef,
    commandHistoryRef,
    historyIndexRef,
    draftInputRef,
    openMenu,
    closeMovie,
    execCommand,
    doSwitchRoom,
    doFollowActor,
    doChangeLocale,
    doExit,
    doCreateBookmark,
    doResumeBookmark,
    doDeleteBookmark,
    send,
    findPanelConfig: getPanelConfig,
    handleSelectPanelOption,
    handleTranscriptScroll,
    focusInputToEnd,
  }
}
