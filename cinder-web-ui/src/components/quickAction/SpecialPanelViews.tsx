import * as api from '../../api'
import { groupLookOptions, groupOverflowActions } from '../../utils/grouping'
import { titleize } from '../../utils/text'
import { useI18n } from '../../i18n'
import {
  type SubgroupSelection,
  cleanDisplayTitle,
  groupOptionsByTitle,
} from './formatters'

export function SubgroupPanelView({
  panel,
  subgroup,
  busy,
  onClearSubgroup,
  onLook,
  onSelectOption,
}: {
  panel: string
  subgroup: SubgroupSelection
  busy: boolean
  onClearSubgroup: () => void
  onLook: (command: string) => Promise<void>
  onSelectOption: (panel: string, option: api.PanelOptionData) => void
}) {
  return (
    <div className="grid gap-2 sm:grid-cols-2">
      {subgroup.options.map((opt, idx) => {
        let displayTitle = cleanDisplayTitle(opt.title)
        if (!/#\d+\b/.test(displayTitle)) {
          displayTitle = `${displayTitle} #${idx + 1}`
        }
        const isDisabled = busy || opt.disabled

        return (
          <button
            key={opt.id}
            onClick={() => {
              onClearSubgroup()
              if (panel === 'look') {
                void onLook(opt.command || opt.id)
              } else {
                onSelectOption(panel, opt)
              }
            }}
            disabled={isDisabled}
            aria-pressed={opt.selected}
            className="group block w-full text-left px-3 py-2.5 rounded-xl border border-subtle hover:bg-overlay hover:border-muted cursor-pointer transition duration-200 disabled:opacity-50 disabled:cursor-not-allowed"
          >
            <span className="flex items-center justify-between gap-3">
              <span>
                <span className="block font-medium">
                  {displayTitle}
                  {opt.count && opt.count > 1 ? (
                    <span className="text-muted ml-1.5 font-normal text-xs">×{opt.count}</span>
                  ) : null}
                </span>
                {opt.subtitle &&
                  opt.subtitle.toLowerCase() !== opt.title.toLowerCase() &&
                  opt.subtitle.toLowerCase() !== subgroup.title.toLowerCase() &&
                  opt.subtitle.toLowerCase() !== 'on the ground' && (
                    <span className="block text-muted text-xs mt-0.5">{opt.subtitle}</span>
                  )}
              </span>
            </span>
          </button>
        )
      })}
    </div>
  )
}

export function LookPanelView({
  uiSnapshot,
  busy,
  onLook,
  onSelectSubgroup,
}: {
  uiSnapshot: api.UiSnapshot
  busy: boolean
  onLook: (command: string) => Promise<void>
  onSelectSubgroup: (subgroup: SubgroupSelection) => void
}) {
  const { t } = useI18n()

  if ((uiSnapshot.look_options ?? []).length === 0) {
    return <p className="text-muted italic text-sm px-1">{t('hud.nothingInteresting')}</p>
  }

  return (
    <>
      {groupLookOptions(uiSnapshot.look_options, uiSnapshot.ui_text, t, uiSnapshot.party).map(
        ([group, options]) => {
          const grouped = groupOptionsByTitle(options)

          return (
            <div key={group} className="space-y-2">
              <p className="text-[11px] text-muted uppercase tracking-wider px-1">{group}</p>
              <div className="grid gap-2 sm:grid-cols-2">
                {grouped.map(grp => {
                  if (grp.options.length === 1) {
                    const opt = grp.options[0]
                    return (
                      <button
                        key={opt.id}
                        onClick={() => {
                          void onLook(opt.command || opt.id)
                        }}
                        disabled={busy}
                        className="block w-full text-left px-3 py-2 rounded-xl hover:bg-overlay border border-subtle disabled:opacity-50 cursor-pointer text-xs"
                      >
                        <span className="font-medium">
                          {cleanDisplayTitle(grp.baseTitle)}
                          {opt.count && opt.count > 1 ? (
                            <span className="text-muted ml-1.5 font-normal">×{opt.count}</span>
                          ) : null}
                        </span>
                      </button>
                    )
                  }

                  return (
                    <button
                      key={grp.baseTitle}
                      onClick={() => {
                        onSelectSubgroup({
                          title: cleanDisplayTitle(grp.baseTitle),
                          prompt: t('hud.chooseSpecificItem'),
                          options: grp.options,
                        })
                      }}
                      disabled={busy}
                      className="group block w-full text-left px-3 py-2 rounded-xl hover:bg-overlay hover:border-muted border border-subtle disabled:opacity-50 cursor-pointer text-xs transition duration-200"
                    >
                      <span className="flex items-center justify-between gap-2">
                        <span className="font-medium">
                          {cleanDisplayTitle(grp.baseTitle)}
                          <span className="text-muted ml-1.5 font-normal">×{grp.totalCount}</span>
                        </span>
                        <span className="text-muted text-xs group-hover:text-text transition-colors">
                          ›
                        </span>
                      </span>
                    </button>
                  )
                })}
              </div>
            </div>
          )
        },
      )}
    </>
  )
}

