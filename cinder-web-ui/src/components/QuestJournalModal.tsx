import type * as api from '../api'
import { useI18n } from '../i18n'
import { useOpportunityPresentation } from '../hooks/useOpportunityPresentation'

interface QuestJournalContentProps {
  uiSnapshot: api.UiSnapshot
  newQuestIds?: Set<string>
}

function questKindLabel(
  kind: string,
  t: (
    key:
      | 'hud.mainQuest'
      | 'hud.sideQuest'
      | 'hud.commission'
      | 'hud.questGathering'
      | 'hud.questMemento'
      | 'hud.questVendetta'
      | 'hud.questInvestigation'
      | 'hud.questDelivery',
  ) => string,
): string {
  const lower = kind.toLowerCase()
  if (lower === 'main') return t('hud.mainQuest')
  if (lower === 'side') return t('hud.sideQuest')
  if (lower === 'gathering') return t('hud.questGathering')
  if (lower === 'memento') return t('hud.questMemento')
  if (lower === 'vendetta') return t('hud.questVendetta')
  if (lower === 'investigation') return t('hud.questInvestigation')
  if (lower === 'delivery') return t('hud.questDelivery')
  if (lower === 'commission') return t('hud.commission')
  return kind
}

function questKindBadgeClass(kind: string): string {
  const lower = kind.toLowerCase()
  if (lower === 'main') return 'bg-gold/15 text-gold border-gold/30'
  if (lower === 'gathering') return 'bg-pine/15 text-pine border-pine/30'
  if (lower === 'memento') return 'bg-iris/15 text-iris border-iris/30'
  if (lower === 'vendetta') return 'bg-rose/15 text-rose border-rose/30'
  if (lower === 'investigation') return 'bg-foam/15 text-foam border-foam/30'
  if (lower === 'delivery') return 'bg-gold/15 text-gold border-gold/30'
  if (lower === 'commission') return 'bg-foam/15 text-foam border-foam/30'
  if (lower === 'side') return 'bg-iris/15 text-iris border-iris/30'
  return 'bg-pine/15 text-pine border-pine/30'
}

export function QuestJournalContent({ uiSnapshot, newQuestIds }: QuestJournalContentProps) {
  const { t } = useI18n()
  const uiText = uiSnapshot.ui_text
  const quests = uiSnapshot.quests ?? []
  const activeQuests = quests.filter(q => q.status === 'active')
  useOpportunityPresentation('quest_journal', activeQuests.filter(q => q.target_floor != null).map(q => q.quest_id))

  if (quests.length === 0) {
    return <FallbackObjectivesView uiSnapshot={uiSnapshot} />
  }

  const completedQuests = quests.filter(q => q.status === 'completed')
  const failedQuests = quests.filter(q => q.status === 'failed')

  return (
    <div className="space-y-7">
      {activeQuests.length > 0 && (
        <section aria-labelledby="quest-journal-active">
          <SectionDivider
            id="quest-journal-active"
            label={uiText.quests_active_label || t('common.active')}
            count={activeQuests.length}
            toneClass="text-foam"
          />
          <div className="space-y-4">
            {activeQuests.map(quest => (
              <ActiveQuestCard
                key={quest.quest_id}
                quest={quest}
                isNew={Boolean(newQuestIds?.has(quest.quest_id))}
              />
            ))}
          </div>
        </section>
      )}

      {completedQuests.length > 0 && (
        <section aria-labelledby="quest-journal-completed">
          <SectionDivider
            id="quest-journal-completed"
            label={uiText.quests_completed_label || t('hud.completed')}
            count={completedQuests.length}
            toneClass="text-pine"
          />
          <div className="space-y-3">
            {completedQuests.map(quest => (
              <ArchivedQuestCard key={quest.quest_id} quest={quest} />
            ))}
          </div>
        </section>
      )}

      {failedQuests.length > 0 && (
        <section aria-labelledby="quest-journal-failed">
          <SectionDivider
            id="quest-journal-failed"
            label={uiText.quests_failed_label || t('hud.failed')}
            count={failedQuests.length}
            toneClass="text-love"
          />
          <div className="space-y-3">
            {failedQuests.map(quest => (
              <ArchivedQuestCard key={quest.quest_id} quest={quest} />
            ))}
          </div>
        </section>
      )}
    </div>
  )
}

