import type * as api from '../api'
import StatusPanel from './StatusPanel'
import { formatClockLabel, useI18n } from '../i18n'

interface FolioPanelProps {
  uiSnapshot: api.UiSnapshot
  onTakeItem: (itemId: string) => void
  onCommand?: (command: string, display?: string) => void
  onTakeFromMember?: (memberId: string, itemId: string) => void
  onGiveToMember?: (memberId: string, itemLabel: string) => void
  onOpenPanel: (panel: string) => void
}

export default function FolioPanel({
  uiSnapshot,
  onTakeItem,
  onCommand,
  onTakeFromMember,
  onGiveToMember,
  onOpenPanel,
}: FolioPanelProps) {
  const { t, locale } = useI18n()
  return (
    <div>
      <div className="pb-3 border-b border-subtle/50 mb-1">
        <span className="text-[10px] font-mono uppercase tracking-widest text-muted block mb-1">
          {t('hud.currentLocation')}
        </span>
        <h3 className="text-xl font-bold font-prose text-text tracking-tight">
          {uiSnapshot.current_room_name}
          {uiSnapshot.current_room_floor && (
            <span className="text-muted text-sm font-mono ml-2 font-normal">({uiSnapshot.current_room_floor})</span>
          )}
        </h3>
        <div className="flex items-center gap-2.5 text-xs text-muted mt-1 font-mono">
          {uiSnapshot.show_clock !== false && (
            <span>{t('hud.day', { day: uiSnapshot.day_number })}{uiSnapshot.time_label ? ` — ${formatClockLabel(uiSnapshot.time_label, locale)}` : ''}</span>
          )}
          {uiSnapshot.followed_actor_name && (
            <>
              <span className="text-muted/40">&bull;</span>
              <span className="text-foam">{t('hud.followingActor', { name: uiSnapshot.followed_actor_name })}</span>
            </>
          )}
        </div>
      </div>

      <StatusPanel
        uiSnapshot={uiSnapshot}
        onTakeItem={onTakeItem}
        onCommand={onCommand}
        onTakeFromMember={onTakeFromMember}
        onGiveToMember={onGiveToMember}
        onOpenPanel={onOpenPanel}
        hideLocation
      />
    </div>
  )
}
