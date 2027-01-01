import { useCallback, useEffect, useRef, useState } from 'react'
import { cancelTransition, generateFloor, type CommandResponse } from '../api'
import { useToast } from '../components/Toast'
import { useI18n } from '../i18n'
import { toErrorMessage } from '../utils/error'
import { newOperationId } from '../utils/operationId'

export function useFloorTransition(
  token: string | null,
  playId: string | undefined,
  floorNumber: number | undefined,
  applyCommandResponse: (response: CommandResponse, scroll: ScrollBehavior) => void,
) {
  const { t } = useI18n()
  const { showToast } = useToast()
  const [transitionError, setTransitionError] = useState<string | null>(null)
  const operation = useRef<{ key: string; id: string; inFlight: boolean } | null>(null)

  const retryTransition = useCallback(async () => {
    if (!token || !playId || floorNumber === undefined) return
    const key = `${playId}:${floorNumber}`
    if (operation.current?.key !== key) operation.current = { key, id: newOperationId(), inFlight: false }
    const attempt = operation.current
    if (attempt.inFlight) return
    attempt.inFlight = true
    setTransitionError(null)
    try {
      const res = await generateFloor(token, playId, attempt.id)
      if (operation.current === attempt) applyCommandResponse(res, 'smooth')
    } catch (error: unknown) {
      if (operation.current === attempt) setTransitionError(toErrorMessage(error, t('hud.requestFailed')))
    } finally {
      attempt.inFlight = false
    }
  }, [token, playId, floorNumber, applyCommandResponse, t])

  const cancelPendingTransition = useCallback(async () => {
    if (!token || !playId) return
    try {
      const res = await cancelTransition(token, playId)
      applyCommandResponse(res, 'smooth')
    } catch (error: unknown) {
      showToast(toErrorMessage(error, t('hud.requestFailed')), 'error')
    }
  }, [token, playId, applyCommandResponse, showToast, t])

  useEffect(() => {
    if (floorNumber === undefined) {
      operation.current = null
      setTransitionError(null)
      return
    }
    if (transitionError === null) void retryTransition()
  }, [floorNumber, transitionError, retryTransition])

  return { transitionError, retryTransition, cancelPendingTransition }
}
