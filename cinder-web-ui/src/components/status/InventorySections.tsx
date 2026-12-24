import * as api from '../../api'
import Section from '../Section'
import { titleize } from '../../utils/text'
import { useI18n } from '../../i18n'

export function EquippedSection({ items }: { items: api.EquippedItem[] }) {
  const { t } = useI18n()
  if (items.length === 0) return null

  return (
    <Section title={t('hud.equipped')}>
      <ul className="space-y-0.5">
        {items.map((item, i) => (
          <li key={i} className="text-text text-xs">
            • <span className="text-muted">{item.slot}:</span> {item.label}
          </li>
        ))}
      </ul>
    </Section>
  )
}

export function InventorySection({
  inventory,
  defaultHeading,
}: {
  inventory: api.InventoryItem[]
  defaultHeading?: string
}) {
  const { t } = useI18n()
  if (inventory.length === 0) return null

  const ungrouped = inventory.filter(item => !item.group)
  const groups = new Map<string, api.InventoryItem[]>()
  for (const item of inventory.filter(item => item.group)) {
    const heading = item.group as string
    groups.set(heading, [...(groups.get(heading) ?? []), item])
  }

  const renderList = (items: api.InventoryItem[]) => (
    <ul className="space-y-0.5">
      {items.map((item, i) => (
        <li key={i} className="text-text text-xs flex items-center justify-between py-0.5">
          <span>• {titleize(item.label.replace(/_/g, ' '))}</span>
          {item.count > 1 ? (
            <span className="text-text font-mono text-[11px] px-1.5 py-0.5 rounded bg-surface border border-subtle">
              ×{item.count}
            </span>
          ) : null}
        </li>
      ))}
    </ul>
  )

  return (
    <>
      {ungrouped.length > 0 && (
        <Section title={defaultHeading || t('hud.inventory')}>{renderList(ungrouped)}</Section>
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

export function RoomConsumablesSection({ groups }: { groups: api.RoomConsumableGroup[] }) {
  const { t } = useI18n()
  if (groups.length === 0) return null

  return (
    <Section title={t('hud.available')}>
      {groups.map((group, gi) => (
        <div key={gi}>
          <p className="text-text text-xs font-medium">{group.feature_label}</p>
          <ul className="space-y-0.5">
            {group.items.map(item => (
              <li key={item.id} className="text-text text-xs">
                •{' '}
                <span
                  className={item.is_crafted ? 'font-medium' : undefined}
                  style={
                    item.is_crafted ? { color: 'var(--color-crafted-highlight)' } : undefined
                  }
                >
                  {item.label}
                </span>
                {item.stock > 1 ? <span className="text-muted ml-1">×{item.stock}</span> : null}
              </li>
            ))}
          </ul>
        </div>
      ))}
    </Section>
  )
}
