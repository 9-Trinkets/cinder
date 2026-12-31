import * as api from '../../api'
import Section from '../Section'
import { titleize } from '../../utils/text'
import { useI18n } from '../../i18n'

interface DisplayItem {
  key: string
  label: string
  count: number
  alwaysShowCount?: boolean
}

function SheetItemList({ items }: { items: DisplayItem[] }) {
  return (
    <ul className="divide-y divide-subtle/35">
      {items.map(item => (
        <li
          key={item.key}
          className="flex items-baseline justify-between gap-3 py-1.5 first:pt-0 last:pb-0 text-sm"
        >
          <span className="min-w-0 truncate text-text">{item.label}</span>
          {(item.alwaysShowCount || item.count > 1) && (
            <span className="shrink-0 font-mono text-xs text-muted tabular-nums">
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
    <Section title={t('hud.equipped')}>
      <ul className="divide-y divide-subtle/35">
        {items.map((item, i) => (
          <li
            key={item.id ?? `${item.slot}-${i}`}
            className="flex items-baseline justify-between gap-3 py-1.5 first:pt-0 last:pb-0 text-sm"
          >
            <span className="shrink-0 text-xs text-muted">{titleize(item.slot)}</span>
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

  const ungrouped: DisplayItem[] = []
  if (currency) {
    ungrouped.push({
      key: '__currency__',
      label: titleize(currency.label),
      count: currency.amount,
      alwaysShowCount: true,
    })
  }
  for (const [i, item] of inventory.filter(it => !it.group).entries()) {
    ungrouped.push({
      key: item.id ?? `${item.label}-${i}`,
      label: titleize(item.label.replace(/_/g, ' ')),
      count: item.count,
    })
  }

  const equipmentItems: DisplayItem[] = []
  const groups = new Map<string, DisplayItem[]>()
  for (const [i, item] of inventory.filter(it => it.group).entries()) {
    const heading = item.group as string
    const entry: DisplayItem = {
      key: item.id ?? `${item.label}-${i}`,
      label: titleize(item.label.replace(/_/g, ' ')),
      count: item.count,
    }
    if (heading === 'equipment') {
      equipmentItems.push(entry)
    } else {
      groups.set(heading, [...(groups.get(heading) ?? []), entry])
    }
  }

  return (
    <div className="space-y-6">
      {equipmentItems.length > 0 && (
        <Section title={t('hud.itemGroupEquipment')}>
          <SheetItemList items={equipmentItems} />
        </Section>
      )}
      {ungrouped.length > 0 && (
        <Section title={defaultHeading || t('hud.inventory')}>
          <SheetItemList items={ungrouped} />
        </Section>
      )}
      {Array.from(groups.entries()).map(([heading, items]) => (
        <Section key={heading} title={heading}>
          <SheetItemList items={items} />
        </Section>
      ))}
    </div>
  )
}
