import * as api from '../../api'
import Section from '../Section'
import { titleize } from '../../utils/text'
import { useI18n } from '../../i18n'

export function EquippedSection({
  items,
  canUnequip,
  onCommand,
}: {
  items: api.EquippedItem[]
  canUnequip?: boolean
  onCommand?: (command: string, display?: string) => void
}) {
  const { t } = useI18n()
  if (items.length === 0) return null

  return (
    <Section title={t('hud.equipped')}>
      <ul className="space-y-1">
        {items.map((item, i) => (
          <li key={i} className="text-text text-xs flex items-center justify-between gap-2 py-0.5">
            <span>
              • <span className="text-muted">{item.slot}:</span> {item.label}
            </span>
            {canUnequip && onCommand && item.id ? (
              <button
                type="button"
                onClick={() => onCommand(`unequip ${item.id}`, `${t('hud.unequip')} ${item.label}`)}
                className="shrink-0 text-[10px] px-1.5 py-0.5 rounded border border-subtle bg-surface hover:bg-overlay hover:border-muted text-muted hover:text-text transition-colors cursor-pointer"
              >
                {t('hud.unequip')}
              </button>
            ) : null}
          </li>
        ))}
      </ul>
    </Section>
  )
}

export function InventorySection({
  inventory,
  currency,
  defaultHeading,
  canUse,
  canEquip,
  onCommand,
}: {
  inventory: api.InventoryItem[]
  currency?: api.CurrencyBalance
  defaultHeading?: string
  canUse?: boolean
  canEquip?: boolean
  onCommand?: (command: string, display?: string) => void
}) {
  const { t } = useI18n()
  if (inventory.length === 0 && !currency) return null

  const ungrouped = inventory.filter(item => !item.group)
  const groups = new Map<string, api.InventoryItem[]>()
  for (const item of inventory.filter(item => item.group)) {
    const heading = item.group as string
    groups.set(heading, [...(groups.get(heading) ?? []), item])
  }

  const renderList = (items: api.InventoryItem[]) => (
    <ul className="space-y-1">
      {items.map((item, i) => (
        <li key={i} className="text-text text-xs flex items-center justify-between gap-1.5 py-0.5">
          <span className="min-w-0 truncate">
            • {titleize(item.label.replace(/_/g, ' '))}
            {item.count > 1 ? (
              <span className="text-muted font-mono text-[11px] ml-1.5">×{item.count}</span>
            ) : null}
          </span>
          {onCommand && (
            <span className="shrink-0 flex items-center gap-1">
              {canUse && item.use_command ? (
                <button
                  type="button"
                  onClick={() =>
                    onCommand(item.use_command!, item.use_label || `${t('hud.use')} ${item.label}`)
                  }
                  title={item.use_label}
                  className="text-[10px] px-1.5 py-0.5 rounded border border-gold/40 bg-gold/10 hover:bg-gold/20 text-gold transition-colors cursor-pointer"
                >
                  {t('hud.use')}
                </button>
              ) : null}
              {canEquip && item.equippable && item.id ? (
                <button
                  type="button"
                  onClick={() => onCommand(`equip ${item.id}`, `${t('hud.equip')} ${item.label}`)}
                  className="text-[10px] px-1.5 py-0.5 rounded border border-subtle bg-surface hover:bg-overlay hover:border-muted text-muted hover:text-text transition-colors cursor-pointer"
                >
                  {t('hud.equip')}
                </button>
              ) : null}
            </span>
          )}
        </li>
      ))}
    </ul>
  )

  const currencyBadge = currency ? (
    <span className="normal-case tracking-normal font-mono text-[11px] font-semibold text-gold tabular-nums">
      {currency.amount} {currency.label}
    </span>
  ) : undefined

  return (
    <>
      {(ungrouped.length > 0 || currency) && (
        <Section title={defaultHeading || t('hud.inventory')} badge={currencyBadge}>
          {ungrouped.length > 0 ? (
            renderList(ungrouped)
          ) : (
            <p className="text-muted text-xs italic">{t('hud.nothingAvailable')}</p>
          )}
        </Section>
      )}
      {Array.from(groups.entries()).map(([heading, items]) => (
        <Section key={heading} title={heading}>
          {renderList(items)}
        </Section>
      ))}
    </>
  )
}

export function RoomItemsSection({
  roomItems,
  heading,
  onTakeItem,
}: {
  roomItems?: api.InventoryItem[]
  heading?: string
  onTakeItem?: (itemId: string) => void
}) {
  const { t } = useI18n()
  if (!roomItems || roomItems.length === 0) return null

  const groups = new Map<string, api.InventoryItem[]>()
  const order: string[] = []
  for (const item of roomItems) {
    const key = item.label
    if (!groups.has(key)) {
      groups.set(key, [])
      order.push(key)
    }
    groups.get(key)!.push(item)
  }

  const consolidatedItems: api.InventoryItem[] = order.map(key => {
    const list = groups.get(key)!
    const totalCount = list.reduce((sum, it) => sum + (it.count || 1), 0)
    return {
      label: key,
      count: totalCount,
      id: list[0].id,
    }
  })

  return (
    <Section title={heading || t('hud.onTheGround')}>
      <ul className="space-y-0.5">
        {consolidatedItems.map((item, i) => (
          <li key={i} className="text-text text-xs">
            {onTakeItem && item.id ? (
              <button
                type="button"
                onClick={() => onTakeItem(item.id!)}
                className="hover:opacity-80 cursor-pointer text-left inline-flex items-center gap-1.5"
              >
                <span>
                  {t('hud.takeItem', { item: titleize(item.label.replace(/_/g, ' ')) })}
                </span>
                {item.count > 1 ? (
                  <span className="text-text font-mono text-[11px] px-1.5 py-0.5 rounded bg-surface border border-subtle">
                    ×{item.count}
                  </span>
                ) : null}
              </button>
            ) : (
              <span className="inline-flex items-center gap-1.5">
                <span>• {titleize(item.label.replace(/_/g, ' '))}</span>
                {item.count > 1 ? (
                  <span className="text-text font-mono text-[11px] px-1.5 py-0.5 rounded bg-surface border border-subtle">
                    ×{item.count}
                  </span>
                ) : null}
              </span>
            )}
          </li>
        ))}
      </ul>
    </Section>
  )
}
