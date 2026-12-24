import { useState } from 'react'
import Modal from './Modal'
import type { BookmarkInfo, UiSnapshot } from '../api'
import type { MenuView } from '../hooks/playUtils'
import { useI18n } from '../i18n'
import type { MessageKey } from '../i18n/strings'
import {
  FollowMenuView,
  LanguageMenuView,
  MenuBackButton,
  QuestsMenuView,
  RoomsMenuView,
} from './shellMenu/MenuViews'
import { BookmarksView } from './shellMenu/BookmarksView'

interface ShellMenuProps {
  ui: UiSnapshot
  view: MenuView
  onViewChange: (v: MenuView) => void
  onClose: () => void
  onSwitchRoom: (roomId: string) => void
  onFollowActor: (actorId: string | null) => void
  onChangeLocale: (locale: string) => void
  onExit: () => void
  busy: boolean
  playId?: string
  token?: string
  onCreateBookmark?: (label?: string) => Promise<BookmarkInfo | null>
  onResumeBookmark?: (bookmarkId: string) => Promise<boolean>
  onDeleteBookmark?: (bookmarkId: string) => Promise<boolean>
}

interface FlatItem {
  id: string
  label: string
}

const CANONICAL_FALLBACK: { id: string; labelKey: string; fallbackKey?: MessageKey }[] = [
  { id: 'bookmarks', labelKey: 'bookmark_menu_label', fallbackKey: 'hud.bookmarks' },
  { id: 'language', labelKey: 'language_menu_label', fallbackKey: 'hud.language' },
  { id: 'exit', labelKey: 'exit_label' },
]

const KNOWN_IDS = new Set(['rooms', 'follow', 'quests', 'bookmarks', 'language'])

const VIEW_ROUTE: Record<string, MenuView> = {
  rooms: 'rooms',
  follow: 'follow',
  quests: 'quests',
  bookmarks: 'bookmarks',
  language: 'language',
}

function isKnownMenuItem(id: string): boolean {
  return id === 'exit' || KNOWN_IDS.has(id) || !!VIEW_ROUTE[id]
}

function flattenItems(
  t: UiSnapshot['ui_text'],
  i18n: (key: MessageKey) => string,
): FlatItem[] {
  if (t.shell_menu.items.length > 0) {
    return t.shell_menu.items
      .filter(item => isKnownMenuItem(item.id))
      .map(item => ({ id: item.id, label: item.label }))
  }

  return CANONICAL_FALLBACK.map(entry => ({
    id: entry.id,
    label:
      (t[entry.labelKey as keyof typeof t] as string) ||
      (entry.fallbackKey ? i18n(entry.fallbackKey) : entry.id),
  })).filter(i => isKnownMenuItem(i.id))
}

function handleItemClick(id: string, onViewChange: (v: MenuView) => void, onExit: () => void) {
  if (id === 'exit') {
    onExit()
    return
  }
  const view = VIEW_ROUTE[id]
  if (view) onViewChange(view)
}

export default function ShellMenu({
  ui,
  view,
  onViewChange,
  onClose,
  onSwitchRoom,
  onFollowActor,
  onChangeLocale,
  onExit,
  busy,
  playId,
  token,
  onCreateBookmark,
  onResumeBookmark,
  onDeleteBookmark,
}: ShellMenuProps) {
  const { t: i18n } = useI18n()
  const t = ui.ui_text
  const items = flattenItems(t, i18n).filter(
    item => item.id !== 'quests' || ui.sidebar_sections.includes('quests'),
  )
  const goBack = () => onViewChange('main')

  if (view === 'rooms') {
    return (
      <RoomsMenuView
        ui={ui}
        busy={busy}
        onBack={goBack}
        onClose={onClose}
        onSwitchRoom={onSwitchRoom}
      />
    )
  }

  if (view === 'follow') {
    return (
      <FollowMenuView
        ui={ui}
        busy={busy}
        onBack={goBack}
        onClose={onClose}
        onFollowActor={onFollowActor}
      />
    )
  }

  if (view === 'language') {
    return (
      <LanguageMenuView
        ui={ui}
        busy={busy}
        onBack={goBack}
        onClose={onClose}
        onChangeLocale={onChangeLocale}
      />
    )
  }

  if (view === 'quests') {
    return <QuestsMenuView ui={ui} onBack={goBack} onClose={onClose} />
  }

  if (view === 'bookmarks') {
    return (
      <BookmarksView
        playId={playId}
        token={token}
        t={t}
        onViewChange={onViewChange}
        onClose={onClose}
        onCreateBookmark={onCreateBookmark}
        onResumeBookmark={onResumeBookmark}
        onDeleteBookmark={onDeleteBookmark}
        busy={busy}
      />
    )
  }

  return (
    <MainMenu
      items={items}
      t={t}
      ui={ui}
      onViewChange={onViewChange}
      onClose={onClose}
      onExit={onExit}
      busy={busy}
    />
  )
}

