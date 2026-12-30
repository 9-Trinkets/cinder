import Modal from '../Modal'
import { QuestJournalContent } from '../QuestJournalModal'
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

  return (
    <Modal title={t.quests_menu_title || i18n('hud.questJournal')} size="wide" onClose={onClose}>
      <MenuBackButton onClick={onBack} />
      <QuestJournalContent uiSnapshot={ui} />
    </Modal>
  )
}
