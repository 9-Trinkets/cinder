import { useEffect, type RefObject } from 'react'
import * as api from '../api'
import type { QuickPanel } from './playUtils'
import type { MessageKey } from '../i18n/strings'

type Translate = (key: MessageKey, vars?: Record<string, string | number>) => string

interface UseGameKeyboardOptions {
  busy: boolean
  gameOver: boolean
  isPacing: boolean
  showMenu: boolean
  showFolio: boolean
  showQuests: boolean
  showExitConfirm: boolean
  movie: api.MovieData | null
  quickPanel: QuickPanel
  atSuggestions: api.MenuOptionItem[] | null
  uiSnapshot: api.UiSnapshot | null
  inputRef: RefObject<HTMLInputElement>
  t: Translate
  findPanelConfig: (panelName: string) => api.PanelConfigData | undefined
  advancePaced: () => void
  clearAtSuggestions: () => void
  setQuickPanel: React.Dispatch<React.SetStateAction<QuickPanel>>
  setShowFolio: React.Dispatch<React.SetStateAction<boolean>>
  setShowQuests: React.Dispatch<React.SetStateAction<boolean>>
  setShowExitConfirm: (show: boolean) => void
  closeMovie: () => void
  setShowMenu: (show: boolean) => void
  openMenu: () => void
  handleSelectPanelOption: (panelName: string, option: api.PanelOptionData) => void
  handleTriggerAction: (action: api.ActionBarAction) => void
  handleTakeItem: (item: api.InventoryItem) => void
}

