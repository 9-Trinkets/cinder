import type { ReactNode } from 'react'
import type {
  ActorSnapshot, CampaignCharter, InspectionData, StoryArcSnapshot, TranscriptLine, WorldSnapshot,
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
      <section className="mt-6" aria-labelledby="story-threads">
        <h3 id="story-threads" className={subheading}>{t('admin.storyThreads')}</h3>
        {data.story_arcs.length > 0 ? <StoryThreads arcs={data.story_arcs} />
          : <QuestEmptyState>{t('admin.noStoryThreads')}</QuestEmptyState>}
      </section>
      <section className="mt-6" aria-labelledby="completed-quests">
        <h3 id="completed-quests" className={subheading}>{t('admin.completedQuests')}</h3>
        <CompletedQuests data={data} />
      </section>
    </>
  )
}

function StoryThreads({ arcs }: { arcs: StoryArcSnapshot[] }) {
  const { t } = useI18n()
  return (
    <ul className="border-t border-subtle">
      {arcs.map(arc => (
        <li key={arc.id} className={rowStyle}>
          <div className="flex flex-wrap items-baseline justify-between gap-x-3 gap-y-1">
            <h4 className="text-lg font-semibold break-words">{arc.title}</h4>
            <p className="font-mono text-xs text-foam">{arc.stage}</p>
          </div>
          {arc.premise && <p className="mt-1 text-sm text-muted break-words">{arc.premise}</p>}
          {arc.tension && <Labeled label={t('admin.threadTension')}>{arc.tension}</Labeled>}
          {arc.involved_actors.length > 0 && (
            <Labeled label={t('admin.threadCast')}>{arc.involved_actors.join(' · ')}</Labeled>
          )}
          {arc.clues.length > 0 && (
            <Labeled label={t('admin.threadClues')}>{arc.clues.join(' · ')}</Labeled>
          )}
          {arc.resolution && <Labeled label={t('admin.threadResolution')}>{arc.resolution}</Labeled>}
          {arc.quests.length > 0 && (
            <ol className="mt-2 space-y-1 text-sm">
              {arc.quests.map(q => (
                <li key={q.id} className="font-mono text-xs text-muted break-words">
                  {q.title} · {t(`admin.questStatus.${q.status}`)} · {t('admin.arcFloor', { floor: q.floor })}
                  {q.finale_location && ` · ${t('admin.finaleLocation')}: ${q.finale_location}`}
                </li>
              ))}
            </ol>
          )}
        </li>
      ))}
    </ul>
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
