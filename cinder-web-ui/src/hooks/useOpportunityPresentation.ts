import { useEffect } from 'react'
import { useParams } from 'react-router-dom'
import { recordOpportunityPresentation } from '../api'
import { useAuth } from '../auth'

export function useOpportunityPresentation(surface: string, ids: string[]) {
  const { token } = useAuth()
  const { id: playId } = useParams()
  const presented = JSON.stringify(ids)
  useEffect(() => {
    if (!token || !playId || presented === '[]') return
    void recordOpportunityPresentation(token, playId, surface, JSON.parse(presented) as string[]).catch(() => {})
  }, [token, playId, surface, presented])
}
