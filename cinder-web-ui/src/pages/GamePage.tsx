import { useEffect, useState, useCallback } from 'react'
import { useNavigate } from 'react-router-dom'
import { useAuth } from '../auth'
import * as api from '../api'
import ShellMenu from '../components/ShellMenu'
import Modal from '../components/Modal'
import TranscriptPane from '../components/TranscriptPane'
import FolioPanel from '../components/FolioPanel'
import MovieModal from '../components/MovieModal'
import TransitionOverlay from '../components/TransitionOverlay'
import QuickActionPanel from '../components/QuickActionPanel'
import ConfirmDialog from '../components/ConfirmDialog'
import CommandInputBar from '../components/CommandInputBar'
import { themeVars } from '../utils/theme'
import { usePlay } from '../hooks/usePlay'
import { useGameKeyboard } from '../hooks/useGameKeyboard'
import ActionBar from '../components/ActionBar'
import { formatClockLabel, useI18n } from '../i18n'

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
  const { t, locale } = useI18n()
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
  const [showSidebar, setShowSidebar] = useState(true)
  const [selectedSuggestionIndex, setSelectedSuggestionIndex] = useState(0)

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
      !movie
    ) {
      focusInputToEnd()
    }
  }, [
    busy,
    gameOver,
    isPacing,
    quickPanel,
    showMenu,
    showExitConfirm,
    showFolio,
    movie,
    uiSnapshot?.current_room_name,
    focusInputToEnd,
  ])

  return (
    <div
      style={uiSnapshot?.theme ? themeVars(uiSnapshot.theme) : undefined}
      className="h-dvh flex flex-col bg-surface overflow-hidden"
    >
      <header className="sticky top-0 z-10 bg-surface flex items-center justify-between gap-3 px-4 py-3 border-b border-subtle shrink-0">
        <div className="flex items-center gap-2">
          <button
            onClick={() => navigate(`/games/pack/${uiSnapshot?.pack_id}`)}
            className="text-sm text-muted hover:text-text cursor-pointer"
          >
            &larr; {t('hud.back')}
          </button>
          <button
            type="button"
            onClick={openMenu}
            disabled={busy}
            className="text-sm px-2.5 py-1 rounded bg-overlay border border-subtle text-text transition duration-200 hover:brightness-110 active:scale-[0.98] disabled:opacity-50 cursor-pointer"
          >
            {t('hud.menu')}
          </button>
        </div>
        <div className="flex items-center gap-3">
          <button
            type="button"
            onClick={() => setShowSidebar(s => !s)}
            className={`hidden lg:inline-flex text-xs font-mono uppercase tracking-wider px-2.5 py-1 rounded border transition-colors cursor-pointer ${
              showSidebar
                ? 'border-pine/40 text-foam bg-pine/10'
                : 'border-subtle text-muted hover:text-text'
            }`}
            title={showSidebar ? t('hud.hideFolioSidebar') : t('hud.showFolioSidebar')}
          >
            {t('hud.folio')}
          </button>
          <button
            onClick={logout}
            className="text-sm text-muted transition duration-200 hover:text-love active:scale-[0.98] cursor-pointer"
          >
            {t('hud.logout')}
          </button>
        </div>
      </header>

      {uiSnapshot && (
        <button
          type="button"
          onClick={() => setShowFolio(true)}
          className="lg:hidden w-full text-left px-4 py-2.5 border-b border-subtle/60 bg-canvas/60 hover:bg-overlay/40 transition-colors cursor-pointer flex items-center justify-between"
          aria-label={t('hud.openStatusFolio')}
        >
          <div className="flex items-center gap-2 text-xs text-muted truncate">
            <span className="font-semibold text-text truncate">
              {uiSnapshot.current_room_name}
              {uiSnapshot.current_room_floor ? ` (${uiSnapshot.current_room_floor})` : ''}
            </span>
            {uiSnapshot.show_clock !== false && (
              <>
                <span className="text-muted/40 font-mono">&bull;</span>
                <span className="font-mono text-muted shrink-0">
                  {t('hud.day', { day: uiSnapshot.day_number })}
                  {uiSnapshot.time_label
                    ? ` — ${formatClockLabel(uiSnapshot.time_label, locale)}`
                    : ''}
                </span>
              </>
            )}
            {uiSnapshot.followed_actor_name && (
              <>
                <span className="text-muted/40 font-mono">&bull;</span>
                <span className="text-foam truncate">
                  {t('hud.withActor', { name: uiSnapshot.followed_actor_name })}
                </span>
              </>
            )}
          </div>
          <span className="text-xs font-mono uppercase tracking-widest text-muted/70 pl-2 shrink-0">
            {t('hud.folio')} &rsaquo;
          </span>
        </button>
      )}

      <div className="flex-1 flex min-h-0 overflow-hidden">
        <div className="flex-1 flex flex-col overflow-hidden">
          <TranscriptPane
            title={uiSnapshot?.title}
            lines={lines}
            busyLabel={busyLabel}
            gameOver={gameOver}
            interactableLabels={uiSnapshot?.interactable_labels ?? []}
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
          <aside className="hidden lg:flex lg:w-64 xl:w-72 2xl:w-80 min-h-0 shrink-0 border-l border-subtle p-4 flex-col text-sm overflow-y-auto">
            <FolioPanel
              uiSnapshot={uiSnapshot}
              onTakeItem={itemId => void execCommand(`take ${itemId}`)}
              onCommand={(cmd, display) => void execCommand(cmd, display)}
              onOpenPanel={setQuickPanel}
            />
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
        <Modal title={t('hud.travelersFolio')} onClose={() => setShowFolio(false)}>
          <FolioPanel
            uiSnapshot={uiSnapshot}
            onTakeItem={itemId => void execCommand(`take ${itemId}`)}
            onCommand={(cmd, display) => {
              setShowFolio(false)
              void execCommand(cmd, display)
            }}
            onOpenPanel={panel => {
              setShowFolio(false)
              setQuickPanel(panel)
            }}
          />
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
          transition={pendingTransition}
          error={transitionError}
          onRetry={retryTransition}
          onCancel={() => void cancelPendingTransition()}
        />
      )}
    </div>
  )
}
