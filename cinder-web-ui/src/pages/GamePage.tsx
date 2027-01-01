import { useEffect, useRef, useState, useCallback } from 'react'
import { useNavigate } from 'react-router-dom'
import { useAuth } from '../auth'
import * as api from '../api'
import { useToast } from '../components/Toast'
import ShellMenu from '../components/ShellMenu'
import Modal from '../components/Modal'
import TranscriptPane from '../components/TranscriptPane'
import GameHeader from '../components/GameHeader'
import FolioPanel from '../components/FolioPanel'
import StatusPanel from '../components/StatusPanel'
import { QuestJournalContent } from '../components/QuestJournalModal'
import MovieModal from '../components/MovieModal'
import TransitionOverlay from '../components/TransitionOverlay'
import QuickActionPanel from '../components/QuickActionPanel'
import ConfirmDialog from '../components/ConfirmDialog'
import CommandInputBar from '../components/CommandInputBar'
import { themeVars } from '../utils/theme'
import { usePlay } from '../hooks/usePlay'
import { useGameKeyboard } from '../hooks/useGameKeyboard'
import ActionBar from '../components/ActionBar'
import { useI18n } from '../i18n'

function canAutoSelectSingleOption(
  actionId: string,
  panel: string,
  panelConfig: api.PanelConfigData | undefined,
  options: api.PanelOptionData[],
): boolean {
  if (options.length !== 1 || options[0].disabled || panelConfig?.layout === 'list') {
    return false
  }
  const dataSource = panelConfig?.data_source
  const isExplicitChoicePanel =
    actionId === 'interact' ||
    panel === 'interact' ||
    actionId === 'do' ||
    panel === 'do' ||
    actionId === 'party' ||
    panel === 'party' ||
    actionId === 'items' ||
    panel === 'items' ||
    dataSource === 'feature_interactions' ||
    dataSource === 'actor_interactions' ||
    dataSource === 'craftable_items' ||
    dataSource === 'castable_skills'
  return (
    !isExplicitChoicePanel &&
    actionId !== 'give' &&
    actionId !== 'drop' &&
    panel !== 'drop'
  )
}

