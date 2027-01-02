import type { ReactNode } from 'react'
import type {
  ActorSnapshot, CampaignCharter, InspectionData, PlannedArc, TranscriptLine, WorldSnapshot,
} from '../../api/inspector'
import { useI18n } from '../../i18n'

const rowStyle = 'border-b border-subtle/70 py-4'
const subheading = 'font-mono text-xs uppercase tracking-wider text-foam mb-2'

export function TranscriptView({ rows, offset }: { rows: TranscriptLine[]; offset: number }) {
  const { t } = useI18n()
  if (!rows.length) {
    return <p className="text-muted">{t(offset ? 'admin.noMoreLines' : 'admin.transcriptUnavailable')}</p>
  }
  return (
    <>
      <p className="text-sm text-muted">{t('admin.recordedLines')}</p>
      <ol className="mt-3 border-t border-subtle">
        {rows.map((line, index) => (
          <li key={index} className={`${rowStyle} grid gap-2 sm:grid-cols-[7.5rem_1fr]`}>
            <div className="font-mono text-xs text-foam">{t('admin.turn', { turn: line.turn_number })}</div>
            <div className="min-w-0">
              <p className="text-xs font-mono text-muted mb-1 break-words">
                {line.speaker ?? line.role}{line.target ? ` → ${line.target}` : ''}
              </p>
              <p className="whitespace-pre-wrap break-words">{line.text}</p>
            </div>
          </li>
        ))}
      </ol>
    </>
  )
}

export function QuestsView({ data }: { data: Extract<InspectionData, { kind: 'quests' }> }) {
  const { t } = useI18n()
  return (
    <>
      <p className="text-sm text-muted">{t('admin.questScope')}</p>
      <section className="mt-6" aria-labelledby="planned-quests">
        <h3 id="planned-quests" className={subheading}>{t('admin.plannedQuests')}</h3>
        {data.planned_arc ? <PlannedQuests arc={data.planned_arc} />
          : <QuestEmptyState>{t('admin.noPlannedQuests')}</QuestEmptyState>}
      </section>
      <section className="mt-6" aria-labelledby="completed-quests">
        <h3 id="completed-quests" className={subheading}>{t('admin.completedQuests')}</h3>
        <CompletedQuests data={data} />
      </section>
    </>
  )
}

function PlannedQuests({ arc }: { arc: PlannedArc }) {
  const { t } = useI18n()
  return (
    <div className="border-t border-subtle pt-3">
      <div className="flex flex-wrap items-baseline justify-between gap-x-3 gap-y-1">
        <h4 className="text-lg font-semibold break-words">{arc.title}</h4>
        <p className="font-mono text-xs text-foam">
          {t('admin.arcProgress', { number: arc.ordinal, completed: arc.completed, total: arc.total })}
          {arc.resolved && ` · ${t('admin.questStatus.completed')}`}
        </p>
      </div>
      {arc.beats.length > 0 && <ol className="mt-2">
        {arc.beats.map(beat => (
          <li key={beat.step} value={beat.step} className={`${rowStyle} grid grid-cols-[2rem_minmax(0,1fr)] gap-2`}>
            <span aria-hidden="true" className="font-mono text-sm text-foam tabular-nums">{String(beat.step).padStart(2, '0')}</span>
            <div className="break-words">
              <h5 className="font-semibold">{beat.title}</h5>
              <p className="text-xs font-mono text-muted">
                {t(`admin.questStatus.${beat.status}`)} · {beat.quest_type}
                {beat.floor !== null && ` · ${t('admin.arcFloor', { floor: beat.floor })}`}
              </p>
              <p className="mt-1">{beat.objective}</p>
              <Labeled label={t('admin.plannedDiscovery')}>{beat.discovery}</Labeled>
            </div>
          </li>
        ))}
      </ol>}
      {arc.finale_location && <Labeled label={t('admin.finaleLocation')}>{arc.finale_location}</Labeled>}
    </div>
  )
}

function QuestEmptyState({ children }: { children: ReactNode }) {
  return <p className="border-t border-subtle py-4 text-sm text-muted">{children}</p>
}

function CompletedQuests({ data }: { data: Extract<InspectionData, { kind: 'quests' }> }) {
  const { t } = useI18n()
  return (
    <>
      {!data.authored_available && <p className="mt-2 text-muted">{t('admin.missingPack')}</p>}
      {!data.rows.length ? <QuestEmptyState>{t(data.authored_available ? 'admin.noCompletedQuests' : 'admin.questHistoryUnavailable')}</QuestEmptyState> : (
        <ul className="mt-3 border-t border-subtle">
          {data.rows.map(quest => (
            <li key={quest.id} className={rowStyle}>
              <h4 className="text-lg font-semibold break-words">{quest.title}</h4>
              {quest.arc_title && (
                <p className="text-xs font-mono text-muted break-words">
                  {quest.chain_step === null ? quest.arc_title : t('admin.questArcStep', {
                    title: quest.arc_title, step: quest.chain_step,
                  })}
                </p>
              )}
              <p className="font-mono text-xs text-muted break-all">{quest.id}</p>
              {quest.follows_quest_id && <p className="mt-1 text-sm text-muted break-words">
                {t('admin.followsQuest', { id: quest.follows_quest_id })}
              </p>}
              {quest.recorded_outcome ? (
                <Labeled label={t('admin.recordedOutcome')}>{quest.recorded_outcome}</Labeled>
              ) : (
                <>
                  {quest.authored_note && <Labeled label={t('admin.authoredNote')}>{quest.authored_note}</Labeled>}
                  <p className="mt-2 text-sm text-muted">{t('admin.outcomeUnavailable')}</p>
                </>
              )}
            </li>
          ))}
        </ul>
      )}
    </>
  )
}

