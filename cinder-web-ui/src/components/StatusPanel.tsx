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
import {
  EquippedSection,
  InventorySection,
  RoomItemsSection,
} from './status/InventorySections'
import { QuestsSection } from './status/QuestsSection'

export default function StatusPanel({
  uiSnapshot,
  onTakeItem,
  onCommand,
  onOpenPanel,
  hideLocation = false,
}: {
  uiSnapshot: api.UiSnapshot
  onTakeItem?: (itemId: string) => void
  onCommand?: (command: string, display?: string) => void
  onTakeFromMember?: (memberId: string, itemId: string) => void
  onGiveToMember?: (memberId: string, itemLabel: string) => void
  onOpenPanel?: (panel: string) => void
  hideLocation?: boolean
}) {
  const player = uiSnapshot.player
  const levelsRevealed = uiSnapshot.sidebar_sections.includes('level')
  const sidebarActions = uiSnapshot.sidebar_actions ?? []
  const { t, locale } = useI18n()

  const renderers: Record<string, () => ReactNode> = {
    location: () => (
      <Section title={t('hud.location')} defaultOpen>
        <p className="text-text font-medium">
          {uiSnapshot.current_room_name}
          {uiSnapshot.current_room_floor && (
            <span className="text-muted text-xs font-mono ml-2">
              ({uiSnapshot.current_room_floor})
            </span>
          )}
        </p>
        {uiSnapshot.show_clock !== false && (
          <p className="text-text text-xs">
            {t('hud.day', { day: uiSnapshot.day_number })}
            {uiSnapshot.time_label ? (
              <span className="text-muted ml-1">
                — {formatClockLabel(uiSnapshot.time_label, locale)}
              </span>
            ) : null}
          </p>
        )}
      </Section>
    ),

    map: () =>
      uiSnapshot.minimap ? (
        <Section title={uiSnapshot.ui_text.minimap_sidebar_label || t('hud.map')} defaultOpen>
          <Minimap map={uiSnapshot.minimap} uiText={uiSnapshot.ui_text} />
        </Section>
      ) : null,

    vitals: () => <VitalsSection player={player} />,
    level: () => <LevelSection player={player} />,
    skills: () => <SkillsSection skills={uiSnapshot.skills} />,
    party: () => (
      <PartySection
        party={uiSnapshot.party}
        levelsRevealed={levelsRevealed}
        onOpenPanel={onOpenPanel}
      />
    ),
    equipped: () => (
      <EquippedSection
        items={uiSnapshot.equipped_items}
        canUnequip={sidebarActions.includes('equipment')}
        onCommand={onCommand}
      />
    ),
    inventory: () => (
      <InventorySection
        inventory={uiSnapshot.inventory}
        currency={player.currency}
        defaultHeading={uiSnapshot.ui_text.look_group_items}
        canUse={sidebarActions.includes('use')}
        canEquip={sidebarActions.includes('equipment')}
        onCommand={onCommand}
      />
    ),
    room_items: () => (
      <RoomItemsSection
        roomItems={uiSnapshot.current_room_items}
        heading={uiSnapshot.ui_text.room_items_sidebar_label}
        onTakeItem={sidebarActions.includes('take') ? onTakeItem : undefined}
      />
    ),
    secrets: () =>
      uiSnapshot.secrets_total > 0 ? (
        <Section title={t('hud.secretsFound')}>
          <p className="text-text font-medium">
            {uiSnapshot.secrets_found} / {uiSnapshot.secrets_total}
          </p>
        </Section>
      ) : null,
    quests: () => (
      <QuestsSection
        objectives={uiSnapshot.objectives}
        objectiveMessage={uiSnapshot.objective_message}
        heading={uiSnapshot.ui_text.quests_sidebar_label}
      />
    ),
    relationships: () =>
      uiSnapshot.relationship_pairs.length > 0 ? (
        <RelationshipChart pairs={uiSnapshot.relationship_pairs} />
      ) : null,
  }

  return (
    <div>
      {uiSnapshot.sidebar_sections.map(id => {
        if (id === 'location' && hideLocation) return null
        const render = renderers[id]
        return render ? <div key={id}>{render()}</div> : null
      })}
    </div>
  )
}
