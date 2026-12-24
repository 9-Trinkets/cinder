import type { FormEvent, MutableRefObject, RefObject } from 'react'
import * as api from '../api'
import { useI18n } from '../i18n'

interface CommandInputBarProps {
  input: string
  setInput: (value: string) => void
  inputRef: RefObject<HTMLInputElement>
  gameOver: boolean
  busy: boolean
  talkOptions: api.MenuOptionItem[]
  atSuggestions: api.MenuOptionItem[] | null
  setAtSuggestions: (options: api.MenuOptionItem[] | null) => void
  selectedSuggestionIndex: number
  setSelectedSuggestionIndex: React.Dispatch<React.SetStateAction<number>>
  commandHistoryRef: MutableRefObject<string[]>
  historyIndexRef: MutableRefObject<number | null>
  draftInputRef: MutableRefObject<string>
  focusInputToEnd: () => void
  onSubmit: (e: FormEvent) => Promise<void>
}

export default function CommandInputBar({
  input,
  setInput,
  inputRef,
  gameOver,
  busy,
  talkOptions,
  atSuggestions,
  setAtSuggestions,
  selectedSuggestionIndex,
  setSelectedSuggestionIndex,
  commandHistoryRef,
  historyIndexRef,
  draftInputRef,
  focusInputToEnd,
  onSubmit,
}: CommandInputBarProps) {
  const { t } = useI18n()

  const applySuggestion = (opt: api.MenuOptionItem) => {
    setInput(`@${opt.title} `)
    setAtSuggestions(null)
    setSelectedSuggestionIndex(0)
    focusInputToEnd()
  }

  return (
    <div className="border-t border-subtle shrink-0 relative">
      {atSuggestions && atSuggestions.length > 0 && (
        <div
          role="listbox"
          aria-label={t('hud.talkTo')}
          className="absolute bottom-full left-4 right-4 mb-1"
        >
          <div className="max-w-2xl mx-auto rounded border border-subtle bg-overlay shadow-lg overflow-hidden">
            {atSuggestions.map((opt, idx) => {
              const safeIdx =
                selectedSuggestionIndex < atSuggestions.length ? selectedSuggestionIndex : 0
              const isSelected = idx === safeIdx
              return (
                <button
                  key={opt.id}
                  role="option"
                  aria-selected={isSelected}
                  onMouseDown={e => {
                    e.preventDefault()
                    applySuggestion(opt)
                  }}
                  onMouseEnter={() => setSelectedSuggestionIndex(idx)}
                  className={`w-full text-left px-3 py-2 text-sm transition duration-150 cursor-pointer flex items-center justify-between ${
                    isSelected ? 'bg-pine/20 text-foam font-medium' : 'text-text hover:bg-canvas'
                  }`}
                >
                  <span>@{opt.title}</span>
                  {opt.menu_text && (
                    <span className="text-xs text-muted font-normal">{opt.menu_text}</span>
                  )}
                </button>
              )
            })}
          </div>
        </div>
      )}
      <form onSubmit={onSubmit} className="max-w-2xl mx-auto flex gap-2 px-4 py-2.5">
        <input
          ref={inputRef}
          className="flex-1 px-3 py-2 rounded bg-overlay border border-subtle text-text placeholder-faint focus:outline-none focus:border-pine text-sm font-mono"
          placeholder={gameOver ? t('hud.placeholderEnded') : t('hud.placeholder')}
          value={input}
          onChange={e => {
            const val = e.target.value
            setInput(val)
            if (val.startsWith('@')) {
              const query = val.slice(1).toLowerCase()
              setAtSuggestions(talkOptions.filter(o => o.title.toLowerCase().includes(query)))
              setSelectedSuggestionIndex(0)
            } else {
              setAtSuggestions(null)
              setSelectedSuggestionIndex(0)
            }
          }}
          onKeyDown={e => {
            if (atSuggestions && atSuggestions.length > 0) {
              if (e.key === 'ArrowDown') {
                e.preventDefault()
                setSelectedSuggestionIndex(prev => (prev + 1) % atSuggestions.length)
                return
              }
              if (e.key === 'ArrowUp') {
                e.preventDefault()
                setSelectedSuggestionIndex(
                  prev => (prev - 1 + atSuggestions.length) % atSuggestions.length,
                )
                return
              }
              if (e.key === 'Enter' || e.key === 'Tab') {
                e.preventDefault()
                const safeIdx =
                  selectedSuggestionIndex < atSuggestions.length ? selectedSuggestionIndex : 0
                const opt = atSuggestions[safeIdx] ?? atSuggestions[0]
                if (opt) {
                  applySuggestion(opt)
                }
                return
              }
              if (e.key === 'Escape') {
                e.preventDefault()
                e.stopPropagation()
                setAtSuggestions(null)
                setSelectedSuggestionIndex(0)
                return
              }
            }

            const history = commandHistoryRef.current
            if (e.key === 'ArrowUp' && !atSuggestions?.length) {
              if (history.length === 0) return
              e.preventDefault()
              if (historyIndexRef.current === null) {
                draftInputRef.current = input
                historyIndexRef.current = history.length - 1
              } else if (historyIndexRef.current > 0) {
                historyIndexRef.current -= 1
              }
              setInput(history[historyIndexRef.current])
            } else if (e.key === 'ArrowDown' && !atSuggestions?.length) {
              if (historyIndexRef.current === null) return
              e.preventDefault()
              if (historyIndexRef.current < history.length - 1) {
                historyIndexRef.current += 1
                setInput(history[historyIndexRef.current])
              } else {
                historyIndexRef.current = null
                setInput(draftInputRef.current)
              }
            }
          }}
          disabled={gameOver}
          readOnly={busy}
          autoFocus
        />
        <button
          type="submit"
          disabled={busy || gameOver || !input.trim()}
          className="px-4 py-2 rounded bg-pine text-surface text-sm font-semibold transition duration-200 hover:brightness-110 active:scale-[0.98] disabled:opacity-50 cursor-pointer"
        >
          {t('hud.send')}
        </button>
      </form>
    </div>
  )
}
