import * as api from '../api'
import type { MessageKey } from '../i18n/strings'

type Translate = (key: MessageKey, vars?: Record<string, string | number>) => string

export type MenuView = 'main' | 'rooms' | 'follow' | 'quests' | 'bookmarks' | 'language'

export type QuickPanel = string | null

export function findPanelConfig(
  uiSnapshot: api.UiSnapshot | null,
  panelName: string,
  t: Translate,
): api.PanelConfigData | undefined {
  const configured =
    uiSnapshot?.action_bar_actions.find(a => a.panel === panelName)?.panel_config ??
    uiSnapshot?.overflow_actions.find(a => a.panel === panelName)?.panel_config
  if (configured) return configured
  if (panelName === 'shop-buy' || panelName === 'shop-sell') {
    const currency = uiSnapshot?.player?.currency
    const suffix = currency ? ` — ${currency.amount} ${currency.label}` : ''
    const isBuy = panelName === 'shop-buy'
    return {
      title: `${t(isBuy ? 'hud.shopBuyTitle' : 'hud.shopSellTitle')}${suffix}`,
      prompt: t(isBuy ? 'hud.shopBuyPrompt' : 'hud.shopSellPrompt'),
      data_source: 'shop',
      on_select: 'execute_command',
    }
  }
  if (panelName.startsWith('party-member:')) {
    const actorId = panelName.slice('party-member:'.length)
    const member = uiSnapshot?.party.find(item => item.id === actorId)
    return {
      title: member ? member.label : t('hud.companion'),
      prompt: t('hud.partyMemberPrompt'),
      data_source: 'actors_in_room',
      on_select: 'execute_command',
    }
  }
  if (panelName.startsWith('party-equipment:')) {
    const actorId = panelName.slice('party-equipment:'.length)
    const member = uiSnapshot?.party.find(item => item.id === actorId)
    return {
      title: t('hud.partyEquipmentTitle', { label: member ? member.label : t('hud.companion') }),
      prompt: t('hud.partyEquipmentPrompt'),
      data_source: 'item_actions',
      on_select: 'execute_command',
    }
  }
  if (panelName.startsWith('party-items:')) {
    const actorId = panelName.slice('party-items:'.length)
    const member = uiSnapshot?.party.find(item => item.id === actorId)
    return {
      title: t('hud.partyItemsTitle', { label: member ? member.label : t('hud.companion') }),
      prompt: t('hud.partyItemsPrompt'),
      data_source: 'item_actions',
      on_select: 'execute_command',
    }
  }
  if (panelName.startsWith('party-item-give:')) {
    return {
      title: t('hud.chooseCompanion'),
      prompt: '',
      data_source: 'actors_in_room',
      on_select: 'execute_command',
    }
  }
  if (panelName.startsWith('party-order-deploy:')) {
    const actorId = panelName.slice('party-order-deploy:'.length)
    const deployMember = uiSnapshot?.party.find(item => item.id === actorId)
    const label = deployMember ? deployMember.label : t('hud.companion')
    return {
      title: t('hud.deployDestination', { label }),
      prompt: t('hud.deployPrompt'),
      data_source: 'actors_in_room',
      on_select: 'execute_command',
    }
  }
  const member = uiSnapshot?.party.find(item => item.order_panel === panelName)
  if (member) {
    return {
      title: t('hud.orders', { label: member.label }),
      prompt: t('hud.ordersPrompt'),
      data_source: 'actors_in_room',
      on_select: 'execute_command',
    }
  }
  const parentOption = Object.values(uiSnapshot?.panel_options ?? {})
    .flat()
    .find(option => option?.panel === panelName)
  if (parentOption) {
    return {
      title: parentOption.title,
      prompt: panelName.startsWith('party-item:')
        ? t('hud.partyItemPrompt')
        : panelName.startsWith('quest-board:')
          ? (parentOption.subtitle ?? '')
          : '',
      data_source: 'nested_panel',
      on_select: 'execute_command',
    }
  }
  if (panelName.startsWith('cast-target:')) {
    const skillId = panelName.slice('cast-target:'.length)
    const skillLabel =
      uiSnapshot?.skills?.find(s => s.id === skillId)?.label ??
      uiSnapshot?.panel_options?.cast?.find(o => o.id === skillId)?.title ??
      skillId
    return {
      title: skillLabel,
      prompt: t('hud.chooseTargetPrompt'),
      data_source: 'actors_in_room',
      on_select: 'execute_command',
    }
  }
  return undefined
}

