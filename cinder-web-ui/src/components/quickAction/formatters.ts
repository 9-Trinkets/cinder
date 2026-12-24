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

export function cleanDisplayTitle(title: string): string {
  if (!title) return ''
  const cleaned = title
    .trim()
    .replace(/[-_]?[0-9a-fA-F]{8}-[0-9a-fA-F]{4}-[0-9a-fA-F]{4}-[0-9a-fA-F]{4}-[0-9a-fA-F]{12}/g, '')
    .trim()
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