function SectionDivider({
  id,
  label,
  count,
  toneClass,
}: {
  id: string
  label: string
  count: number
  toneClass: string
}) {
  return (
    <div className="mb-3 flex items-center gap-2.5">
      <h3
        id={id}
        className={`text-[11px] font-mono font-semibold uppercase tracking-[0.18em] ${toneClass}`}
      >
        {label}
      </h3>
      <span className="h-px flex-1 bg-subtle/60" />
      <span className="text-[11px] font-mono tabular-nums text-muted">{count}</span>
    </div>
  )
}

function ActiveQuestCard({ quest, isNew = false }: { quest: api.QuestItem; isNew?: boolean }) {
  const { t } = useI18n()
  const isReady = Boolean(quest.ready_to_turn_in)

  return (
    <article
      className={`rounded-xl border p-4 sm:p-5 transition-colors ${
        isReady || isNew
          ? 'border-gold/45 bg-gold/[0.06]'
          : 'border-subtle/75 bg-canvas/45'
      }`}
    >
      <div className="flex flex-wrap items-start justify-between gap-2.5">
        <div className="min-w-0">
          {quest.arc_title && (
            <div className="mb-1 text-[10px] font-mono uppercase tracking-[0.14em] text-iris">
              {typeof quest.chain_step === 'number'
                ? t('hud.storyArcPart', { title: quest.arc_title, step: quest.chain_step })
                : t('hud.storyArc', { title: quest.arc_title })}
            </div>
          )}
          <h4 className="text-base font-semibold font-prose text-text leading-snug tracking-tight">
            {quest.title}
          </h4>
          {quest.patron && (
            <p className="mt-0.5 text-xs text-muted">
              {t('hud.patron', { name: quest.patron })}
            </p>
          )}
        </div>
        <div className="flex flex-wrap items-center gap-1.5 shrink-0">
          {isNew && (
            <span className="text-[10px] font-mono font-semibold uppercase tracking-[0.12em] px-2 py-0.5 rounded-full bg-gold/20 text-gold border border-gold/45">
              {t('hud.newBadge')}
            </span>
          )}
          {isReady && (
            <span className="text-[10px] font-mono font-semibold uppercase tracking-[0.12em] px-2 py-0.5 rounded-full bg-gold/20 text-gold border border-gold/40">
              {t('hud.readyToTurnIn')}
            </span>
          )}
          {typeof quest.target_floor === 'number' && (
            <span className="text-[10px] font-mono uppercase tracking-[0.12em] px-2 py-0.5 rounded border border-subtle/80 bg-surface/80 text-muted">
              {t('hud.targetFloor', { floor: quest.target_floor })}
            </span>
          )}
          <span
            className={`text-[10px] font-mono uppercase tracking-[0.12em] px-2 py-0.5 rounded border ${questKindBadgeClass(quest.kind)}`}
          >
            {questKindLabel(quest.kind, t)}
          </span>
        </div>
      </div>

      {quest.message && quest.message !== quest.summary && (
        <p className="mt-3 text-sm font-prose leading-relaxed text-text/85">
          {quest.message}
        </p>
      )}

      <div className="mt-3.5 rounded-lg border border-subtle/60 bg-surface/65 px-3.5 py-2.5 space-y-2">
        {quest.summary && (
          <p className="text-xs sm:text-[13px] font-medium leading-relaxed text-text">
            {quest.summary}
          </p>
        )}
        {(quest.progress || quest.reward_summary) && (
          <div className="flex flex-wrap items-center justify-between gap-x-4 gap-y-1.5 pt-1.5 border-t border-subtle/40 text-xs">
            {quest.progress && (
              <div className="flex items-center gap-1.5">
                <span className="font-mono uppercase tracking-wider text-[10px] text-muted">
                  {t('hud.progressLabel')}
                </span>
                <span
                  className={`font-mono font-medium tabular-nums ${
                    isReady ? 'text-gold' : 'text-foam'
                  }`}
                >
                  {quest.progress}
                </span>
              </div>
            )}
            {quest.reward_summary && (
              <div className="flex items-center gap-1.5">
                <span className="font-mono uppercase tracking-wider text-[10px] text-muted">
                  {t('hud.rewardLabel')}
                </span>
                <span className="font-mono text-text/85">{quest.reward_summary}</span>
              </div>
            )}
          </div>
        )}
      </div>
    </article>
  )
}

