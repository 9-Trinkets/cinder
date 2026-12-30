import type * as api from '../api'
import Minimap from './Minimap'
import Section from './Section'
import { HudVitals } from './status/CharacterSections'
import { formatClockLabel, useI18n } from '../i18n'

interface FolioPanelProps {
  uiSnapshot: api.UiSnapshot
  onOpenSheet: () => void
  onOpenQuests: () => void
}

/**
 * Calm, breathable read-only HUD rail for desktop (`lg+`). Uses the same
 * section rhythm and meter geometry as the Folio Sheet, with zero badges.
 */
export default function FolioPanel({
  uiSnapshot,
  onOpenSheet,
  onOpenQuests,
}: FolioPanelProps) {
  const { t, locale } = useI18n()
  const sections = uiSnapshot.sidebar_sections
  const showMap = sections.includes('map') && Boolean(uiSnapshot.minimap)
  const showVitals = sections.includes('vitals')
  const showLevel = sections.includes('level')
  const showQuests = sections.includes('quests')
  const activeQuestCount =
    uiSnapshot.quests.length > 0
      ? uiSnapshot.quests.filter(q => q.status === 'active').length
      : uiSnapshot.objectives.length
  const hasReadyQuest = uiSnapshot.quests.some(
    q => q.status === 'active' && q.ready_to_turn_in,
  )

  return (
    <div className="flex flex-col flex-1 min-h-0 gap-6">
      <div className="space-y-6">
        <header>
          <div className="text-[11px] font-mono uppercase tracking-[0.14em] text-muted">
            {uiSnapshot.current_room_floor || t('hud.location')}
          </div>
          <h3 className="mt-1 text-lg font-semibold font-prose text-text leading-snug tracking-tight">
            {uiSnapshot.current_room_name}
          </h3>
          {(uiSnapshot.show_clock !== false || uiSnapshot.followed_actor_name) && (
            <div className="mt-1.5 flex flex-wrap items-center gap-x-2 gap-y-0.5 text-xs text-muted font-mono">
              {uiSnapshot.show_clock !== false && (
                <span>
                  {t('hud.day', { day: uiSnapshot.day_number })}
                  {uiSnapshot.time_label
                    ? ` — ${formatClockLabel(uiSnapshot.time_label, locale)}`
                    : ''}
                </span>
              )}
              {uiSnapshot.followed_actor_name && (
                <>
                  {uiSnapshot.show_clock !== false && (
                    <span className="text-muted/40">&bull;</span>
                  )}
                  <span className="text-foam">
                    {t('hud.followingActor', { name: uiSnapshot.followed_actor_name })}
                  </span>
                </>
              )}
            </div>
          )}
        </header>

        {showMap && uiSnapshot.minimap && (
          <Section title={uiSnapshot.ui_text.minimap_sidebar_label || t('hud.map')}>
            <Minimap map={uiSnapshot.minimap} uiText={uiSnapshot.ui_text} />
          </Section>
        )}

        <HudVitals
          player={uiSnapshot.player}
          showVitals={showVitals}
          showLevel={showLevel}
        />
      </div>

      <div className="mt-auto pt-4 border-t border-subtle/50 space-y-2">
        {showQuests && (
          <button
            type="button"
            onClick={onOpenQuests}
            title={t('hud.questsShortcut')}
            className={`group w-full flex items-center justify-between gap-2 px-3.5 py-2.5 rounded-lg border text-[13px] font-medium transition-colors cursor-pointer ${
              hasReadyQuest
                ? 'border-gold/50 bg-gold/[0.08] text-text hover:bg-gold/15 hover:border-gold/70'
                : 'border-subtle/70 bg-canvas/30 text-text/90 hover:bg-overlay/50 hover:border-muted/60'
            }`}
          >
            <span className="flex items-center gap-2 min-w-0">
              <span className="truncate">
                {uiSnapshot.ui_text.quests_sidebar_label || t('hud.openQuests')}
              </span>
              {activeQuestCount > 0 && (
                <span
                  className={`font-mono text-[10px] tabular-nums px-1.5 py-0.5 rounded-full ${
                    hasReadyQuest
                      ? 'bg-gold/20 text-gold'
                      : 'bg-overlay/80 text-muted'
                  }`}
                >
                  {activeQuestCount}
                </span>
              )}
            </span>
            <span className="flex items-center gap-2 shrink-0">
              <kbd className="font-mono text-[10px] px-1.5 py-0.5 rounded border border-subtle/70 bg-surface text-muted">
                Q
              </kbd>
              <span className="text-muted group-hover:text-text group-hover:translate-x-0.5 transition-all">
                &rsaquo;
              </span>
            </span>
          </button>
        )}
        <button
          type="button"
          onClick={onOpenSheet}
          title={t('hud.folioShortcut')}
          className="group w-full flex items-center justify-between gap-2 px-3.5 py-2.5 rounded-lg border border-subtle/70 bg-canvas/30 text-[13px] font-medium text-text/90 hover:bg-overlay/50 hover:border-muted/60 transition-colors cursor-pointer"
        >
          <span>{t('hud.openFolio')}</span>
          <span className="flex items-center gap-2">
            <kbd className="font-mono text-[10px] px-1.5 py-0.5 rounded border border-subtle/70 bg-surface text-muted">
              C
            </kbd>
            <span className="text-muted group-hover:text-text group-hover:translate-x-0.5 transition-all">
              &rsaquo;
            </span>
          </span>
        </button>
      </div>
    </div>
  )
}
