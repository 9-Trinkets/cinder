import * as api from '../api'
import Section from './Section'
import { useI18n } from '../i18n'

const HEARTS = 5

export default function RelationshipChart({ pairs }: { pairs: api.RelationshipPair[] }) {
  const { t } = useI18n()
  if (pairs.length === 0) return null

  return (
    <Section title={t('hud.relationships')}>
      <div className="space-y-2">
        {pairs.map((pair, i) => {
          const filled = Math.round((pair.attraction / 10) * HEARTS)
          return (
            <div key={i} className="flex items-center justify-between gap-3">
              <p className="text-sm text-text truncate">
                {pair.actor_a} &amp; {pair.actor_b}
              </p>
              <div className="flex gap-1 text-sm leading-none select-none shrink-0">
                {Array.from({ length: HEARTS }).map((_, j) => (
                  <span
                    key={j}
                    style={{ color: j < filled ? 'var(--color-love)' : 'var(--color-overlay)' }}
                  >
                    {j < filled ? '♥' : '♡'}
                  </span>
                ))}
              </div>
            </div>
          )
        })}
      </div>
    </Section>
  )
}
