import * as api from '../../api'
import { titleize } from '../../utils/text'

export interface SubgroupSelection {
  title: string
  prompt?: string
  options: api.PanelOptionData[]
}

export interface OptionGroup {
  baseTitle: string
  options: api.PanelOptionData[]
  totalCount: number
}

function normalizeHuskName(raw: string): string {
  const lower = raw.toLowerCase()
  if (/stalker/i.test(lower)) return 'Slime Stalker Husk'
  if (/crawler/i.test(lower)) return 'Frost Crawler Husk'
  if (/burrower/i.test(lower)) return 'Chitin Burrower Husk'
  if (/hulk/i.test(lower)) return 'Spore Hulk Husk'
  if (/strider/i.test(lower)) return 'Thorn Strider Husk'
  if (/mite/i.test(lower) || /husk/i.test(lower)) return 'Slime Mite Husk'
  return titleize(raw.replace(/_/g, ' ')).trim()
}

export function cleanDisplayTitle(title: string): string {
  if (!title) return ''
  let cleaned = title.trim()
  // Strip any embedded or trailing UUID
  cleaned = cleaned
    .replace(/[-_]?[0-9a-fA-F]{8}-[0-9a-fA-F]{4}-[0-9a-fA-F]{4}-[0-9a-fA-F]{4}-[0-9a-fA-F]{12}/g, '')
    .trim()

  // If this is a furnace feed action, preserve the "Feed <Husk> into furnace" format
  // without renaming batch actions like "Feed all husks into furnace".
  const feedMatch = cleaned.match(/^feed\s+(.*?)\s+into\s+furnace$/i)
  if (feedMatch) {
    const rawHusk = feedMatch[1].trim()
    if (/^all\b/i.test(rawHusk)) {
      return `Feed ${titleize(rawHusk)} into furnace`
    }
    const huskName = normalizeHuskName(rawHusk)
    return `Feed ${huskName} into furnace`
  }

  // If this is a bare husk item reference (e.g. in Take panel, Look panel, or Inventory)
  const isBareHusk = /husk\b/i.test(cleaned) && !/\b(?:all|into|from|with|at|to)\b/i.test(cleaned)
  if (isBareHusk) {
    return normalizeHuskName(cleaned)
  }

  return titleize(cleaned.replace(/_/g, ' ')).trim()
}

export function getBaseActionTitle(title: string): string {
  const clean = cleanDisplayTitle(title)
  return clean.replace(/\s*#\d+\b/g, '').replace(/\s{2,}/g, ' ').trim()
}

export function groupOptionsByTitle(options: api.PanelOptionData[]): OptionGroup[] {
  const groups = new Map<string, api.PanelOptionData[]>()
  const order: string[] = []
  for (const opt of options) {
    const base = getBaseActionTitle(opt.title)
    if (!groups.has(base)) {
      groups.set(base, [])
      order.push(base)
    }
    groups.get(base)!.push(opt)
  }
  return order.map(base => {
    const opts = groups.get(base)!
    const totalCount = opts.reduce((sum, o) => sum + (o.count || 1), 0)
    return {
      baseTitle: base,
      options: opts,
      totalCount,
    }
  })
}
