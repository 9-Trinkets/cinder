import * as api from '../api'
import type { MessageKey } from '../i18n/strings'

type Translate = (key: MessageKey, vars?: Record<string, string | number>) => string

export function groupOverflowActions(
  actions: api.OverflowAction[],
  uiText: api.UiSnapshot['ui_text'],
): [string, api.OverflowAction[]][] {
  const map = new Map<string, api.OverflowAction[]>()
  for (const a of actions) {
    const g = a.group_label || localizeCommandGroup(a.group, uiText)
    if (!map.has(g)) map.set(g, [])
    map.get(g)!.push(a)
  }
  return Array.from(map.entries())
}

function localizeCommandGroup(group: string, uiText: api.UiSnapshot['ui_text']): string {
  switch ((group || '').toLowerCase()) {
    case 'support':
      return uiText.commands_group_support
    case 'act':
      return uiText.commands_group_act
    case 'other':
    case '':
      return uiText.commands_group_other
    default:
      return group
  }
}

export function groupLookOptions(
  options: api.LookOptionData[],
  uiText: api.UiSnapshot['ui_text'],
  t: Translate,
  party?: api.PartyMember[],
): [string, api.LookOptionData[]][] {
  const grouped: [string, api.LookOptionData[]][] = []

  const room = options.filter(option => option.id === '__room__')
  if (room.length > 0) grouped.push([uiText.look_group_room, room])

  const itemsGroupLabel = uiText.look_group_items?.trim() || t('hud.items')
  const isGroupedItem = (option: api.LookOptionData) =>
    option.id.startsWith('item:') && Boolean(option.group)
  const things = options.filter(option => option.id.startsWith('feature:'))
  if (things.length > 0) grouped.push([uiText.look_group_things, things])

  const ungroupedItems = options.filter(
    option => option.id.startsWith('item:') && !isGroupedItem(option),
  )
  const equipmentItems = options.filter(
    option => option.id.startsWith('item:') && option.group === 'equipment',
  )
  if (equipmentItems.length > 0) grouped.push([t('hud.itemGroupEquipment'), equipmentItems])
  if (ungroupedItems.length > 0) grouped.push([itemsGroupLabel, ungroupedItems])

  // Items a pack groups together, such as the pages of a journal, each get their own heading.
  const itemGroups = new Map<string, api.LookOptionData[]>()
  for (const option of options.filter(opt => isGroupedItem(opt) && opt.group !== 'equipment')) {
    const heading = option.group as string
    itemGroups.set(heading, [...(itemGroups.get(heading) ?? []), option])
  }
  for (const [heading, members] of itemGroups) grouped.push([heading, members])

  const people = options.filter(option => option.id.startsWith('actor:'))
  if (people.length > 0) {
    const partyIds = new Set((party ?? []).map(p => `actor:${p.id}`))
    const roomActors = people.filter(option => !partyIds.has(option.id))
    const partyActors = people.filter(option => partyIds.has(option.id))

    if (roomActors.length > 0) {
      grouped.push([uiText.look_group_people, roomActors])
    }
    if (partyActors.length > 0) {
      grouped.push([uiText.look_group_party || t('hud.partyMembers'), partyActors])
    }
  }

  const seen = new Set(options.flatMap(option => {
    if (option.id === '__room__') return [option.id]
    if (option.id.startsWith('feature:') || option.id.startsWith('item:') || option.id.startsWith('actor:')) {
      return [option.id]
    }
    return []
  }))
  const other = options.filter(option => !seen.has(option.id))
  if (other.length > 0) grouped.push([uiText.commands_group_other, other])

  return grouped
}

export function groupTeleportOptions(
  options: api.PanelOptionData[],
  t: Translate,
): [string, api.PanelOptionData[]][] {
  const permanent = options.filter(
    opt => opt.group === 'permanent' || opt.subtitle === 'permanent' || opt.subtitle === 'Permanent Anchor',
  )
  const ephemeral = options.filter(
    opt =>
      opt.group === 'ephemeral' ||
      opt.subtitle === 'ephemeral' ||
      opt.subtitle === 'Temporary Anchor' ||
      opt.subtitle === 'Ephemeral Anchor',
  )
  const seen = new Set([...permanent, ...ephemeral].map(o => o.id))
  const other = options.filter(opt => !seen.has(opt.id))

  const grouped: [string, api.PanelOptionData[]][] = []
  if (permanent.length > 0) grouped.push([t('hud.permanent'), permanent])
  if (ephemeral.length > 0) grouped.push([t('hud.ephemeral'), ephemeral])
  if (other.length > 0) grouped.push([t('hud.other'), other])
  return grouped
}
