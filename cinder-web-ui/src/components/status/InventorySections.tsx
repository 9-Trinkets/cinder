import * as api from '../../api'
import Section from '../Section'
import { titleize } from '../../utils/text'
import { useI18n } from '../../i18n'

function CountBadge({ value, accent }: { value: number | string; accent?: 'gold' }) {
  return (
    <span
      className={`normal-case tracking-normal font-mono text-[11px] tabular-nums ${
        accent === 'gold' ? 'font-semibold text-gold' : 'text-muted'
      }`}
    >
      {value}
    </span>
  )
}

function SidebarItemList({ items }: { items: api.InventoryItem[] }) {
  return (
    <ul className="space-y-1">
      {items.map((item, i) => (
        <li key={item.id ?? `${item.label}-${i}`} className="flex items-baseline justify-between gap-2 text-xs">
          <span className="min-w-0 truncate text-text">
            {titleize(item.label.replace(/_/g, ' '))}
          </span>
          {item.count > 1 && (
            <span className="shrink-0 font-mono text-[11px] text-muted tabular-nums">
              ×{item.count}
            </span>
          )}
        </li>
      ))}
    </ul>
  )
}

export function EquippedSection({ items }: { items: api.EquippedItem[] }) {
  const { t } = useI18n()
  if (items.length === 0) return null

  return (
    <Section title={t('hud.equipped')} badge={<CountBadge value={items.length} />}>
      <ul className="space-y-1">
        {items.map((item, i) => (
          <li key={item.id ?? `${item.slot}-${i}`} className="flex items-baseline justify-between gap-2 text-xs">
            <span className="shrink-0 text-muted">{titleize(item.slot)}</span>
            <span className="min-w-0 truncate text-right text-text">{item.label}</span>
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
}: {
  inventory: api.InventoryItem[]
  currency?: api.CurrencyBalance
  defaultHeading?: string
}) {
  const { t } = useI18n()
  if (inventory.length === 0 && !currency) return null

  const ungrouped = inventory.filter(item => !item.group)
  const groups = new Map<string, api.InventoryItem[]>()
  for (const item of inventory.filter(item => item.group)) {
    const heading = item.group as string
    groups.set(heading, [...(groups.get(heading) ?? []), item])
  }

  const totalUngrouped = ungrouped.reduce((sum, item) => sum + (item.count || 1), 0)
  const headerBadge = currency ? (
    <CountBadge value={`${currency.amount} ${currency.label}`} accent="gold" />
  ) : totalUngrouped > 0 ? (
    <CountBadge value={totalUngrouped} />
  ) : undefined

  return (
    <>
      {(ungrouped.length > 0 || currency) && (
        <Section title={defaultHeading || t('hud.inventory')} badge={headerBadge}>
          {ungrouped.length > 0 ? (
            <SidebarItemList items={ungrouped} />
          ) : (
            <p className="text-muted text-xs italic">{t('hud.nothingAvailable')}</p>
          )}
        </Section>
      )}
      {Array.from(groups.entries()).map(([heading, items]) => {
        const groupTotal = items.reduce((sum, item) => sum + (item.count || 1), 0)
        return (
          <Section key={heading} title={heading} badge={<CountBadge value={groupTotal} />}>
            <SidebarItemList items={items} />
          </Section>
        )
      })}
    </>
  )
}

export function RoomItemsSection({
  roomItems,
  heading,
}: {
  roomItems?: api.InventoryItem[]
  heading?: string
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

  const totalCount = consolidatedItems.reduce((sum, it) => sum + (it.count || 1), 0)

  return (
    <Section
      title={heading || t('hud.onTheGround')}
      badge={<CountBadge value={totalCount} accent="gold" />}
    >
      <SidebarItemList items={consolidatedItems} />
    </Section>
  )
}