export default function GamePage() {
  const navigate = useNavigate()
  const { logout } = useAuth()
  const { t } = useI18n()
  const play = usePlay()
  const {
    uiSnapshot,
    openMenu,
    busy,
    lines,
    busyLabel,
    gameOver,
    token,
    id,
    transcriptRef,
    bottomRef,
    handleTranscriptScroll,
    quickPanel,
    setQuickPanel,
    findPanelConfig,
    handleSelectPanelOption,
    execCommand,
    atSuggestions,
    input,
    setInput,
    focusInput,
    focusInputToEnd,
    send,
    inputRef,
    setAtSuggestions,
    commandHistoryRef,
    historyIndexRef,
    draftInputRef,
    showMenu,
    setShowMenu,
    menuView,
    setMenuView,
    doSwitchRoom,
    doFollowActor,
    doChangeLocale,
    doExit,
    movie,
    movieFrame,
    setMovieFrame,
    closeMovie,
    pendingTransition,
    transitionError,
    retryTransition,
    cancelPendingTransition,
    isPacing,
    pacedRemainingCount,
    advancePaced,
    skipPaced,
    showExitConfirm,
    setShowExitConfirm,
    doCreateBookmark,
    doResumeBookmark,
    doDeleteBookmark,
  } = play
  const [showFolio, setShowFolio] = useState(false)
  const [showQuests, setShowQuests] = useState(false)
  const [showSidebar, setShowSidebar] = useState(true)
  const [selectedSuggestionIndex, setSelectedSuggestionIndex] = useState(0)
  const [unreadQuestIds, setUnreadQuestIds] = useState<string[]>([])
  const [highlightedQuestIds, setHighlightedQuestIds] = useState<Set<string>>(new Set())
  const seenQuestIdsRef = useRef<Set<string> | null>(null)
  const { showToast } = useToast()

  useEffect(() => {
    const quests = uiSnapshot?.quests
    if (!quests) return
    if (seenQuestIdsRef.current === null) {
      seenQuestIdsRef.current = new Set(quests.map(q => q.quest_id))
      return
    }
    const newlyArrived = quests.filter(
      q => q.status === 'active' && !seenQuestIdsRef.current!.has(q.quest_id),
    )
    for (const q of quests) {
      seenQuestIdsRef.current.add(q.quest_id)
    }
    if (newlyArrived.length === 0) return
    if (!showQuests) {
      setUnreadQuestIds(prev => {
        const merged = new Set(prev)
        for (const q of newlyArrived) merged.add(q.quest_id)
        return Array.from(merged)
      })
    } else {
      setHighlightedQuestIds(prev => {
        const next = new Set(prev)
        for (const q of newlyArrived) next.add(q.quest_id)
        return next
      })
    }
    const toastMsg =
      newlyArrived.length === 1
        ? t('hud.newQuestToast', { title: newlyArrived[0].title })
        : t('hud.newQuestsToast', { count: newlyArrived.length })
    showToast(toastMsg, 'info')
  }, [uiSnapshot?.quests, showQuests, showToast, t])

  useEffect(() => {
    if (showQuests && unreadQuestIds.length > 0) {
      setHighlightedQuestIds(new Set(unreadQuestIds))
      setUnreadQuestIds([])
    } else if (!showQuests && highlightedQuestIds.size > 0) {
      setHighlightedQuestIds(new Set())
    }
  }, [showQuests, unreadQuestIds, highlightedQuestIds.size])

  const clearAtSuggestions = useCallback(() => {
    setAtSuggestions(null)
    setSelectedSuggestionIndex(0)
  }, [setAtSuggestions])

  const handleTriggerAction = useCallback(
    (action: api.ActionBarAction) => {
      if (
        busy ||
        gameOver ||
        isPacing ||
        (typeof action.cooldown_remaining === 'number' && action.cooldown_remaining > 0)
      ) {
        return
      }
      if (action.direct_command) {
        void execCommand(action.direct_command, action.label)
        return
      }
      if (action.id === 'look') {
        setQuickPanel(current => (current === 'look' ? null : 'look'))
        return
      }
      const panel = action.panel
      if (panel) {
        const options = uiSnapshot?.panel_options?.[panel] ?? []
        if (canAutoSelectSingleOption(action.id, panel, action.panel_config, options)) {
          handleSelectPanelOption(panel, options[0])
          return
        }
        if (options.length >= 1) {
          setQuickPanel(current => (current === panel ? null : panel))
          return
        }
      }
      void execCommand(action.id, action.label)
    },
    [busy, gameOver, isPacing, uiSnapshot, handleSelectPanelOption, setQuickPanel, execCommand],
  )

  const handleTakeItem = useCallback(
    (item: api.InventoryItem) => {
      if (busy || gameOver || isPacing) return
      const idOrName = item.id ?? item.label.toLowerCase()
      void execCommand(`take ${idOrName}`)
    },
    [busy, gameOver, isPacing, execCommand],
  )

  const handleOverflowAction = useCallback(
    (action: api.OverflowAction) => {
      const panel = action.panel
      if (panel) {
        const panelConfig = findPanelConfig(panel) ?? action.panel_config
        const options = uiSnapshot?.panel_options?.[panel] ?? []
        if (canAutoSelectSingleOption(action.id, panel, panelConfig, options)) {
          handleSelectPanelOption(panel, options[0])
          return
        }
        if (options.length >= 1) {
          setQuickPanel(panel)
          return
        }
      }
      setQuickPanel(null)
      void execCommand(action.id, action.label)
    },
    [findPanelConfig, uiSnapshot, handleSelectPanelOption, setQuickPanel, execCommand],
  )

  useGameKeyboard({
    busy,
    gameOver,
    isPacing,
    showMenu,
    showFolio,
    showQuests,
    showExitConfirm,
    movie,
    quickPanel,
    atSuggestions,
    uiSnapshot,
    inputRef,
    t,
    findPanelConfig,
    advancePaced,
    clearAtSuggestions,
    setQuickPanel,
    setShowFolio,
    setShowQuests,
    setShowExitConfirm,
    closeMovie,
    setShowMenu,
    openMenu,
    handleSelectPanelOption,
    handleTriggerAction,
    handleTakeItem,
  })

  useEffect(() => {
    if (
      !busy &&
      !gameOver &&
      !isPacing &&
      !quickPanel &&
      !showMenu &&
      !showExitConfirm &&
      !showFolio &&
      !showQuests &&
      !movie
    ) {
      focusInput()
    }
  }, [
    busy,
    gameOver,
    isPacing,
    quickPanel,
    showMenu,
    showExitConfirm,
    showFolio,
    showQuests,
    movie,
    uiSnapshot?.current_room_name,
    focusInput,
  ])

  return (
    <div
      style={uiSnapshot?.theme ? themeVars(uiSnapshot.theme) : undefined}
      className="h-dvh flex flex-col bg-surface overflow-hidden"
    >
      <GameHeader
        uiSnapshot={uiSnapshot}
        busy={busy}
        showSidebar={showSidebar}
        unreadQuestCount={unreadQuestIds.length}
        onBack={() => navigate(`/games/pack/${uiSnapshot?.pack_id}`)}
        onOpenMenu={openMenu}
        onOpenFolio={() => {
          setShowQuests(false)
          setShowFolio(true)
        }}
        onOpenQuests={() => {
          setShowFolio(false)
          setShowQuests(true)
        }}
        onToggleSidebar={() => setShowSidebar(s => !s)}
        onLogout={logout}
      />

      <div className="flex-1 flex min-h-0 overflow-hidden">
        <div className="flex-1 flex flex-col overflow-hidden">
          <TranscriptPane
            title={uiSnapshot?.title}
            lines={lines}
            busyLabel={busyLabel}
            gameOver={gameOver}
            interactableLabels={uiSnapshot?.interactable_labels ?? []}
            historyHighlightLabels={uiSnapshot?.transcript_highlight_labels ?? []}
            channelHeaderLabel={uiSnapshot?.ui_text.channel_header_label}
            transcriptRef={transcriptRef}
            bottomRef={bottomRef}
            onScroll={handleTranscriptScroll}
            overlay={
              movie ? (
                <MovieModal
                  contained
                  movie={movie}
                  frame={movieFrame}
                  onAdvance={() => {
                    if (movieFrame < movie.frames.length - 1) {
                      setMovieFrame(prev => prev + 1)
                    } else {
                      closeMovie()
                    }
                  }}
                  onClose={closeMovie}
                />
              ) : null
            }
          />

          <div className="relative border-t border-subtle shrink-0">
            {isPacing ? (
              <div className="border-t border-subtle/50 bg-surface/90">
                <div className="max-w-2xl mx-auto flex items-center justify-between gap-3 px-4 py-3">
                  <div className="flex items-center gap-2">
                    {pacedRemainingCount > 0 && (
                      <button
                        type="button"
                        onClick={skipPaced}
                        className="text-xs text-muted hover:text-text px-2 py-1 rounded transition-colors cursor-pointer"
                      >
                        {t('hud.showAll')}
                      </button>
                    )}
                  </div>
                  <button
                    type="button"
                    onClick={advancePaced}
                    autoFocus
                    className="px-4 py-1.5 rounded-md bg-pine text-surface text-sm font-semibold flex items-center gap-2 transition duration-150 hover:brightness-110 active:scale-[0.98] cursor-pointer"
                  >
                    <span>{t('hud.continue')}</span>
                    <span aria-hidden="true">&rarr;</span>
                  </button>
                </div>
              </div>
            ) : (
              <>
                <QuickActionPanel
                  key={quickPanel}
                  panel={quickPanel}
                  panelConfig={quickPanel ? findPanelConfig(quickPanel) : undefined}
                  uiSnapshot={uiSnapshot}
                  busy={busy}
                  onClose={() => setQuickPanel(null)}
                  onLook={async command => {
                    setQuickPanel(null)
                    await execCommand(command)
                  }}
                  onSelectOption={handleSelectPanelOption}
                  onOverflow={handleOverflowAction}
                />
                <ActionBar
                  actions={
                    uiSnapshot?.action_bar_actions ?? [
                      { id: 'look', label: t('hud.actionLook') },
                      { id: 'move', label: t('hud.actionMove') },
                      { id: 'follow', label: t('hud.actionFollow') },
                    ]
                  }
                  roomItems={uiSnapshot?.current_room_items}
                  hasOverflow={Boolean(uiSnapshot && uiSnapshot.overflow_actions?.length > 0)}
                  busy={busy}
                  gameOver={gameOver}
                  onAction={handleTriggerAction}
                  onTakeItem={handleTakeItem}
                  onToggleOverflow={() =>
                    setQuickPanel(current => (current === 'overflow' ? null : 'overflow'))
                  }
                />
              </>
            )}
          </div>

          {!isPacing && uiSnapshot?.show_player_input !== false && (
            <CommandInputBar
              input={input}
              setInput={setInput}
              inputRef={inputRef}
              gameOver={gameOver}
              busy={busy}
              talkOptions={uiSnapshot?.talk_options ?? []}
              atSuggestions={atSuggestions}
              setAtSuggestions={setAtSuggestions}
              selectedSuggestionIndex={selectedSuggestionIndex}
              setSelectedSuggestionIndex={setSelectedSuggestionIndex}
              commandHistoryRef={commandHistoryRef}
              historyIndexRef={historyIndexRef}
              draftInputRef={draftInputRef}
              focusInputToEnd={focusInputToEnd}
              onSubmit={send}
            />
          )}
        </div>

        {uiSnapshot && showSidebar && (
          <aside className="hidden lg:flex lg:w-72 xl:w-80 min-h-0 shrink-0 border-l border-subtle px-5 py-5 flex-col text-sm overflow-y-auto">
            <FolioPanel uiSnapshot={uiSnapshot} />
          </aside>
        )}
      </div>

      {showMenu && uiSnapshot && (
        <ShellMenu
          ui={uiSnapshot}
          view={menuView}
          onViewChange={setMenuView}
          onClose={() => setShowMenu(false)}
          onSwitchRoom={doSwitchRoom}
          onFollowActor={doFollowActor}
          onChangeLocale={doChangeLocale}
          onExit={doExit}
          busy={busy}
          playId={id ?? undefined}
          token={token ?? undefined}
          onCreateBookmark={doCreateBookmark}
          onResumeBookmark={doResumeBookmark}
          onDeleteBookmark={doDeleteBookmark}
        />
      )}

      {showFolio && uiSnapshot && (
        <Modal
          title={t('hud.travelersFolio')}
          size="wide"
          onClose={() => setShowFolio(false)}
        >
          <StatusPanel uiSnapshot={uiSnapshot} alwaysShowMap={!showSidebar} />
        </Modal>
      )}

      {showQuests && uiSnapshot && (
        <Modal
          title={uiSnapshot.ui_text.quests_menu_title || t('hud.questJournal')}
          size="wide"
          onClose={() => setShowQuests(false)}
        >
          <QuestJournalContent uiSnapshot={uiSnapshot} newQuestIds={highlightedQuestIds} />
        </Modal>
      )}

      {showExitConfirm && (
        <ConfirmDialog
          title={uiSnapshot?.ui_text?.exit_confirm_title || t('hud.leaveChronicle')}
          message={uiSnapshot?.ui_text?.exit_confirm_body || t('hud.leaveBody')}
          onConfirm={() => navigate('/games')}
          onCancel={() => setShowExitConfirm(false)}
        />
      )}
      {pendingTransition && (
        <TransitionOverlay
          label={`Floor ${pendingTransition.floor_number}`}
          heading={pendingTransition.heading}
          subtitle={pendingTransition.subtitle}
          error={transitionError}
          onRetry={retryTransition}
          onCancel={() => void cancelPendingTransition()}
        />
      )}
    </div>
  )
}
