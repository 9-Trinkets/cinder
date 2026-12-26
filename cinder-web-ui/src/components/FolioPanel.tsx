import type * as api from '../api'
import Minimap from './Minimap'
import Section from './Section'
import { HudPartyList, HudVitals } from './status/CharacterSections'
import { formatClockLabel, useI18n } from '../i18n'

interface FolioPanelProps {
  uiSnapshot: api.UiSnapshot
  onOpenPanel: (panel: string) => void
  onOpenSheet: () => void
}

/**
 * Calm, breathable always-on HUD rail for desktop (`lg+`). Uses the same
 * section rhythm and meter geometry as the Folio Sheet, with zero badges.
 */
export default function FolioPanel({
  uiSnapshot,
  onOpenPanel,
  onOpenSheet,
}: FolioPanelProps) {
  const { t, locale } = useI18n()
  const sections = uiSnapshot.sidebar_sections
  const showMap = sections.includes('map') && Boolean(uiSnapshot.minimap)
  const showVitals = sections.includes('vitals')
  const showLevel = sections.includes('level')
  const showParty = sections.includes('party') && uiSnapshot.party.length > 0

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

        {showParty && (
          <HudPartyList
            party={uiSnapshot.party}
            levelsRevealed={showLevel}
            onOpenPanel={onOpenPanel}
          />
        )}
      </div>

      <div className="mt-auto pt-4 border-t border-subtle/50">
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