function ArchivedQuestCard({ quest }: { quest: api.QuestItem }) {
  const { t } = useI18n()
  const isCompleted = quest.status === 'completed'

  return (
    <article
      className={`rounded-xl border p-4 ${
        isCompleted
          ? 'border-pine/25 bg-pine/[0.05]'
          : 'border-love/25 bg-love/[0.05]'
      }`}
    >
      <div className="flex flex-wrap items-start justify-between gap-2">
        <div className="min-w-0">
          {quest.arc_title && (
            <div className="mb-0.5 text-[10px] font-mono uppercase tracking-[0.14em] text-iris/90">
              {typeof quest.chain_step === 'number'
                ? t('hud.storyArcPart', { title: quest.arc_title, step: quest.chain_step })
                : t('hud.storyArc', { title: quest.arc_title })}
            </div>
          )}
          <h4 className="text-sm font-semibold font-prose text-text leading-snug">
            {quest.title}
          </h4>
          {(quest.patron || typeof quest.target_floor === 'number') && (
            <p className="mt-0.5 text-xs text-muted">
              {[
                quest.patron ? t('hud.patron', { name: quest.patron }) : null,
                typeof quest.target_floor === 'number'
                  ? t('hud.targetFloor', { floor: quest.target_floor })
                  : null,
              ]
                .filter(Boolean)
                .join(' · ')}
            </p>
          )}
        </div>
        <span className="shrink-0 text-[10px] font-mono uppercase tracking-[0.14em] text-muted">
          {questKindLabel(quest.kind, t)}
        </span>
      </div>

      {quest.summary && (
        <p className="mt-2 text-xs leading-relaxed text-text/80">{quest.summary}</p>
      )}

      {quest.lore && (
        <div className="mt-2.5 pt-2 border-t border-subtle/40 text-xs leading-relaxed">
          <span className="font-mono uppercase tracking-wider text-[10px] text-pine mr-2">
            {t('hud.chronicleNote')}
          </span>
          <span className="font-prose italic text-text/85">{quest.lore}</span>
        </div>
      )}
    </article>
  )
}

function FallbackObjectivesView({ uiSnapshot }: { uiSnapshot: api.UiSnapshot }) {
  const { t } = useI18n()
  const objectives = uiSnapshot.objectives ?? []
  const uiText = uiSnapshot.ui_text

  if (objectives.length === 0) {
    return (
      <div className="rounded-xl border border-subtle/50 bg-canvas/30 px-5 py-8 text-center">
        <p className="text-sm font-prose text-muted leading-relaxed">
          {uiSnapshot.objective_message || uiText.quests_empty || t('hud.noQuestsRecorded')}
        </p>
      </div>
    )
  }

  return (
    <div className="space-y-3">
      {objectives.map((item, idx) => (
        <article
          key={item.stage_id || idx}
          className="rounded-xl border border-subtle/70 bg-canvas/45 p-4"
        >
          {item.quest_title && (
            <h4 className="text-base font-semibold font-prose text-text mb-1">
              {item.quest_title}
            </h4>
          )}
          <p className="text-sm font-medium text-text leading-relaxed">{item.summary}</p>
          {item.message && item.message !== item.summary && (
            <p className="mt-1.5 text-xs text-muted leading-relaxed">{item.message}</p>
          )}
        </article>
      ))}
    </div>
  )
}
