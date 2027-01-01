import * as api from '../../api'
import { groupTeleportOptions } from '../../utils/grouping'
import { titleize } from '../../utils/text'
import { useI18n } from '../../i18n'
import {
  type SubgroupSelection,
  cleanDisplayTitle,
  groupOptionsByTitle,
} from './formatters'

function OptionCardButton({
  title,
  count,
  subtitle,
  selected,
  disabled,
  hasSubpanel,
  currentOrderLabel,
  onClick,
}: {
  title: string
  count?: number
  subtitle?: string
  selected?: boolean
  disabled?: boolean
  hasSubpanel?: boolean
  currentOrderLabel: string
  onClick: () => void
}) {
  return (
    <button
      onClick={onClick}
      disabled={disabled}
      aria-pressed={selected}
      className={`group block w-full text-left px-3 py-2.5 rounded-xl border transition duration-200 ${
        selected
          ? hasSubpanel
            ? 'border-gold/50 bg-gold/10 hover:bg-gold/15 hover:border-gold/70 text-text cursor-pointer'
            : 'border-gold/50 bg-gold/10 text-text cursor-default'
          : 'border-subtle hover:bg-overlay hover:border-muted cursor-pointer'
      } disabled:opacity-50 disabled:cursor-not-allowed`}
    >
      <span className="flex items-center justify-between gap-3">
        <span>
          <span className="block font-medium">
            {title}
            {count && count > 1 ? (
              <span className="text-muted ml-1.5 font-normal text-xs">×{count}</span>
            ) : null}
          </span>
          {subtitle && <span className="block text-muted text-xs mt-0.5">{subtitle}</span>}
        </span>
        {selected || hasSubpanel ? (
          <span className="inline-flex items-center gap-1.5 shrink-0">
            {selected && (
              <span className="text-gold text-sm" aria-label={currentOrderLabel}>
                ✓
              </span>
            )}
            {hasSubpanel && (
              <span className="text-muted text-xs group-hover:text-text transition-colors">›</span>
            )}
          </span>
        ) : null}
      </span>
    </button>
  )
}