export function OverflowPanelView({
  uiSnapshot,
  busy,
  onOverflow,
}: {
  uiSnapshot: api.UiSnapshot
  busy: boolean
  onOverflow: (action: api.OverflowAction) => void
}) {
  if ((uiSnapshot.overflow_actions ?? []).length === 0) {
    return (
      <p className="text-muted italic text-sm px-1">{uiSnapshot.ui_text.commands_panel_empty}</p>
    )
  }

  const groups = groupOverflowActions(uiSnapshot.overflow_actions ?? [], uiSnapshot.ui_text)
  const showGroupHeadings = groups.length > 1

  return (
    <>
      {groups.map(([group, items]) => (
        <div key={group} className="space-y-2">
          {showGroupHeadings && (
            <p className="text-[11px] font-semibold text-muted uppercase tracking-wider px-1">
              {group}
            </p>
          )}
          <div className="grid gap-2 sm:grid-cols-2">
            {items.map(action => (
              <button
                key={action.id}
                onClick={() => onOverflow(action)}
                disabled={busy}
                className="block w-full text-left px-3 py-2.5 rounded-xl hover:bg-overlay border border-subtle disabled:opacity-50 cursor-pointer"
                title={action.usage}
              >
                <span className="font-medium">{titleize(action.label)}</span>
              </button>
            ))}
          </div>
        </div>
      ))}
    </>
  )
}

export function GivePanelView({
  uiSnapshot,
  options,
  selectedGiveItem,
  busy,
  onSelectGiveItem,
  onSelectOption,
}: {
  uiSnapshot: api.UiSnapshot
  options: api.PanelOptionData[]
  selectedGiveItem: { id: string; title: string } | null
  busy: boolean
  onSelectGiveItem: (item: { id: string; title: string } | null) => void
  onSelectOption: (panel: string, option: api.PanelOptionData) => void
}) {
  const { t } = useI18n()

  if (selectedGiveItem !== null) {
    return (
      <div className="grid gap-2 sm:grid-cols-2">
        {uiSnapshot.party
          .filter(member => member.in_room !== false)
          .map(member => (
            <button
              key={member.id}
              onClick={() => {
                const item = selectedGiveItem
                onSelectGiveItem(null)
                onSelectOption('give', {
                  id: `${item.id}:${member.id}`,
                  title: member.label,
                  command: `give ${item.id} to ${member.id}`,
                  disabled: false,
                  selected: false,
                })
              }}
              disabled={busy}
              className="group block w-full text-left px-3 py-2.5 rounded-xl border border-subtle hover:bg-overlay hover:border-pine cursor-pointer transition duration-200"
            >
              <span className="flex items-center justify-between gap-3">
                <span>
                  <span className="block font-medium text-text">{member.label}</span>
                  <span className="block text-muted text-xs mt-0.5">
                    {member.order ? `${member.order.toUpperCase()} · ` : ''}HP {member.hp}/
                    {member.hp_max}
                  </span>
                </span>
                <span className="text-pine text-sm opacity-0 group-hover:opacity-100 transition-opacity">
                  &rarr;
                </span>
              </span>
            </button>
          ))}
      </div>
    )
  }

  if (options.length === 0) {
    return <p className="text-muted italic text-sm px-1">{t('hud.noItemsToGive')}</p>
  }

  const renderGiveButton = (opt: api.PanelOptionData) => (
    <button
      key={opt.id}
      onClick={() => {
        if (uiSnapshot.party.length === 1) {
          const cmd = opt.command || `give ${opt.id} to ${uiSnapshot.party[0].id}`
          onSelectOption('give', { ...opt, command: cmd })
        } else {
          onSelectGiveItem({ id: opt.id, title: opt.title })
        }
      }}
      disabled={busy || opt.disabled}
      className="group block w-full text-left px-3 py-2.5 rounded-xl border border-subtle hover:bg-overlay hover:border-muted cursor-pointer transition duration-200"
    >
      <span className="flex items-center justify-between gap-3">
        <span>
          <span className="block font-medium">
            {titleize(opt.title)}
            {opt.count && opt.count > 1 ? (
              <span className="text-muted ml-1.5 font-normal text-xs">×{opt.count}</span>
            ) : null}
          </span>
          {opt.subtitle && (
            <span className="block text-muted text-xs mt-0.5">{opt.subtitle}</span>
          )}
        </span>
        {uiSnapshot.party.length > 1 && (
          <span className="text-muted text-xs group-hover:text-text transition-colors">
            &rsaquo;
          </span>
        )}
      </span>
    </button>
  )

  if (options.some(opt => Boolean(opt.group))) {
    const groupLabel = (group: string) => {
      if (group === 'equipment') return t('hud.itemGroupEquipment')
      if (group === 'consumables') return t('hud.itemGroupConsumables')
      if (group === 'other') return t('hud.itemGroupOther')
      return group
    }
    const groups = new Map<string, api.PanelOptionData[]>()
    for (const opt of options) {
      const g = opt.group || 'other'
      if (!groups.has(g)) groups.set(g, [])
      groups.get(g)!.push(opt)
    }
    return (
      <div className="space-y-4">
        {Array.from(groups.entries()).map(([groupName, groupOpts]) => (
          <div key={groupName} className="space-y-2">
            <p className="text-[11px] font-semibold text-muted uppercase tracking-wider px-1">
              {groupLabel(groupName)}
            </p>
            <div className="grid gap-2 sm:grid-cols-2">{groupOpts.map(renderGiveButton)}</div>
          </div>
        ))}
      </div>
    )
  }

  return <div className="grid gap-2 sm:grid-cols-2">{options.map(renderGiveButton)}</div>
}
