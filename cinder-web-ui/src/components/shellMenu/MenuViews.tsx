import Modal from '../Modal'
import type { UiSnapshot } from '../../api'
import { useI18n } from '../../i18n'

export function MenuBackButton({ onClick }: { onClick: () => void }) {
  const { t: i18n } = useI18n()
  return (
    <button
      type="button"
      onClick={onClick}
      className="text-xs font-mono uppercase tracking-widest text-muted hover:text-text cursor-pointer flex items-center gap-1.5 mb-3 transition-colors"
    >
      &lsaquo; {i18n('hud.back')}
    </button>
  )
}

export function RoomsMenuView({
  ui,
  busy,
  onBack,
  onClose,
  onSwitchRoom,
}: {
  ui: UiSnapshot
  busy: boolean
  onBack: () => void
  onClose: () => void
  onSwitchRoom: (roomId: string) => void
}) {
  const { t: i18n } = useI18n()
  const t = ui.ui_text
  return (
    <Modal title={t.room_switcher_title || i18n('hud.travel')} onClose={onClose}>
      <MenuBackButton onClick={onBack} />
      <div className="divide-y divide-subtle/40 border-t border-b border-subtle/40">
        {ui.rooms.map(r => (
          <button
            key={r.id}
            type="button"
            className="w-full py-3 px-1 flex items-center justify-between group hover:text-foam text-left cursor-pointer transition-colors disabled:opacity-50"
            onClick={() => onSwitchRoom(r.id)}
            disabled={busy}
          >
            <div>
              <span className="text-sm font-medium text-text group-hover:text-foam transition-colors block">
                {r.title}
              </span>
              {r.menu_text && r.menu_text.toLowerCase() !== r.title.toLowerCase() && (
                <span className="text-xs text-muted">{r.menu_text}</span>
              )}
            </div>
            <span className="text-xs text-foam opacity-0 group-hover:opacity-100 transition-opacity">
              {i18n('hud.travelTo')}
            </span>
          </button>
        ))}
      </div>
    </Modal>
  )
}

export function FollowMenuView({
  ui,
  busy,
  onBack,
  onClose,
  onFollowActor,
}: {
  ui: UiSnapshot
  busy: boolean
  onBack: () => void
  onClose: () => void
  onFollowActor: (actorId: string | null) => void
}) {
  const { t: i18n } = useI18n()
  const t = ui.ui_text
  return (
    <Modal title={t.follow_actor_title || i18n('hud.companions')} onClose={onClose}>
      <MenuBackButton onClick={onBack} />
      <div className="divide-y divide-subtle/40 border-t border-b border-subtle/40">
        {ui.follow_options.map(a => {
          const isFollowing =
            (a.id === 'none' && !ui.followed_actor_name) || a.title === ui.followed_actor_name
          return (
            <button
              key={a.id}
              type="button"
              className="w-full py-3 px-1 flex items-center justify-between group hover:text-foam text-left cursor-pointer transition-colors disabled:opacity-50"
              onClick={() => onFollowActor(a.id === 'none' ? null : a.id)}
              disabled={busy}
            >
              <div>
                <span className="text-sm font-medium text-text group-hover:text-foam transition-colors block">
                  {a.title}
                </span>
                {a.menu_text && <span className="text-xs text-muted">{a.menu_text}</span>}
              </div>
              {isFollowing && (
                <span className="text-xs font-mono uppercase tracking-wider text-foam bg-pine/15 px-2 py-0.5 rounded border border-pine/30">
                  {i18n('common.active')}
                </span>
              )}
            </button>
          )
        })}
      </div>
    </Modal>
  )
}