export function GenericPanelView({
  panel,
  panelConfig,
  uiSnapshot,
  options,
  busy,
  onSelectOption,
  onSelectSubgroup,
}: {
  panel: string
  panelConfig?: api.PanelConfigData
  uiSnapshot: api.UiSnapshot
  options: api.PanelOptionData[]
  busy: boolean
  onSelectOption: (panel: string, option: api.PanelOptionData) => void
  onSelectSubgroup: (subgroup: SubgroupSelection) => void
}) {
  const { t } = useI18n()
  const currentOrderLabel = t('hud.currentOrder')
  const isValueSortedPanel =
    panel === 'items' ||
    panel === 'equipment' ||
    panel === 'shop-buy' ||
    panel === 'shop-sell'
  const isPartyInventoryPanel =
    panel.startsWith('party-items:') ||
    panel.startsWith('party-equipment:')
  const optionStateLabel =
    panel === 'items' || panel === 'equipment' || isPartyInventoryPanel
      ? t('hud.equipped')
      : currentOrderLabel
  const groupLabel = (group: string) => {
    if (panel === 'interact' || panel === 'do') {
      if (group === 'people') return t('hud.interactGroupPeople')
      if (group === 'party') return uiSnapshot.ui_text.look_group_party || t('hud.partyMembers')
      if (group === 'foes') return t('hud.interactGroupFoes')
      if (group === 'features')
        return uiSnapshot.ui_text.look_group_things || t('hud.interactGroupFeatures')
      if (group === 'ground') return t('hud.itemGroupGround')
      return group
    }
    if (!isPartyInventoryPanel) return group
    if (group === 'equipped') return t('hud.equipped')
    if (group === 'carried') return t('hud.inPack')
    if (group === 'equipment') return t('hud.itemGroupEquipment')
    if (group === 'consumables') return t('hud.itemGroupConsumables')
    if (group === 'other') return t('hud.itemGroupOther')
    if (group === 'ground') return t('hud.itemGroupGround')
    return group
  }

  if (options.length === 0) {
    return <p className="text-muted italic text-sm px-1">{t('hud.nothingAvailable')}</p>
  }

  if (isValueSortedPanel) {
    return (
      <div className="grid gap-2 sm:grid-cols-2">
        {options.map(opt => (
          <OptionCardButton
            key={opt.id}
            title={titleize(opt.title)}
            count={opt.count}
            subtitle={opt.subtitle}
            selected={opt.selected}
            disabled={busy || opt.disabled}
            hasSubpanel={Boolean(opt.panel)}
            currentOrderLabel={optionStateLabel}
            onClick={() => onSelectOption(panel, opt)}
          />
        ))}
      </div>
    )
  }

  if (panelConfig?.layout === 'list') {
    const grouped = groupOptionsByTitle(options)
    return (
      <div className="space-y-2">
        {grouped.map((grp, index) => {
          if (grp.options.length === 1) {
            const opt = grp.options[0]
            return (
              <button
                key={opt.id}
                onClick={() => onSelectOption(panel, opt)}
                disabled={busy || opt.disabled}
                aria-pressed={opt.selected}
                className={`block w-full text-left px-3 py-2 rounded-xl border transition duration-150 disabled:opacity-50 disabled:cursor-not-allowed ${
                  opt.selected
                    ? 'border-pine bg-pine/15 text-text cursor-pointer'
                    : 'border-subtle hover:bg-overlay text-text cursor-pointer'
                }`}
              >
                <span className="text-muted mr-2">{index + 1}.</span>
                <span className="font-medium">
                  {cleanDisplayTitle(grp.baseTitle)}
                  {opt.count && opt.count > 1 ? (
                    <span className="text-muted ml-1.5 font-normal text-xs">×{opt.count}</span>
                  ) : null}
                </span>
                {opt.subtitle && <span className="text-muted ml-2">— {opt.subtitle}</span>}
                {opt.selected && (
                  <span className="text-pine ml-2" aria-label={currentOrderLabel}>
                    ✓
                  </span>
                )}
              </button>
            )
          }

          const allDisabled = grp.options.every(o => o.disabled)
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
              disabled={busy || allDisabled}
              className="group block w-full text-left px-3 py-2.5 rounded-xl border border-subtle hover:bg-overlay hover:border-muted cursor-pointer transition duration-150 disabled:opacity-50 disabled:cursor-not-allowed"
            >
              <div className="flex items-center justify-between">
                <span>
                  <span className="text-muted mr-2">{index + 1}.</span>
                  <span className="font-medium">
                    {cleanDisplayTitle(grp.baseTitle)}
                    <span className="text-muted ml-1.5 font-normal text-xs">
                      ×{grp.totalCount}
                    </span>
                  </span>
                </span>
                <span className="text-muted text-xs group-hover:text-text transition-colors">
                  ›
                </span>
              </div>
            </button>
          )
        })}
      </div>
    )
  }

  if (panel === 'talk' || panel === 'speak') {
    const partyIds = new Set((uiSnapshot.party ?? []).map(p => p.id))
    const roomActors = options.filter(opt => !partyIds.has(opt.id))
    const partyActors = options.filter(opt => partyIds.has(opt.id))

    const renderActorButton = (opt: api.PanelOptionData) => (
      <OptionCardButton
        key={opt.id}
        title={titleize(opt.title)}
        subtitle={
          opt.subtitle && opt.subtitle.toLowerCase() !== opt.title.toLowerCase()
            ? opt.subtitle
            : undefined
        }
        selected={opt.selected}
        disabled={busy || opt.disabled}
        currentOrderLabel={currentOrderLabel}
        onClick={() => onSelectOption(panel, opt)}
      />
    )

    if (roomActors.length > 0 && partyActors.length > 0) {
      return (
        <div className="space-y-4">
          <div className="space-y-2">
            <p className="text-[11px] font-semibold text-muted uppercase tracking-wider px-1">
              {t('hud.inThisRoom')}
            </p>
            <div className="grid gap-2 sm:grid-cols-2">{roomActors.map(renderActorButton)}</div>
          </div>
          <div className="space-y-2">
            <p className="text-[11px] font-semibold text-muted uppercase tracking-wider px-1">
              {t('hud.partyMembers')}
            </p>
            <div className="grid gap-2 sm:grid-cols-2">{partyActors.map(renderActorButton)}</div>
          </div>
        </div>
      )
    }
  }

  if (panel === 'teleport') {
    const groups = groupTeleportOptions(options, t)
    if (groups.length > 0) {
      return (
        <div className="space-y-4">
          {groups.map(([groupName, groupOpts]) => (
            <div key={groupName} className="space-y-2">
              <p className="text-[11px] font-semibold text-muted uppercase tracking-wider px-1">
                {groupLabel(groupName)}
              </p>
              <div className="grid gap-2 sm:grid-cols-2">
                {groupOpts.map(opt => (
                  <OptionCardButton
                    key={opt.id}
                    title={titleize(opt.title)}
                    subtitle={
                      opt.subtitle && opt.subtitle !== 'permanent' && opt.subtitle !== 'ephemeral'
                        ? opt.subtitle
                        : undefined
                    }
                    selected={opt.selected}
                    disabled={busy || opt.disabled}
                    currentOrderLabel={currentOrderLabel}
                    onClick={() => onSelectOption(panel, opt)}
                  />
                ))}
              </div>
            </div>
          ))}
        </div>
      )
    }
  }

  if (options.some(opt => Boolean(opt.group))) {
    const groupMap = new Map<string, api.PanelOptionData[]>()
    for (const opt of options) {
      const g = opt.group || ''
      if (!groupMap.has(g)) groupMap.set(g, [])
      groupMap.get(g)!.push(opt)
    }
    return (
      <div className="space-y-4">
        {Array.from(groupMap.entries()).map(([groupName, groupOpts]) => {
          const grouped = groupOptionsByTitle(groupOpts)
          return (
            <div key={groupName} className="space-y-2">
              {groupName && (
                <p className="text-[11px] font-semibold text-muted uppercase tracking-wider px-1">
                  {groupLabel(groupName)}
                </p>
              )}
              <div className="grid gap-2 sm:grid-cols-2">
                {grouped.map(grp => {
                  if (grp.options.length === 1) {
                    const opt = grp.options[0]
                    return (
                      <OptionCardButton
                        key={opt.id}
                        title={titleize(opt.title)}
                        count={opt.count}
                        subtitle={opt.subtitle}
                        selected={opt.selected}
                        disabled={busy || opt.disabled}
                        hasSubpanel={Boolean(opt.panel)}
                        currentOrderLabel={optionStateLabel}
                        onClick={() => onSelectOption(panel, opt)}
                      />
                    )
                  }

                  const allDisabled = grp.options.every(o => o.disabled)
                  return (
                    <button
                      key={grp.baseTitle}
                      onClick={() => {
                        onSelectSubgroup({
                          title: groupName
                            ? `${titleize(grp.baseTitle)} (${groupName})`
                            : titleize(grp.baseTitle),
                          prompt: t('hud.chooseSpecificItem'),
                          options: grp.options,
                        })
                      }}
                      disabled={busy || allDisabled}
                      className="group block w-full text-left px-3 py-2.5 rounded-xl border border-subtle hover:bg-overlay hover:border-muted cursor-pointer transition duration-200 disabled:opacity-50 disabled:cursor-not-allowed"
                    >
                      <div className="flex items-center justify-between">
                        <span className="font-medium">
                          {titleize(grp.baseTitle)}
                          <span className="text-muted ml-1.5 font-normal text-xs">
                            ×{grp.totalCount}
                          </span>
                        </span>
                        <span className="text-muted text-xs group-hover:text-text transition-colors">
                          ›
                        </span>
                      </div>
                    </button>
                  )
                })}
              </div>
            </div>
          )
        })}
      </div>
    )
  }

  // Group options dynamically under a single button when multiple options share the same base title
  const grouped = groupOptionsByTitle(options)
  return (
    <div className="grid gap-2 sm:grid-cols-2">
      {grouped.map(grp => {
        if (grp.options.length === 1) {
          const opt = grp.options[0]
          return (
            <OptionCardButton
              key={opt.id}
              title={cleanDisplayTitle(grp.baseTitle)}
              count={opt.count}
              subtitle={
                opt.subtitle && opt.subtitle.toLowerCase() !== grp.baseTitle.toLowerCase()
                  ? opt.subtitle
                  : undefined
              }
              selected={opt.selected}
              disabled={busy || opt.disabled}
              hasSubpanel={Boolean(opt.panel)}
              currentOrderLabel={currentOrderLabel}
              onClick={() => onSelectOption(panel, opt)}
            />
          )
        }

        const allDisabled = grp.options.every(o => o.disabled)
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
            disabled={busy || allDisabled}
            className="group block w-full text-left px-3 py-2.5 rounded-xl border border-subtle hover:bg-overlay hover:border-muted cursor-pointer transition duration-200 disabled:opacity-50 disabled:cursor-not-allowed"
          >
            <span className="flex items-center justify-between gap-3">
              <span>
                <span className="block font-medium">
                  {cleanDisplayTitle(grp.baseTitle)}
                  <span className="text-muted ml-1.5 font-normal text-xs">
                    ×{grp.totalCount}
                  </span>
                </span>
              </span>
              <span className="text-muted text-xs group-hover:text-text transition-colors">›</span>
            </span>
          </button>
        )
      })}
    </div>
  )
}
