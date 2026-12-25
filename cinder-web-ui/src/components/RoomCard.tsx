import { memo } from 'react'
import { HighlightedText } from './TranscriptLine'
import { useI18n } from '../i18n'

export interface RoomCardProps {
  title: string
  body?: string
  searchQuery?: string
  interactableLabels?: string[]
}

export const RoomCard = memo(function RoomCard({
  title,
  body,
  searchQuery,
  interactableLabels,
}: RoomCardProps) {
  const { t } = useI18n()

  return (
    <article className="pt-8 pb-4 my-2">
      <header className="mb-4">
        <div className="flex items-center gap-2 mb-1.5">
          <span className="text-[10px] font-mono uppercase tracking-widest text-muted">
            {t('hud.location')}
          </span>
        </div>
        <h2 className="text-xl sm:text-2xl font-bold font-prose text-text tracking-tight">
          <HighlightedText
            text={title.trim()}
            query={searchQuery ?? ''}
            allowEmphasis={false}
          />
        </h2>
        <div className="h-px bg-gradient-to-r from-subtle/90 via-subtle/40 to-transparent mt-3" />
      </header>

      {body && (
        <div className="space-y-4 text-base leading-[1.8] text-text font-prose">
          {body
            .split(/\n\s*\n/)
            .map(paragraph => paragraph.trim())
            .filter(Boolean)
            .map((paragraph, i) => (
              <p key={i} className="whitespace-pre-wrap">
                <HighlightedText
                  text={paragraph}
                  query={searchQuery ?? ''}
                  interactableLabels={interactableLabels ?? []}
                />
              </p>
            ))}
        </div>
      )}
    </article>
  )
})

export default RoomCard
