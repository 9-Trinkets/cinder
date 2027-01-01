import { useEffect, useRef } from 'react'
import { recordOpportunityPresentation, type UiSnapshot } from '../api'

export function useChoiceOffers(token: string | null, playId: string | undefined, panel: string | null, ui: UiSnapshot | null) {
  const pending = useRef<Promise<unknown> | null>(null)
  const options = panel && ui?.panel_options?.[panel]
  const skillsPanel = ui && [...ui.action_bar_actions, ...ui.overflow_actions].some(action =>
    action.panel === panel && ['skills', 'castable_skills'].includes(action.panel_config?.data_source ?? ''))
  const ids = JSON.stringify(options ? options
    .filter(option => !option.disabled && (skillsPanel || option.id.endsWith(':recruit_to_party')
      || option.id.includes(':accept_quest_') || option.id.startsWith('quest:')))
    .map(option => option.id) : [])
  const turn = ui?.turn_number

  useEffect(() => {
    if (!token || !playId || !panel || turn == null || ids === '[]') return
    const request = recordOpportunityPresentation(token, playId, 'player_choices', JSON.parse(ids), { panel, turn }, AbortSignal.timeout(1500))
      .catch(() => {})
    const queued = Promise.all([pending.current, request])
    pending.current = queued
    void queued.then(() => {
      if (pending.current === queued) pending.current = null
    })
  }, [token, playId, panel, turn, ids])

  return pending
}