export function CampaignView({ charter }: { charter: CampaignCharter | null }) {
  const { t } = useI18n()
  if (!charter) return <p className="text-muted">{t('admin.charterUnavailable')}</p>
  return (
    <article className="border-t border-subtle pt-5 break-words">
      <h3 className="text-2xl font-bold">{charter.title}</h3>
      <p className="mt-2 max-w-prose whitespace-pre-wrap text-muted">{charter.opening}</p>
      <div className="mt-6 grid gap-6 lg:grid-cols-[1.4fr_1fr]">
        {!!charter.lore.length && <section>
          <h4 className={subheading}>{t('admin.lore')}</h4>
          <ul>{charter.lore.map(lore => (
            <li key={lore.id} className={rowStyle}>
              <p className="font-mono text-xs text-muted">{lore.kind} · {lore.visibility}</p>
              <p className="mt-1 whitespace-pre-wrap">{lore.statement}</p>
              {!!lore.topics.length && <p className="mt-1 text-sm text-muted">{lore.topics.join(' · ')}</p>}
            </li>
          ))}</ul>
        </section>}
        <div className="space-y-6">
          {!!charter.cast.length && <section>
            <h4 className={subheading}>{t('admin.recurringCast')}</h4>
            <ul>{charter.cast.map(character => (
              <li key={character.id} className={rowStyle}>
                <p className="font-semibold">{character.name}</p>
                <p className="text-sm text-muted">{character.role}</p>
                <p className="mt-1">{character.goal}</p>
                <p className="mt-1 text-sm text-muted">{character.connection}</p>
              </li>
            ))}</ul>
          </section>}
          {!!charter.arcs.length && <section>
            <h4 className={subheading}>{t('admin.storyArcs')}</h4>
            <ul>{charter.arcs.map(arc => (
              <li key={arc.id} className={rowStyle}>
                <p className="font-semibold">{arc.title}</p>
                <p className="mt-1">{arc.premise}</p>
              </li>
            ))}</ul>
          </section>}
        </div>
      </div>
    </article>
  )
}

export function WorldView({ world, bookmark }: { world: WorldSnapshot; bookmark: boolean }) {
  const { t } = useI18n()
  return (
    <>
      <p className="text-sm text-muted">{t(bookmark ? 'admin.bookmarkSnapshotScope' : 'admin.snapshotScope')}</p>
      {!world.content_available && <p className="mt-2 text-muted">{t('admin.missingPack')}</p>}
      <dl className="grid gap-4 sm:grid-cols-3 my-5 py-4 border-y border-subtle">
        <Fact label={t('admin.room')}>
          {world.room_title ?? world.room_id}
          {world.room_title && <small className="font-mono text-muted block break-all">{world.room_id}</small>}
        </Fact>
        <Fact label={t('admin.gameClock')}>
          {t('admin.clockValue', { day: world.day, time: world.time, turn: world.turn })}
        </Fact>
        <Fact label={t('admin.status')}>{t(`admin.status.${world.phase}`)}</Fact>
      </dl>
      <h3 className={subheading}>{t('admin.actors')}</h3>
      <div className="border-t border-subtle">
        {world.actors.map(actor => <Actor key={actor.id} actor={actor} />)}
      </div>
      {!!Object.keys(world.feature_states).length && (
        <KeyValues title={t('admin.features')} pairs={Object.entries(world.feature_states)} />
      )}
      {!!world.explored_floors.length && (
        <KeyValues title={t('admin.generatedFloors')}
          pairs={world.explored_floors.map(floor => [String(floor.number), floor.title])} />
      )}
    </>
  )
}

function Actor({ actor }: { actor: ActorSnapshot }) {
  const { t } = useI18n()
  return (
    <details className="border-b border-subtle/70 py-3">
      <summary className="cursor-pointer text-foam break-words">
        <span className="text-text font-semibold">{actor.name ?? actor.id}</span>
        {actor.is_player && <span className="text-xs ml-2">{t('admin.playerActor')}</span>}
        <span className="text-sm text-muted ml-2">{t(`admin.actor.${actor.status}`)}{actor.room_id ? ` · ${actor.room_id}` : ''}</span>
      </summary>
      <div className="pl-4 mt-3">
        {actor.name && <p className="font-mono text-xs text-muted break-all">{actor.id}</p>}
        <dl className="grid gap-4 sm:grid-cols-2 mt-3">
          <Fact label={t('admin.party')}>{actor.party_id ?? t('admin.noParty')}</Fact>
          <Fact label={t('admin.stance')}>{t(`admin.stance.${actor.stance}`)}</Fact>
        </dl>
        <KeyValues title={t('admin.stats')} pairs={Object.entries(actor.stats)} />
        <KeyValues title={t('admin.inventory')} pairs={actor.inventory} />
        <KeyValues title={t('admin.equipment')} pairs={Object.entries(actor.equipment)} />
      </div>
    </details>
  )
}

function KeyValues({ title, pairs }: { title: string; pairs: [string, string | number][] }) {
  if (!pairs.length) return null
  return (
    <section className="mt-5">
      <h4 className={subheading}>{title}</h4>
      <dl className="grid gap-3 sm:grid-cols-3">
        {pairs.map(([key, value]) => <Fact key={key} label={key}>{value}</Fact>)}
      </dl>
    </section>
  )
}

function Labeled({ label, children }: { label: string; children: ReactNode }) {
  return <div className="mt-2"><p className={subheading}>{label}</p><p className="whitespace-pre-wrap break-words">{children}</p></div>
}

function Fact({ label, children }: { label: string; children: ReactNode }) {
  return (
    <div className="min-w-0 break-words">
      <dt className="text-xs font-mono text-muted">{label}</dt>
      <dd className="mt-1">{children}</dd>
    </div>
  )
}
