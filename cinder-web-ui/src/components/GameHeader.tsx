import type * as api from '../api'
import { formatClockLabel, useI18n } from '../i18n'

interface GameHeaderProps {
  uiSnapshot: api.UiSnapshot | null
  busy: boolean
  showSidebar: boolean
  unreadQuestCount?: number
  onBack: () => void
  onOpenMenu: () => void
  onOpenFolio: () => void
  onOpenQuests: () => void
  onToggleSidebar: () => void
  onLogout: () => void
}

export default function GameHeader({
  uiSnapshot,
  busy,
  showSidebar,
  unreadQuestCount = 0,
  onBack,
  onOpenMenu,
  onOpenFolio,
  onOpenQuests,
  onToggleSidebar,
  onLogout,
}: GameHeaderProps) {
  const { t, locale } = useI18n()
  const showQuests = Boolean(uiSnapshot?.sidebar_sections.includes('quests'))
  const hasUnreadQuests = unreadQuestCount > 0
  const hasReadyQuest = Boolean(
    uiSnapshot?.quests.some(q => q.status === 'active' && q.ready_to_turn_in),
  )

  return (
    <>
      <header className="sticky top-0 z-10 bg-surface flex items-center justify-between gap-3 px-4 py-3 border-b border-subtle shrink-0">
        <div className="flex items-center gap-2">
          <button
            onClick={onBack}
            className="text-sm text-muted hover:text-text cursor-pointer"
          >
            &larr; {t('hud.back')}
          </button>
          <button
            type="button"
            onClick={onOpenMenu}
            disabled={busy}
            className="text-sm px-2.5 py-1 rounded bg-overlay border border-subtle text-text transition duration-200 hover:brightness-110 active:scale-[0.98] disabled:opacity-50 cursor-pointer"
          >
            {t('hud.menu')}
          </button>
        </div>
        <div className="flex items-center gap-2.5">
          {uiSnapshot && (
            <>
              {showQuests && (
                <button
                  type="button"
                  onClick={onOpenQuests}
                  className={`hidden lg:inline-flex items-center gap-1.5 text-xs font-mono uppercase tracking-wider px-2.5 py-1 rounded border transition-colors cursor-pointer ${
                    hasUnreadQuests || hasReadyQuest
                      ? 'border-gold/55 text-gold bg-gold/10 hover:border-gold'
                      : 'border-subtle text-muted hover:text-text hover:border-muted'
                  }`}
                  title={t('hud.questsShortcut')}
                >
                  {t('hud.quests')}
                  {hasUnreadQuests && (
                    <span className="inline-flex items-center justify-center min-w-[1.1rem] h-[1.1rem] px-1 rounded-full bg-gold text-canvas text-[10px] font-bold leading-none tabular-nums">
                      {unreadQuestCount}
                    </span>
                  )}
                </button>
              )}
              <button
                type="button"
                onClick={onOpenFolio}
                className="hidden lg:inline-flex items-center text-xs font-mono uppercase tracking-wider px-2.5 py-1 rounded border border-subtle text-muted hover:text-text hover:border-muted transition-colors cursor-pointer"
                title={t('hud.folioShortcut')}
              >
                {t('hud.folio')}
              </button>
              <button
                type="button"
                onClick={onToggleSidebar}
                aria-pressed={showSidebar}
                aria-label={showSidebar ? t('hud.hideFolioSidebar') : t('hud.showFolioSidebar')}
                title={showSidebar ? t('hud.hideFolioSidebar') : t('hud.showFolioSidebar')}
                className={`hidden lg:inline-flex items-center justify-center p-1.5 rounded border transition-colors cursor-pointer ${
                  showSidebar
                    ? 'border-subtle text-text bg-overlay/50 hover:border-muted'
                    : 'border-subtle text-muted hover:text-text hover:border-muted'
                }`}
              >
                <svg
                  className="w-3.5 h-3.5"
                  viewBox="0 0 16 16"
                  fill="none"
                  stroke="currentColor"
                  strokeWidth="1.4"
                  aria-hidden="true"
                >
                  <rect x="1.5" y="2.5" width="13" height="11" rx="1.5" />
                  <line x1="10.5" y1="2.5" x2="10.5" y2="13.5" />
                </svg>
              </button>
            </>
          )}
          <button
            onClick={onLogout}
            className="text-sm text-muted transition duration-200 hover:text-love active:scale-[0.98] cursor-pointer"
          >
            {t('hud.logout')}
          </button>
        </div>
      </header>

      {uiSnapshot && (
        <div className="lg:hidden w-full border-b border-subtle/60 bg-canvas/60 flex items-stretch">
          <button
            type="button"
            onClick={onOpenFolio}
            className="flex-1 min-w-0 text-left px-4 py-2.5 hover:bg-overlay/40 transition-colors cursor-pointer flex items-center justify-between"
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
          {showQuests && (
            <button
              type="button"
              onClick={onOpenQuests}
              className={`shrink-0 inline-flex items-center gap-1.5 px-3.5 py-2.5 border-l border-subtle/60 text-xs font-mono uppercase tracking-widest transition-colors cursor-pointer ${
                hasUnreadQuests || hasReadyQuest
                  ? 'text-gold bg-gold/10 hover:bg-gold/15'
                  : 'text-muted/80 hover:text-text hover:bg-overlay/40'
              }`}
              aria-label={t('hud.questJournal')}
            >
              {t('hud.quests')}
              {hasUnreadQuests && (
                <span className="inline-flex items-center justify-center min-w-[1.05rem] h-[1.05rem] px-1 rounded-full bg-gold text-canvas text-[10px] font-bold leading-none tabular-nums">
                  {unreadQuestCount}
                </span>
              )}
            </button>
          )}
        </div>
      )}
    </>
  )
}
