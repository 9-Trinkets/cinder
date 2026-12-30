import type * as api from '../api'
import Minimap from './Minimap'
import Section from './Section'
import { HudVitals } from './status/CharacterSections'
import { formatClockLabel, useI18n } from '../i18n'

interface FolioPanelProps {
  uiSnapshot: api.UiSnapshot
}

/**
 * Calm, breathable read-only HUD rail for desktop (`lg+`). Uses the same
 * section rhythm and meter geometry as the Folio Sheet, with zero badges.
 */
export default function FolioPanel({ uiSnapshot }: FolioPanelProps) {
  const { t, locale } = useI18n()
  const sections = uiSnapshot.sidebar_sections
  const showMap = sections.includes('map') && Boolean(uiSnapshot.minimap)
  const showVitals = sections.includes('vitals')
  const showLevel = sections.includes('level')

  return (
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
  )
}
