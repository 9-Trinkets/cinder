import type { ReactNode } from 'react'
import * as api from '../api'
import Minimap from './Minimap'
import Section from './Section'
import RelationshipChart from './RelationshipChart'
import { formatClockLabel, useI18n } from '../i18n'
import {
  LevelSection,
  PartySection,
  SkillsSection,
  VitalsSection,
} from './status/CharacterSections'
import { EquippedSection, InventorySection } from './status/InventorySections'
import { QuestsSection } from './status/QuestsSection'

/**
 * Spacious editorial Folio Sheet shown inside a modal (desktop) or bottom sheet
 * (mobile). Uses a responsive two-column grid on md+ when both character and
 * pack/chronicle sections are present, collapsing cleanly to one column
 * otherwise and on mobile.
 */
export default function StatusPanel({
  uiSnapshot,
  onOpenPanel,
  alwaysShowMap = false,
}: {
  uiSnapshot: api.UiSnapshot
  onOpenPanel?: (panel: string) => void
  /** Show the minimap even on desktop (e.g., when the side HUD rail is hidden). */
  alwaysShowMap?: boolean
}) {
  const { t, locale } = useI18n()
  const sections = uiSnapshot.sidebar_sections
  const has = (id: string) => sections.includes(id)
  const player = uiSnapshot.player
  const hasVitals = has('vitals')
  const levelsRevealed = has('level')

  const characterBlocks: Array<{ id: string; node: ReactNode }> = []
  if (hasVitals) {
    characterBlocks.push({
      id: 'vitals',
      node: <VitalsSection player={player} showLevel={levelsRevealed} />,
    })
  } else if (levelsRevealed) {
    characterBlocks.push({
      id: 'level',
      node: <LevelSection player={player} />,
    })
  }
  if (has('skills') && uiSnapshot.skills && uiSnapshot.skills.length > 0) {
    characterBlocks.push({
      id: 'skills',
      node: <SkillsSection skills={uiSnapshot.skills} />,
    })
  }
  if (has('party') && uiSnapshot.party.length > 0) {
    characterBlocks.push({
      id: 'party',
      node: (
        <PartySection
          party={uiSnapshot.party}
          levelsRevealed={levelsRevealed}
          onOpenPanel={onOpenPanel}
        />
      ),
    })
  }
  if (has('relationships') && uiSnapshot.relationship_pairs.length > 0) {
    characterBlocks.push({
      id: 'relationships',
      node: <RelationshipChart pairs={uiSnapshot.relationship_pairs} />,
    })
  }

  const packBlocks: Array<{ id: string; node: ReactNode }> = []
  if (has('equipped') && uiSnapshot.equipped_items.length > 0) {
    packBlocks.push({
      id: 'equipped',
      node: <EquippedSection items={uiSnapshot.equipped_items} />,
    })
  }
  if (has('inventory') && (uiSnapshot.inventory.length > 0 || player.currency)) {
    packBlocks.push({
      id: 'inventory',
      node: (
        <InventorySection
          inventory={uiSnapshot.inventory}
          currency={player.currency}
          defaultHeading={uiSnapshot.ui_text.look_group_items}
        />
      ),
    })
  }
  if (has('quests')) {
    packBlocks.push({
      id: 'quests',
      node: (
        <QuestsSection
          objectives={uiSnapshot.objectives}
          objectiveMessage={uiSnapshot.objective_message}
          heading={uiSnapshot.ui_text.quests_sidebar_label}
        />
      ),
    })
  }
  if (has('secrets') && uiSnapshot.secrets_total > 0) {
    packBlocks.push({
      id: 'secrets',
      node: (
        <Section title={t('hud.secretsFound')}>
          <p className="font-mono text-sm text-text tabular-nums">
            {uiSnapshot.secrets_found} / {uiSnapshot.secrets_total}
          </p>
        </Section>
      ),
    })
  }

  const hasMap = has('map') && Boolean(uiSnapshot.minimap)
  const useTwoColumns = characterBlocks.length > 0 && packBlocks.length > 0
  const allBlocks = [...characterBlocks, ...packBlocks]

  return (
    <div className="space-y-6">
      <div className="pb-3.5 border-b border-subtle/60">
        {uiSnapshot.current_room_floor && (
          <div className="text-[11px] font-mono uppercase tracking-[0.14em] text-muted mb-1">
            {uiSnapshot.current_room_floor}
          </div>
        )}
        <h3 className="text-lg font-semibold font-prose text-text leading-snug tracking-tight">
          {uiSnapshot.current_room_name}
        </h3>
        {(uiSnapshot.show_clock !== false || uiSnapshot.followed_actor_name) && (
          <div className="flex flex-wrap items-center gap-x-2 gap-y-0.5 text-xs text-muted mt-1.5 font-mono">
            {uiSnapshot.show_clock !== false && (
              <span>
                {t('hud.day', { day: uiSnapshot.day_number })}
                {uiSnapshot.time_label
                  ? ` — ${formatClockLabel(uiSnapshot.time_label, locale)}`
                  : ''}
              </span>
            )}
            {uiSnapshot.followed_actor_name && (
              <>
                {uiSnapshot.show_clock !== false && (
                  <span className="text-muted/40">&bull;</span>
                )}
                <span className="text-foam">
                  {t('hud.followingActor', { name: uiSnapshot.followed_actor_name })}
                </span>
              </>
            )}
          </div>
        )}
      </div>

      {hasMap && uiSnapshot.minimap && (
        <div className={alwaysShowMap ? undefined : 'lg:hidden'}>
          <Section title={uiSnapshot.ui_text.minimap_sidebar_label || t('hud.map')}>
            <Minimap map={uiSnapshot.minimap} uiText={uiSnapshot.ui_text} />
          </Section>
        </div>
      )}

      {useTwoColumns ? (
        <div className="grid grid-cols-1 md:grid-cols-2 gap-6 sm:gap-8 items-start">
          <div className="space-y-6">
            {characterBlocks.map(block => (
              <div key={block.id}>{block.node}</div>
            ))}
          </div>
          <div className="space-y-6">
            {packBlocks.map(block => (
              <div key={block.id}>{block.node}</div>
            ))}
          </div>
        </div>
      ) : allBlocks.length > 0 ? (
        <div className="space-y-6">
          {allBlocks.map(block => (
            <div key={block.id}>{block.node}</div>
          ))}
        </div>
      ) : (
        <p className="text-muted text-sm italic">{t('hud.nothingAvailable')}</p>
      )}
    </div>
  )
}
