import type { ReactNode } from 'react'
import type { MemorySnapshot } from '../../api/inspector'
import { useI18n } from '../../i18n'

export default function MemoryView({ memory, bookmark }: { memory: MemorySnapshot; bookmark: boolean }) {
  const { t } = useI18n()
  const conversations = Object.entries(memory.conversations)
  const personal = Object.entries(memory.personal_memories)
  return (
    <>
      <p className="max-w-prose text-sm text-muted">
        {t(bookmark ? 'admin.memory.bookmarkScope' : 'admin.memory.playScope')}
      </p>
      <div className="mt-6 grid gap-6 lg:grid-cols-2">
        <div className="min-w-0 space-y-6">
          <MemoryGroup title={t('admin.memory.conversations')} id="memory-conversations" empty={!conversations.length}>
            {conversations.map(([pair, conversation]) => (
              <details key={pair} className="border-b border-subtle/60 py-3">
                <summary className="cursor-pointer break-all font-mono text-sm text-foam">
                  {pair.replace('::', ' / ')}
                </summary>
                <div className="mt-3 space-y-3 pl-4">
                  {conversation.summary && (
                    <div>
                      <p className="text-xs font-mono text-muted">{t('admin.memory.summary')}</p>
                      <p className="whitespace-pre-wrap break-words">{conversation.summary}</p>
                    </div>
                  )}
                  {!!conversation.lines.length && (
                    <>
                      <p className="text-xs font-mono text-muted">{t('admin.memory.recent')}</p>
                      <ul className="space-y-3">
                        {conversation.lines.map((line, index) => (
                          <li key={index}>
                            <p className="break-words font-mono text-xs text-foam">
                              {t('admin.turn', { turn: line.turn_number })} · {t(`admin.memory.${line.kind}`)} · {line.speaker_name}
                              {line.target_label && ` → ${line.target_label}`}
                            </p>
                            <p className="mt-1 whitespace-pre-wrap break-words">{line.text}</p>
                          </li>
                        ))}
                      </ul>
                    </>
                  )}
                </div>
              </details>
            ))}
          </MemoryGroup>
          <MemoryGroup title={t('admin.memory.personal')} id="memory-personal" empty={!personal.length}>
            {personal.map(([id, notes]) => (
              <details key={id} className="border-b border-subtle/60 py-3">
                <summary className="cursor-pointer break-all font-mono text-sm text-foam">{id}</summary>
                <Notes notes={notes} />
              </details>
            ))}
          </MemoryGroup>
        </div>
        <div className="min-w-0 space-y-6">
          <MemoryGroup title={t('admin.memory.rumors')} id="memory-rumors" empty={!memory.rumors.length}>
            <Notes notes={memory.rumors} />
          </MemoryGroup>
          <MemoryGroup title={t('admin.memory.facts')} id="memory-facts" empty={!memory.facts.length}>
            <ul className="divide-y divide-subtle/60">
              {memory.facts.map(fact => (
                <li key={fact.id} className="py-3">
                  <p className="font-mono text-xs text-foam">{t(`admin.memory.${fact.visibility}`)} · {fact.kind}</p>
                  <p className="mt-1 whitespace-pre-wrap break-words">{fact.statement}</p>
                  {!!fact.topics.length && <p className="mt-1 break-words text-sm text-muted">{fact.topics.join(' · ')}</p>}
                </li>
              ))}
            </ul>
          </MemoryGroup>
          <MemoryGroup title={t('admin.memory.deeds')} id="memory-deeds" empty={!memory.deeds.length}>
            <Notes notes={memory.deeds} />
          </MemoryGroup>
        </div>
      </div>
    </>
  )
}

function MemoryGroup({ title, id, empty, children }: { title: string; id: string; empty: boolean; children: ReactNode }) {
  const { t } = useI18n()
  return (
    <section aria-labelledby={id} className="border-t border-foam/40 pt-3">
      <h3 id={id} className="mb-1 font-mono text-xs font-semibold uppercase tracking-wider text-foam">{title}</h3>
      {empty ? <p className="py-2 text-sm text-muted">{t('admin.memory.empty')}</p> : children}
    </section>
  )
}

function Notes({ notes }: { notes: string[] }) {
  return <ul className="list-disc space-y-2 py-2 pl-5">
    {notes.map((note, index) => <li key={index} className="whitespace-pre-wrap break-words">{note}</li>)}
  </ul>
}
