import type * as api from '../api'
import StatusPanel from './StatusPanel'
import { formatClockLabel, useI18n } from '../i18n'

interface FolioPanelProps {
  uiSnapshot: api.UiSnapshot
  onOpenPanel: (panel: string) => void
}

export default function FolioPanel({ uiSnapshot, onOpenPanel }: FolioPanelProps) {
  const { t, locale } = useI18n()
  return (
    <div>
      <div className="pb-2.5 border-b border-subtle/50 mb-1">
        <span className="text-[10px] font-mono uppercase tracking-widest text-muted block mb-0.5">
          {t('hud.currentLocation')}
        </span>
        <h3 className="text-base font-semibold font-prose text-text leading-snug tracking-tight">
          {uiSnapshot.current_room_name}
          {uiSnapshot.current_room_floor && (
            <span className="text-muted text-xs font-mono ml-1.5 font-normal">
              ({uiSnapshot.current_room_floor})
            </span>
          )}
        </h3>
        {(uiSnapshot.show_clock !== false || uiSnapshot.followed_actor_name) && (
          <div className="flex items-center gap-2 text-xs text-muted mt-1 font-mono">
            {uiSnapshot.show_clock !== false && (
              <span>
                {t('hud.day', { day: uiSnapshot.day_number })}
                {uiSnapshot.time_label ? ` — ${formatClockLabel(uiSnapshot.time_label, locale)}` : ''}
              </span>
            )}
            {uiSnapshot.followed_actor_name && (
              <>
                {uiSnapshot.show_clock !== false && <span className="text-muted/40">&bull;</span>}
                <span className="text-foam">
                  {t('hud.followingActor', { name: uiSnapshot.followed_actor_name })}
                </span>
              </>
            )}
          </div>
        )}
      </div>

      <StatusPanel uiSnapshot={uiSnapshot} onOpenPanel={onOpenPanel} hideLocation />
    </div>
  )
}
