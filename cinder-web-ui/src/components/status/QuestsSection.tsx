import * as api from '../../api'
import Section from '../Section'
import { useI18n } from '../../i18n'

export function QuestsSection({
  objectives,
  objectiveMessage,
  heading,
}: {
  objectives?: api.ObjectiveItem[]
  objectiveMessage: string
  heading?: string
}) {
  const { t } = useI18n()
  const groups: Array<{
    key: string
    quest_title?: string
    quest_kind?: string
    items: api.ObjectiveItem[]
  }> = []

  for (const obj of objectives || []) {
    const groupKey = obj.quest_id || obj.quest_title
    if (groupKey) {
      const existing = groups.find(g => g.key === groupKey)
      if (existing) {
        existing.items.push(obj)
        continue
      }
    }
    groups.push({
      key: groupKey || obj.stage_id || `idx-${groups.length}`,
      quest_title: obj.quest_title,
      quest_kind: obj.quest_kind,
      items: [obj],
    })
  }

  return (
    <Section title={heading || t('hud.quests')} defaultOpen>
      {groups.length > 0 ? (
        <div className="space-y-2.5">
          {groups.map((group, idx) => {
            const isMain = group.quest_kind?.toLowerCase() === 'main'
            const isSide = group.quest_kind?.toLowerCase() === 'side'
            const hasQuestCard = Boolean(group.quest_title || group.quest_kind)

            if (hasQuestCard) {
              return (
                <div
                  key={group.key || idx}
                  className="rounded-lg bg-overlay/60 p-2.5 border border-subtle"
                >
                  <div className="flex items-center justify-between gap-2 mb-1.5">
                    <span className="font-semibold text-text text-xs">
                      {group.quest_title || (isMain ? t('hud.mainQuest') : t('hud.sideQuest'))}
                    </span>
                    {group.quest_kind && (
                      <span
                        className={`text-[10px] px-1.5 py-0.5 rounded font-semibold uppercase tracking-wider ${
                          isMain
                            ? 'bg-gold/15 text-gold border border-gold/30'
                            : isSide
                              ? 'bg-iris/15 text-iris border border-iris/30'
                              : 'bg-pine/15 text-pine border border-pine/30'
                        }`}
                      >
                        {group.quest_kind}
                      </span>
                    )}
                  </div>
                  <div className="space-y-2">
                    {group.items.map((item, itemIdx) => (
                      <div
                        key={item.stage_id || itemIdx}
                        className={itemIdx > 0 ? 'pt-1.5 border-t border-subtle/40' : ''}
                      >
                        <p className="text-text font-medium text-xs mb-0.5">{item.summary}</p>
                        {item.message && item.message !== item.summary && (
                          <p className="text-muted text-[11px] leading-relaxed">{item.message}</p>
                        )}
                      </div>
                    ))}
                  </div>
                </div>
              )
            }

            return (
              <div
                key={group.key || idx}
                className="rounded-lg bg-overlay/40 p-2 border border-subtle/60 space-y-1.5"
              >
                {group.items.map((item, itemIdx) => (
                  <div
                    key={item.stage_id || itemIdx}
                    className={itemIdx > 0 ? 'pt-1.5 border-t border-subtle/40' : ''}
                  >
                    <p className="text-text text-xs leading-relaxed">{item.summary}</p>
                    {item.message && item.message !== item.summary && (
                      <p className="text-muted text-[11px] leading-relaxed mt-0.5">
                        {item.message}
                      </p>
                    )}
                  </div>
                ))}
              </div>
            )
          })}
        </div>
      ) : (
        <p className="text-text text-xs leading-relaxed">
          {objectiveMessage || t('hud.noActiveQuests')}
        </p>
      )}
    </Section>
  )
}