export function LanguageMenuView({
  ui,
  busy,
  onBack,
  onClose,
  onChangeLocale,
}: {
  ui: UiSnapshot
  busy: boolean
  onBack: () => void
  onClose: () => void
  onChangeLocale: (locale: string) => void
}) {
  const { t: i18n } = useI18n()
  const t = ui.ui_text
  return (
    <Modal title={t.language_modal_title || i18n('hud.language')} onClose={onClose}>
      <MenuBackButton onClick={onBack} />
      <div className="divide-y divide-subtle/40 border-t border-b border-subtle/40">
        {ui.locale_options.map(l => (
          <button
            key={l.code}
            type="button"
            className={`w-full py-3 px-1 flex items-center justify-between group text-left cursor-pointer transition-colors ${
              l.code === ui.current_locale
                ? 'text-foam font-semibold'
                : 'text-text hover:text-foam'
            }`}
            onClick={() => onChangeLocale(l.code)}
            disabled={busy || l.code === ui.current_locale}
          >
            <span className="text-sm">{l.label}</span>
            {l.code === ui.current_locale && (
              <span className="text-xs font-mono uppercase tracking-wider text-foam bg-pine/15 px-2 py-0.5 rounded border border-pine/30">
                {i18n('common.current')}
              </span>
            )}
          </button>
        ))}
      </div>
    </Modal>
  )
}

export function QuestsMenuView({
  ui,
  onBack,
  onClose,
}: {
  ui: UiSnapshot
  onBack: () => void
  onClose: () => void
}) {
  const { t: i18n } = useI18n()
  const t = ui.ui_text
  const groups = [
    { status: 'active', label: t.quests_active_label || i18n('common.active') },
    { status: 'completed', label: t.quests_completed_label || i18n('hud.completed') },
    { status: 'failed', label: t.quests_failed_label || i18n('hud.failed') },
  ] as const

  return (
    <Modal title={t.quests_menu_title || i18n('hud.questLog')} onClose={onClose}>
      <MenuBackButton onClick={onBack} />
      {ui.quests.length > 0 ? (
        <div className="space-y-5">
          {groups.map(group => {
            const quests = ui.quests.filter(quest => quest.status === group.status)
            if (quests.length === 0) return null
            return (
              <section key={group.status} aria-labelledby={`quests-${group.status}`}>
                <div className="mb-2 flex items-center gap-2">
                  <h3
                    id={`quests-${group.status}`}
                    className={`text-[10px] font-mono font-semibold uppercase tracking-[0.2em] ${
                      group.status === 'active'
                        ? 'text-foam'
                        : group.status === 'completed'
                          ? 'text-pine'
                          : 'text-love'
                    }`}
                  >
                    {group.label}
                  </h3>
                  <span className="h-px flex-1 bg-subtle/60" />
                  <span className="text-[10px] tabular-nums text-muted">{quests.length}</span>
                </div>
                <div className="space-y-2">
                  {quests.map(quest => (
                    <article
                      key={quest.quest_id}
                      className={`rounded-lg border p-3 ${
                        quest.status === 'active'
                          ? 'border-foam/25 bg-foam/5'
                          : quest.status === 'completed'
                            ? 'border-pine/20 bg-pine/5'
                            : 'border-love/25 bg-love/5'
                      }`}
                    >
                      <div className="flex items-start justify-between gap-3">
                        <h4 className="text-sm font-semibold leading-tight text-text">
                          {quest.title}
                        </h4>
                        <span className="shrink-0 text-[9px] font-mono uppercase tracking-[0.14em] text-muted">
                          {quest.kind}
                        </span>
                      </div>
                      {quest.summary && (
                        <p className="mt-1.5 text-xs leading-relaxed text-text/90">
                          {quest.summary}
                        </p>
                      )}
                      {quest.message && quest.message !== quest.summary && (
                        <p className="mt-1 text-[11px] leading-relaxed text-muted">
                          {quest.message}
                        </p>
                      )}
                    </article>
                  ))}
                </div>
              </section>
            )
          })}
        </div>
      ) : (
        <p className="border-y border-subtle/40 py-5 text-center text-sm text-muted">
          {t.quests_empty || i18n('hud.noQuestsRecorded')}
        </p>
      )}
    </Modal>
  )
}
