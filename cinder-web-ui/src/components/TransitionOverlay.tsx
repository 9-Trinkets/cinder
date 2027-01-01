import { useEffect, useMemo, useRef, useState } from 'react'

const STATUS_LINES = [
  'Listening for echoes in the dark...',
  'Charting the corridors below...',
  'Sensing mana currents along the stone...',
  'Awakening the floor beyond the threshold...',
]

const MOTES = 22

const reducedMotion = () =>
  typeof window !== 'undefined' && window.matchMedia?.('(prefers-reduced-motion: reduce)').matches

/**
 * Pack-themed transition card for campaign and floor generation.
 */
export default function TransitionOverlay({
  label,
  heading,
  subtitle,
  statusLines = STATUS_LINES,
  retryLabel = 'Try Again',
  cancelLabel = 'Step Back',
  error,
  onRetry,
  onCancel,
}: {
  label: string
  heading: string
  subtitle: string
  statusLines?: readonly string[]
  retryLabel?: string
  cancelLabel?: string
  error: string | null
  onRetry: () => void
  onCancel: () => void
}) {
  const [statusIndex, setStatusIndex] = useState(0)
  const dialog = useRef<HTMLDivElement>(null)
  const retry = useRef<HTMLButtonElement>(null)
  const cancel = useRef<HTMLButtonElement>(null)
  const motion = !reducedMotion()

  const motes = useMemo(
    () =>
      Array.from({ length: MOTES }, (_, i) => ({
        left: (i * 41 + 9) % 100,
        delay: -((i * 47) % 90) / 10,
        duration: 8 + ((i * 23) % 70) / 10,
        size: 2 + ((i * 13) % 4),
        drift: ((i * 19) % 36) - 18,
      })),
    [],
  )

  useEffect(() => {
    if (error || statusLines.length < 2) return
    const timer = setInterval(() => {
      setStatusIndex(prev => (prev + 1) % statusLines.length)
    }, 2600)
    return () => clearInterval(timer)
  }, [error, label, statusLines.length])

  useEffect(() => {
    const previous = document.activeElement
    return () => {
      if (previous instanceof HTMLElement && previous.isConnected) previous.focus()
    }
  }, [])
  useEffect(() => {
    const target = error ? retry.current : dialog.current
    target?.focus()
  }, [error])

  return (
    <div
      ref={dialog}
      role="dialog"
      aria-modal="true"
      aria-label={heading}
      tabIndex={-1}
      onKeyDown={event => {
        if (event.key !== 'Tab') return
        if (!error) {
          event.preventDefault()
        } else if (event.shiftKey && document.activeElement === retry.current) {
          event.preventDefault()
          cancel.current?.focus()
        } else if (!event.shiftKey && document.activeElement === cancel.current) {
          event.preventDefault()
          retry.current?.focus()
        }
      }}
      className="fixed inset-0 z-50 flex items-center justify-center overflow-hidden outline-none"
      style={{
        background: 'var(--color-base)',
        color: 'var(--color-text)',
        fontFamily: 'var(--font-prose)',
      }}
    >
      {motion && (
        <div className="pointer-events-none absolute inset-0 overflow-hidden" aria-hidden="true">
          <style>{`
            @keyframes transition-mote {
              from { transform: translate(0, 8vh); opacity: 0 }
              25% { opacity: .55 }
              to { transform: translate(var(--drift), -36vh); opacity: 0 }
            }
            @keyframes transition-fade {
              from { opacity: 0; transform: translateY(6px) }
              to { opacity: 1; transform: translateY(0) }
            }
          `}</style>
          {motes.map((p, i) => (
            <span
              key={i}
              className="absolute bottom-0 rounded-full"
              style={{
                left: `${p.left}%`,
                width: p.size,
                height: p.size,
                backgroundColor: i % 3 === 0 ? 'var(--color-gold)' : 'var(--color-iris)',
                opacity: 0.4,
                animationName: 'transition-mote',
                animationDelay: `${p.delay}s`,
                animationDuration: `${p.duration}s`,
                animationIterationCount: 'infinite',
                animationTimingFunction: 'ease-out',
                ['--drift' as string]: `${p.drift}px`,
              }}
            />
          ))}
        </div>
      )}

      <div
        className="relative mx-6 flex w-full max-w-lg flex-col items-center gap-5 text-center"
        style={motion ? { animation: 'transition-fade 600ms ease both' } : undefined}
      >
        <div
          className="text-xs font-mono uppercase tracking-[0.28em]"
          style={{ color: 'var(--color-gold)' }}
        >
          {label}
        </div>
        <h2 className="text-2xl sm:text-3xl tracking-wide font-normal">{heading}</h2>
        <p className="text-base sm:text-lg leading-relaxed" style={{ color: 'var(--color-muted)' }}>
          {subtitle}
        </p>

        {error ? (
          <div className="mt-4 flex flex-col items-center gap-4 w-full">
            <p role="alert" className="text-sm font-mono" style={{ color: 'var(--color-love)' }}>
              {error}
            </p>
            <div className="flex items-center gap-3">
              <button
                ref={retry}
                type="button"
                onClick={onRetry}
                className="px-4 py-1.5 rounded-md text-sm font-medium cursor-pointer transition hover:brightness-110"
                style={{
                  backgroundColor: 'var(--color-pine)',
                  color: 'var(--color-base)',
                }}
              >
                {retryLabel}
              </button>
              <button
                ref={cancel}
                type="button"
                onClick={onCancel}
                className="px-4 py-1.5 rounded-md text-sm font-medium cursor-pointer border transition hover:brightness-110"
                style={{
                  borderColor: 'var(--color-muted)',
                  color: 'var(--color-text)',
                }}
              >
                {cancelLabel}
              </button>
            </div>
          </div>
        ) : (
          <div className="mt-4 flex flex-col items-center gap-3">
            <div className="flex items-center gap-1.5" aria-hidden="true">
              {[0, 1, 2].map(dot => (
                <span
                  key={dot}
                  className="h-1.5 w-1.5 rounded-full motion-safe:animate-pulse"
                  style={{
                    backgroundColor: 'var(--color-gold)',
                    animationDelay: `${dot * 240}ms`,
                  }}
                />
              ))}
            </div>
            <p
              key={statusIndex}
              className="text-sm italic"
              style={{ color: 'var(--color-muted)' }}
            >
              {statusLines[statusIndex % statusLines.length]}
            </p>
          </div>
        )}
      </div>
    </div>
  )
}
