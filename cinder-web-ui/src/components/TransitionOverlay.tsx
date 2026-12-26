import { useEffect, useMemo, useState } from 'react'
import * as api from '../api'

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
 * Full-screen pack-themed transition card shown while the AI GM generates an
 * uncharted dungeon floor. Matches CardMovie aesthetics and offers Retry/Return
 * controls if generation fails.
 */
export default function TransitionOverlay({
  transition,
  error,
  onRetry,
  onCancel,
}: {
  transition: api.PendingTransitionInfo
  error: string | null
  onRetry: () => void
  onCancel: () => void
}) {
  const [statusIndex, setStatusIndex] = useState(0)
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
    if (error) return
    const timer = setInterval(() => {
      setStatusIndex(prev => (prev + 1) % STATUS_LINES.length)
    }, 2600)
    return () => clearInterval(timer)
  }, [error, transition.floor_number])

  return (
    <div
      role="dialog"
      aria-modal="true"
      aria-live="polite"
      aria-label={transition.heading}
      className="fixed inset-0 z-50 flex items-center justify-center overflow-hidden"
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
          Floor {transition.floor_number}
        </div>
        <h2 className="text-2xl sm:text-3xl tracking-wide font-normal">{transition.heading}</h2>
        <p className="text-base sm:text-lg leading-relaxed" style={{ color: 'var(--color-muted)' }}>
          {transition.subtitle}
        </p>

        {error ? (
          <div className="mt-4 flex flex-col items-center gap-4 w-full">
            <p className="text-sm font-mono" style={{ color: 'var(--color-love)' }}>
              {error}
            </p>
            <div className="flex items-center gap-3">
              <button
                type="button"
                onClick={onRetry}
                className="px-4 py-1.5 rounded-md text-sm font-medium cursor-pointer transition hover:brightness-110"
                style={{
                  backgroundColor: 'var(--color-pine)',
                  color: 'var(--color-base)',
                }}
              >
                Try Again
              </button>
              <button
                type="button"
                onClick={onCancel}
                className="px-4 py-1.5 rounded-md text-sm font-medium cursor-pointer border transition hover:brightness-110"
                style={{
                  borderColor: 'var(--color-muted)',
                  color: 'var(--color-text)',
                }}
              >
                Step Back
              </button>
            </div>
          </div>
        ) : (
          <div className="mt-4 flex flex-col items-center gap-3">
            <div className="flex items-center gap-1.5" aria-hidden="true">
              {[0, 1, 2].map(dot => (
                <span
                  key={dot}
                  className="h-1.5 w-1.5 rounded-full animate-pulse"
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
              {STATUS_LINES[statusIndex]}
            </p>
          </div>
        )}
      </div>
    </div>
  )
}