interface MainMenuProps {
  items: FlatItem[]
  t: UiSnapshot['ui_text']
  ui: UiSnapshot
  onViewChange: (v: MenuView) => void
  onClose: () => void
  onExit: () => void
  busy: boolean
}

function MainMenu({
  items,
  t,
  ui,
  onViewChange,
  onClose,
  onExit,
  busy,
}: MainMenuProps) {
  const { t: i18n } = useI18n()
  const [submenu, setSubmenu] = useState<{ id: string; label: string }[] | null>(null)
  const [submenuTitle, setSubmenuTitle] = useState('')

  if (submenu !== null) {
    return (
      <Modal title={submenuTitle} onClose={onClose}>
        <MenuBackButton
          onClick={() => {
            setSubmenu(null)
            setSubmenuTitle('')
          }}
        />
        <div className="divide-y divide-subtle/40 border-t border-b border-subtle/40">
          {submenu.map(child => (
            <button
              key={child.id}
              type="button"
              className="w-full py-3 px-1 flex items-center justify-between group hover:text-foam text-left cursor-pointer transition-colors"
              onClick={() => handleItemClick(child.id, onViewChange, onExit)}
            >
              <span className="text-sm font-medium text-text group-hover:text-foam transition-colors">
                {child.label}
              </span>
              <span className="text-muted group-hover:text-foam group-hover:translate-x-1 transition-transform">
                &rsaquo;
              </span>
            </button>
          ))}
        </div>
      </Modal>
    )
  }

  return (
    <Modal title={t.shell_menu_title || i18n('hud.menu')} onClose={onClose}>
      <div className="divide-y divide-subtle/40 border-t border-b border-subtle/40 my-1">
        {items.map(item => {
          const packItem = t.shell_menu.items.find(i => i.id === item.id)
          const hasChildren = packItem?.children && packItem.children.length > 0

          if (item.id === 'exit') {
            return (
              <button
                key={item.id}
                type="button"
                onClick={onExit}
                className="w-full py-3.5 px-1 flex items-center justify-between group text-left cursor-pointer transition-colors"
              >
                <div>
                  <span className="text-sm font-medium text-text group-hover:text-love transition-colors block">
                    {item.label}
                  </span>
                  <span className="text-xs text-muted">{i18n('hud.leaveChronicleSubtitle')}</span>
                </div>
                <span className="text-muted group-hover:text-love group-hover:translate-x-1 transition-transform">
                  &rsaquo;
                </span>
              </button>
            )
          }

          let subtitle = ''
          if (item.id === 'rooms') subtitle = i18n('hud.travelToChambers')
          else if (item.id === 'follow') {
            subtitle = ui.followed_actor_name
              ? i18n('hud.accompanying', { name: ui.followed_actor_name })
              : i18n('hud.travelUnaccompanied')
          } else if (item.id === 'quests') {
            const activeCount = ui.quests.filter(quest => quest.status === 'active').length
            subtitle =
              activeCount === 1
                ? i18n('hud.activeQuestOne')
                : i18n('hud.activeQuests', { count: activeCount })
          } else if (item.id === 'bookmarks') subtitle = i18n('hud.bookmarkSubtitle')
          else if (item.id === 'language') {
            subtitle =
              ui.locale_options.find(l => l.code === ui.current_locale)?.label || ui.current_locale
          }

          if (hasChildren) {
            const children = packItem!.children!
            return (
              <button
                key={item.id}
                type="button"
                onClick={() => {
                  setSubmenu(children)
                  setSubmenuTitle(item.label)
                }}
                className="w-full py-3.5 px-1 flex items-center justify-between group hover:text-foam text-left cursor-pointer transition-colors"
              >
                <div>
                  <span className="text-sm font-medium text-text group-hover:text-foam transition-colors block">
                    {item.label}
                  </span>
                  {subtitle && <span className="text-xs text-muted">{subtitle}</span>}
                </div>
                <span className="text-muted group-hover:text-foam group-hover:translate-x-1 transition-transform">
                  &rsaquo;
                </span>
              </button>
            )
          }

          return (
            <button
              key={item.id}
              type="button"
              onClick={() => handleItemClick(item.id, onViewChange, onExit)}
              disabled={busy}
              className="w-full py-3.5 px-1 flex items-center justify-between group hover:text-foam text-left cursor-pointer transition-colors disabled:opacity-50"
            >
              <div>
                <span className="text-sm font-medium text-text group-hover:text-foam transition-colors block">
                  {item.label}
                </span>
                {subtitle && <span className="text-xs text-muted">{subtitle}</span>}
              </div>
              <span className="text-muted group-hover:text-foam group-hover:translate-x-1 transition-transform">
                &rsaquo;
              </span>
            </button>
          )
        })}
      </div>
    </Modal>
  )
}