export function useGameKeyboard({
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
}: UseGameKeyboardOptions) {
  useEffect(() => {
    const handleKeyDown = (e: KeyboardEvent) => {
      if (busy || gameOver) return

      const activeTag = document.activeElement?.tagName ?? ''
      const isInputActive = ['INPUT', 'TEXTAREA'].includes(activeTag)
      const isButtonActive = activeTag === 'BUTTON'

      // During a safe paced story reveal or pre-movie gate, Enter/Space advances
      // (unless a specific button already has focus and will handle activation natively)
      // and action shortcuts are paused so accidental keypresses cannot fire commands.
      if (isPacing && !showMenu && !showFolio && !showQuests && !showExitConfirm && !movie) {
        if (
          (e.key === 'Enter' || e.key === ' ') &&
          !isInputActive &&
          !isButtonActive &&
          !e.ctrlKey &&
          !e.metaKey &&
          !e.altKey
        ) {
          e.preventDefault()
          advancePaced()
          return
        }
        if (e.key !== 'Escape') {
          return
        }
      }

      // Focus input on '/' when not already typing
      if (
        e.key === '/' &&
        !isInputActive &&
        !showFolio &&
        !showQuests &&
        !e.ctrlKey &&
        !e.metaKey &&
        !e.altKey
      ) {
        e.preventDefault()
        inputRef.current?.focus()
        return
      }

      // Toggle Traveler's Folio sheet on 'c' when not typing or inside another overlay
      if (
        (e.key === 'c' || e.key === 'C') &&
        !isInputActive &&
        !e.ctrlKey &&
        !e.metaKey &&
        !e.altKey &&
        !showMenu &&
        !showExitConfirm &&
        !movie
      ) {
        e.preventDefault()
        setQuickPanel(null)
        setShowQuests(false)
        setShowFolio(open => !open)
        return
      }

      // Toggle Quest Journal modal on 'q' when quests are enabled
      if (
        (e.key === 'q' || e.key === 'Q') &&
        uiSnapshot?.sidebar_sections.includes('quests') &&
        !isInputActive &&
        !e.ctrlKey &&
        !e.metaKey &&
        !e.altKey &&
        !showMenu &&
        !showExitConfirm &&
        !movie
      ) {
        e.preventDefault()
        setQuickPanel(null)
        setShowFolio(false)
        setShowQuests(open => !open)
        return
      }

      // Escape closes open overlays/panels/modals in priority order, or opens menu if none are open
      if (e.key === 'Escape') {
        if (atSuggestions && atSuggestions.length > 0) {
          e.preventDefault()
          clearAtSuggestions()
          return
        }
        if (quickPanel) {
          e.preventDefault()
          setQuickPanel(null)
          return
        }
        if (showQuests) {
          e.preventDefault()
          setShowQuests(false)
          return
        }
        if (showFolio) {
          e.preventDefault()
          setShowFolio(false)
          return
        }
        if (showExitConfirm) {
          e.preventDefault()
          setShowExitConfirm(false)
          return
        }
        if (movie) {
          e.preventDefault()
          closeMovie()
          return
        }
        if (showMenu) {
          e.preventDefault()
          setShowMenu(false)
          return
        }
        e.preventDefault()
        openMenu()
        return
      }

      if (showFolio || showQuests || showMenu || showExitConfirm || movie) return

      // Check for 1-9 shortcuts
      if (/^[1-9]$/.test(e.key)) {
        if (e.metaKey) return
        const allowShortcut = e.ctrlKey || e.altKey || !isInputActive
        if (!allowShortcut) return

        // While a list panel (the pending choices) is open, number keys pick.
        if (quickPanel && findPanelConfig(quickPanel)?.layout === 'list') {
          const choice = uiSnapshot?.panel_options?.[quickPanel]?.[parseInt(e.key, 10) - 1]
          if (choice && !choice.disabled) {
            e.preventDefault()
            handleSelectPanelOption(quickPanel, choice)
          }
          return
        }

        const num = parseInt(e.key, 10)
        const fallbackActions: api.ActionBarAction[] = [
          { id: 'look', label: t('hud.actionLook'), shortcut: 1 },
          { id: 'move', label: t('hud.actionMove'), shortcut: 2 },
          { id: 'follow', label: t('hud.actionFollow'), shortcut: 3 },
        ]
        const actions = uiSnapshot?.action_bar_actions ?? fallbackActions
        const hasExplicitShortcuts = actions.some(a => a.shortcut !== undefined)
        const targetAction = hasExplicitShortcuts
          ? actions.find(a => a.shortcut === num)
          : actions[num - 1]

        if (targetAction) {
          e.preventDefault()
          if (!targetAction.cooldown_remaining) {
            handleTriggerAction(targetAction)
          }
        } else if (!hasExplicitShortcuts) {
          const roomItems = uiSnapshot?.current_room_items ?? []
          const idx = num - 1
          const itemIdx = idx - actions.length
          if (itemIdx >= 0 && itemIdx < roomItems.length) {
            e.preventDefault()
            handleTakeItem(roomItems[itemIdx])
          }
        }
      }

      // Check for '0' shortcut (More actions / overflow menu)
      if (e.key === '0') {
        if (e.metaKey) return
        const allowShortcut = e.ctrlKey || e.altKey || !isInputActive
        if (!allowShortcut) return
        const hasOverflow = Boolean(uiSnapshot && uiSnapshot.overflow_actions?.length > 0)
        if (hasOverflow) {
          e.preventDefault()
          setQuickPanel(current => (current === 'overflow' ? null : 'overflow'))
        }
      }
    }

    window.addEventListener('keydown', handleKeyDown)
    return () => window.removeEventListener('keydown', handleKeyDown)
  }, [
    busy,
    gameOver,
    atSuggestions,
    quickPanel,
    findPanelConfig,
    handleSelectPanelOption,
    showFolio,
    showQuests,
    showExitConfirm,
    movie,
    isPacing,
    advancePaced,
    showMenu,
    uiSnapshot,
    handleTriggerAction,
    handleTakeItem,
    clearAtSuggestions,
    setQuickPanel,
    setShowFolio,
    setShowQuests,
    setShowExitConfirm,
    closeMovie,
    setShowMenu,
    openMenu,
    inputRef,
    t,
  ])
}
