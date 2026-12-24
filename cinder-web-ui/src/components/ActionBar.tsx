import { memo } from 'react'
import * as api from '../api'
import { titleize } from '../utils/text'
import { useI18n } from '../i18n'

export function getActionMeta(
  action: Pick<api.ActionBarAction, 'id' | 'label' | 'panel_config'>,
): { borderClass: string; textClass: string; bgClass: string } {
  const id = action.id.toLowerCase()
  const lbl = action.label.toLowerCase()
  const dataSource = action.panel_config?.data_source
  if (id === 'menu') {
    return { borderClass: 'border-pine hover:border-foam', textClass: 'text-foam font-semibold', bgClass: 'bg-pine/20 hover:bg-pine/30' }
  }
  if (id.includes('look') || lbl.includes('look')) {
    return { borderClass: 'border-iris/40 hover:border-iris', textClass: 'text-iris', bgClass: 'bg-iris/10 hover:bg-iris/20' }
  }
  if (id.includes('move') || lbl.includes('move') || dataSource === 'exits') {
    return { borderClass: 'border-pine/40 hover:border-pine', textClass: 'text-foam', bgClass: 'bg-pine/10 hover:bg-pine/20' }
  }
  if (id.includes('attack') || lbl.includes('attack') || id.includes('strike')) {
    return { borderClass: 'border-love/40 hover:border-love', textClass: 'text-love font-medium', bgClass: 'bg-love/10 hover:bg-love/20' }
  }
  if (id.includes('speak') || lbl.includes('talk') || id.includes('talk')) {
    return { borderClass: 'border-rose/40 hover:border-rose', textClass: 'text-rose', bgClass: 'bg-rose/10 hover:bg-rose/20' }
  }
  if (dataSource === 'craftable_items') {
    return { borderClass: 'border-gold/40 hover:border-gold', textClass: 'text-gold font-medium', bgClass: 'bg-gold/10 hover:bg-gold/20' }
  }
  if (id.includes('take') || lbl.includes('take') || id.includes('item') || id.includes('equip')) {
    return { borderClass: 'border-gold/40 hover:border-gold', textClass: 'text-gold', bgClass: 'bg-gold/10 hover:bg-gold/20' }
  }
  if (id.includes('give') || lbl.includes('give')) {
    return { borderClass: 'border-pine/40 hover:border-pine', textClass: 'text-foam', bgClass: 'bg-pine/10 hover:bg-pine/20' }
  }
  if (id.includes('follow') || lbl.includes('follow') || dataSource === 'follow_actors') {
    return { borderClass: 'border-pine/40 hover:border-pine', textClass: 'text-foam', bgClass: 'bg-pine/10 hover:bg-pine/20' }
  }
  return { borderClass: 'border-subtle hover:border-text/40', textClass: 'text-text', bgClass: 'bg-overlay hover:bg-highlight-low' }
}

export interface ActionBarProps {
  actions: api.ActionBarAction[]
  roomItems?: api.InventoryItem[]
  hasOverflow: boolean
  busy: boolean
  gameOver: boolean
  onAction: (action: api.ActionBarAction) => void
  onTakeItem?: (item: api.InventoryItem) => void
  onToggleOverflow: () => void
}

export const ActionBar = memo(function ActionBar({
  actions,
  hasOverflow,
  busy,
  gameOver,
  onAction,
  onToggleOverflow,
}: ActionBarProps) {
  const { t } = useI18n()
  return (
    <div className="border-t border-subtle/50 bg-surface/90">
      <div className="max-w-2xl mx-auto flex flex-wrap items-center gap-1.5 px-4 py-2">
        {actions.map((action, idx) => {
          const isCooldown = typeof action.cooldown_remaining === 'number' && action.cooldown_remaining > 0
          const meta = getActionMeta(action)
          // A shortcut of 0 means "none" (the number keys are for the bar's own actions).
          const shortcutNum = action.shortcut === 0 ? undefined : (action.shortcut ?? (idx < 9 ? idx + 1 : undefined))
          const label = titleize(action.label)
          const tooltip = isCooldown
            ? t('hud.cooldownTurns', { count: action.cooldown_remaining ?? 0 })
            : (shortcutNum ? t('hud.shortcut', { n: shortcutNum }) : t('hud.action'))
          const visualClasses = isCooldown
            ? 'border-subtle/40 bg-overlay/30 text-muted opacity-55 cursor-not-allowed'
            : `cursor-pointer ${meta.borderClass} ${meta.bgClass} ${meta.textClass}`
          return (
            <button
              key={action.id}
              onClick={() => onAction(action)}
              disabled={busy || gameOver || isCooldown}
              title={tooltip}
              className={`px-2.5 py-1 rounded-md border text-xs sm:text-sm font-medium flex items-center gap-1 transition-all duration-150 active:scale-[0.97] disabled:opacity-50 ${visualClasses}`}
            >
              <span>{label}</span>
              {isCooldown ? (
                <span className="font-mono text-[10px] ml-1 px-1.5 py-0.5 rounded bg-surface/80 border border-subtle/50 text-muted select-none font-semibold">
                  ({action.cooldown_remaining})
                </span>
              ) : (
                shortcutNum && (
                  <span className="hidden sm:inline-block font-mono text-[10px] opacity-40 ml-0.5 select-none">
                    {shortcutNum}
                  </span>
                )
              )}
            </button>
          )
        })}

        {hasOverflow && (
          <button
            onClick={onToggleOverflow}
            disabled={busy || gameOver}
            aria-label={t('hud.moreActions')}
            title={t('hud.moreActionsShortcut')}
            className="px-2.5 py-1 rounded-md bg-overlay hover:bg-highlight-low border border-subtle text-muted hover:text-text text-xs sm:text-sm font-medium transition-all duration-150 active:scale-[0.97] disabled:opacity-50 cursor-pointer flex items-center gap-1"
          >
            <span className="font-mono text-xs tracking-widest px-0.5">&hellip;</span>
            <span className="hidden sm:inline-block font-mono text-[10px] opacity-40 ml-0.5 select-none">
              0
            </span>
          </button>
        )}
      </div>
    </div>
  )
})

export default ActionBar