export function describePanelPick(
  uiSnapshot: api.UiSnapshot | null,
  panelName: string,
  option: api.PanelOptionData,
  t: Translate,
): string | undefined {
  const title = option.title?.trim()
  if (!title) return undefined
  if (panelName === 'shop-buy') {
    return option.command?.startsWith('buy ') ? t('hud.buyItem', { item: title }) : title
  }
  if (panelName === 'shop-sell') {
    return title.startsWith('Sell All') ? title : t('hud.sellItem', { item: title })
  }
  if (panelName.startsWith('quest-board:')) {
    const parentOption = Object.values(uiSnapshot?.panel_options ?? {})
      .flat()
      .find(opt => opt?.panel === panelName)
    return parentOption ? `${title} · ${parentOption.title}` : title
  }
  if (panelName.startsWith('cast-target:')) {
    const skillId = panelName.slice('cast-target:'.length)
    const skillLabel =
      uiSnapshot?.skills?.find(s => s.id === skillId)?.label ??
      uiSnapshot?.panel_options?.cast?.find(o => o.id === skillId)?.title ??
      skillId
    return t('hud.castOn', { skill: skillLabel, target: title })
  }
  if (findPanelConfig(uiSnapshot, panelName, t)?.layout === 'list') return ''
  const action =
    uiSnapshot?.action_bar_actions.find(a => a.panel === panelName || a.id === panelName) ??
    uiSnapshot?.overflow_actions.find(a => a.panel === panelName || a.id === panelName)
  return action?.label ? `${action.label} ${title}` : title
}

export type PendingLine = {
  text: string
  kind: api.LineKind
  speaker?: string
  target?: string
}

export function extractResponseLines(res: api.CommandResponse): PendingLine[] {
  return (res.lines ?? [])
    .filter(l => l.text.trim())
    .map(l => ({ text: l.text, kind: l.kind, speaker: l.speaker, target: l.target }))
}

/**
 * Splits a safe, author-paced story burst into readable beats so the player
 * can step through long scenes with "Continue" without text scrolling past
 * the top of the viewport.
 */
export function chunkPacedLines(lines: PendingLine[]): PendingLine[][] {
  if (lines.length <= 1) return lines.length === 1 ? [lines] : []

  const units: PendingLine[][] = []
  for (let i = 0; i < lines.length; i++) {
    const curr = lines[i]
    const next = lines[i + 1]

    // Keep RoomCard heading + room description paired together.
    if (curr.kind === 'heading' && next && next.kind === 'narration') {
      units.push([curr, next])
      i++
      continue
    }

    // Keep a lead-in narration line paired with the speech or note it introduces.
    if (
      curr.kind === 'narration' &&
      next &&
      (next.kind === 'speech' || next.kind === 'note')
    ) {
      units.push([curr, next])
      i++
      continue
    }

    units.push([curr])
  }

  const chunks: PendingLine[][] = []
  for (const unit of units) {
    const isSystemUnit = unit.every(l => l.kind === 'system')
    if (isSystemUnit && chunks.length > 0) {
      chunks[chunks.length - 1].push(...unit)
      continue
    }

    const prev = chunks[chunks.length - 1]
    if (prev) {
      const prevHasCard = prev.some(
        l => l.kind === 'heading' || l.kind === 'note' || l.kind === 'speech',
      )
      const unitHasCard = unit.some(
        l => l.kind === 'heading' || l.kind === 'note' || l.kind === 'speech',
      )
      const prevChars = prev.reduce((sum, l) => sum + l.text.length, 0)
      const unitChars = unit.reduce((sum, l) => sum + l.text.length, 0)

      if (!prevHasCard && !unitHasCard && prevChars + unitChars <= 320) {
        prev.push(...unit)
        continue
      }
    }

    chunks.push([...unit])
  }

  return chunks
}
