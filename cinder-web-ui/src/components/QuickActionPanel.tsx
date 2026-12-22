import { memo, useState, useRef } from 'react'
import * as api from '../api'
import { groupLookOptions, groupOverflowActions, groupTeleportOptions } from '../utils/grouping'
import { titleize } from '../utils/text'
import type { QuickPanel } from '../hooks/playUtils'
import { useI18n } from '../i18n'

function normalizeHuskName(raw: string): string {
  const lower = raw.toLowerCase()
  if (/stalker/i.test(lower)) return 'Slime Stalker Husk'
  if (/crawler/i.test(lower)) return 'Frost Crawler Husk'
  if (/burrower/i.test(lower)) return 'Chitin Burrower Husk'
  if (/hulk/i.test(lower)) return 'Spore Hulk Husk'
  if (/strider/i.test(lower)) return 'Thorn Strider Husk'
  if (/mite/i.test(lower) || /husk/i.test(lower)) return 'Slime Mite Husk'
  return titleize(raw.replace(/_/g, ' ')).trim()
}

function cleanDisplayTitle(title: string): string {
  if (!title) return ''
  let cleaned = title.trim()
  // Strip any embedded or trailing UUID
  cleaned = cleaned.replace(/[-_]?[0-9a-fA-F]{8}-[0-9a-fA-F]{4}-[0-9a-fA-F]{4}-[0-9a-fA-F]{4}-[0-9a-fA-F]{12}/g, '').trim()

  // If this is a furnace feed action, preserve the "Feed <Husk> into furnace" format
  // without renaming batch actions like "Feed all husks into furnace".
  const feedMatch = cleaned.match(/^feed\s+(.*?)\s+into\s+furnace$/i)
  if (feedMatch) {
    const rawHusk = feedMatch[1].trim()
    if (/^all\b/i.test(rawHusk)) {
      return `Feed ${titleize(rawHusk)} into furnace`
    }
    const huskName = normalizeHuskName(rawHusk)
    return `Feed ${huskName} into furnace`
  }

  // If this is a bare husk item reference (e.g. in Take panel, Look panel, or Inventory)
  const isBareHusk = /husk\b/i.test(cleaned) && !/\b(?:all|into|from|with|at|to)\b/i.test(cleaned)
  if (isBareHusk) {
    return normalizeHuskName(cleaned)
  }

  return titleize(cleaned.replace(/_/g, ' ')).trim()
}

function getBaseActionTitle(title: string): string {
  const clean = cleanDisplayTitle(title)
  return clean.replace(/\s*#\d+\b/g, '').replace(/\s{2,}/g, ' ').trim()
}

function groupOptionsByTitle(options: api.PanelOptionData[]): Array<{
  baseTitle: string
  options: api.PanelOptionData[]
  totalCount: number
}> {
  const groups = new Map<string, api.PanelOptionData[]>()
  const order: string[] = []
  for (const opt of options) {
    const base = getBaseActionTitle(opt.title)
    if (!groups.has(base)) {
      groups.set(base, [])
      order.push(base)
    }
    groups.get(base)!.push(opt)
  }
  return order.map(base => {
    const opts = groups.get(base)!
    const totalCount = opts.reduce((sum, o) => sum + (o.count || 1), 0)
    return {
      baseTitle: base,
      options: opts,
      totalCount,
    }
  })
}

const QuickActionPanel = memo(function QuickActionPanel({
  panel,
  panelConfig,
  uiSnapshot,
  busy,
  onClose,
  onLook,
  onSelectOption,
  onOverflow,
}: {
  panel: QuickPanel
  panelConfig?: api.PanelConfigData
  uiSnapshot: api.UiSnapshot | null
  busy: boolean
  onClose: () => void
  onLook: (command: string) => Promise<void>
  onSelectOption: (panel: string, option: api.PanelOptionData) => void
  onOverflow: (action: api.OverflowAction) => void
}) {
  const { t } = useI18n()
  const [selectedGiveItem, setSelectedGiveItem] = useState<{ id: string; title: string } | null>(null)
  const [selectedSubgroup, setSelectedSubgroup] = useState<{
    title: string
    prompt?: string
    options: api.PanelOptionData[]
  } | null>(null)

  // Reset give and subgroup selection whenever panel switches or closes
  const prevPanelRef = useRef(panel)
  if (prevPanelRef.current !== panel) {
    prevPanelRef.current = panel
    if (selectedGiveItem !== null) {
      setSelectedGiveItem(null)
    }
    if (selectedSubgroup !== null) {
      setSelectedSubgroup(null)
    }
  }

  if (!panel || !uiSnapshot) return null

  const genericOptions = uiSnapshot.panel_options?.[panel] ?? []

  const isSubgroupStep2 = selectedSubgroup !== null
  const isGiveStep2 = panel === 'give' && selectedGiveItem !== null
  const isDeploySubpanel = panel.startsWith('party-order-deploy:')
  const deployMemberId = isDeploySubpanel ? panel.slice('party-order-deploy:'.length) : null

  const title = isSubgroupStep2
    ? selectedSubgroup.title
    : isGiveStep2
      ? t('hud.giveItem', { item: cleanDisplayTitle(selectedGiveItem.title) })
      : (panelConfig?.title
        ?? (panel === 'look'
          ? uiSnapshot.ui_text.look_panel_title
          : panel === 'overflow'
            ? uiSnapshot.ui_text.commands_panel_title
            : panel))

  const prompt = isSubgroupStep2
    ? (selectedSubgroup.prompt ?? t('hud.chooseSpecificItem'))
    : isGiveStep2
      ? t('hud.chooseCompanion')
      : panelConfig?.prompt

  const handleClose = () => {
    setSelectedGiveItem(null)
    setSelectedSubgroup(null)
    onClose()
  }

  return (
    <div className="absolute bottom-full inset-x-0 z-20 px-4 pb-2 flex justify-center pointer-events-none">
      <div className="max-w-2xl w-full pointer-events-auto rounded-2xl border border-subtle bg-surface/98 shadow-2xl backdrop-blur-sm">
        <div className="flex items-center justify-between px-4 py-3 border-b border-subtle">
          <div className="flex items-center gap-2.5">
            {isSubgroupStep2 && (
              <button
                type="button"
                onClick={() => setSelectedSubgroup(null)}
                className="text-xs text-muted hover:text-text px-2 py-0.5 rounded-md border border-subtle hover:border-muted cursor-pointer transition-colors"
                title={t('hud.back')}
              >
                &larr; {t('hud.back')}
              </button>
            )}
            {isGiveStep2 && (
              <button
                type="button"
                onClick={() => setSelectedGiveItem(null)}
                className="text-xs text-muted hover:text-text px-2 py-0.5 rounded-md border border-subtle hover:border-muted cursor-pointer transition-colors"
                title={t('hud.chooseDifferentItem')}
              >
                &larr; {t('hud.back')}
              </button>
            )}
            {isDeploySubpanel && (
              <button
                type="button"
                onClick={() => onSelectOption(panel, { id: 'back', title: t('hud.back'), panel: `party-order:${deployMemberId}` })}
                className="text-xs text-muted hover:text-text px-2 py-0.5 rounded-md border border-subtle hover:border-muted cursor-pointer transition-colors"
                title={t('hud.backToOrders')}
              >
                &larr; {t('hud.back')}
              </button>
            )}
            <div>
              <h3 className="text-sm font-semibold text-text">{title}</h3>
              {prompt && (
                <p className="text-xs text-muted mt-0.5">{prompt}</p>
              )}
            </div>
          </div>
          <button
            onClick={handleClose}
            aria-label={t('hud.close')}
            className="text-muted hover:text-text text-lg leading-none transition duration-200 active:scale-95 cursor-pointer"
          >
            &times;
          </button>
        </div>

        <div className="max-h-[40dvh] overflow-y-auto p-3 space-y-3">
          {isSubgroupStep2 && (
            <div className="grid gap-2 sm:grid-cols-2">
              {selectedSubgroup.options.map((opt, idx) => {
                let displayTitle = cleanDisplayTitle(opt.title)
                if (!/#\d+\b/.test(displayTitle)) {
                  displayTitle = `${displayTitle} #${idx + 1}`
                }
                const isDisabled = busy || opt.disabled

                return (
                  <button
                    key={opt.id}
                    onClick={() => {
                      setSelectedSubgroup(null)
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
                          opt.subtitle.toLowerCase() !== selectedSubgroup.title.toLowerCase() &&
                          opt.subtitle.toLowerCase() !== 'on the ground' && (
                            <span className="block text-muted text-xs mt-0.5">{opt.subtitle}</span>
                          )}
                      </span>
                    </span>
                  </button>
                )
              })}
            </div>
          )}

          {!isSubgroupStep2 && panel === 'look' && (
            (uiSnapshot.look_options ?? []).length === 0 ? (
              <p className="text-muted italic text-sm px-1">{t('hud.nothingInteresting')}</p>
            ) : (
              groupLookOptions(uiSnapshot.look_options, uiSnapshot.ui_text, t, uiSnapshot.party).map(([group, options]) => {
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
                              onClick={() => { void onLook(opt.command || opt.id) }}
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
                              setSelectedSubgroup({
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
                              <span className="text-muted text-xs group-hover:text-text transition-colors">›</span>
                            </span>
                          </button>
                        )
                      })}
                    </div>
                  </div>
                )
              })
            )
          )}

          {!isSubgroupStep2 && panel === 'overflow' && (
            (uiSnapshot.overflow_actions ?? []).length === 0 ? (
              <p className="text-muted italic text-sm px-1">{uiSnapshot.ui_text.commands_panel_empty}</p>
            ) : (
              groupOverflowActions(uiSnapshot.overflow_actions ?? [], uiSnapshot.ui_text).map(([group, items]) => (
                <div key={group} className="space-y-2">
                  <p className="text-[11px] font-semibold text-muted uppercase tracking-wider px-1">{group}</p>
                  {items.map(action => (
                    <button
                      key={action.id}
                      onClick={() => onOverflow(action)}
                      disabled={busy}
                      className="block w-full text-left px-3 py-2 rounded-xl hover:bg-overlay border border-subtle disabled:opacity-50 cursor-pointer"
                      title={action.usage}
                    >
                      <span className="font-medium">{titleize(action.label)}</span>
                      {action.usage && <span className="text-muted text-xs ml-2">— {action.usage}</span>}
                    </button>
                  ))}
                </div>
              ))
            )
          )}

          {!isSubgroupStep2 && panel === 'give' && isGiveStep2 && (
            <div className="grid gap-2 sm:grid-cols-2">
              {uiSnapshot.party.filter(member => member.in_room !== false).map(member => (
                <button
                  key={member.id}
                  onClick={() => {
                    const item = selectedGiveItem!
                    setSelectedGiveItem(null)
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
                        {member.order ? `${member.order.toUpperCase()} · ` : ''}HP {member.hp}/{member.hp_max}
                      </span>
                    </span>
                    <span className="text-pine text-sm opacity-0 group-hover:opacity-100 transition-opacity">&rarr;</span>
                  </span>
                </button>
              ))}
            </div>
          )}

          {!isSubgroupStep2 && panel === 'give' && !isGiveStep2 && (
            genericOptions.length === 0 ? (
              <p className="text-muted italic text-sm px-1">{t('hud.noItemsToGive')}</p>
            ) : (
              <div className="grid gap-2 sm:grid-cols-2">
                {genericOptions.map(opt => (
                  <button
                    key={opt.id}
                    onClick={() => {
                      if (uiSnapshot.party.length === 1) {
                        const cmd = opt.command || `give ${opt.id} to ${uiSnapshot.party[0].id}`
                        onSelectOption('give', { ...opt, command: cmd })
                      } else {
                        setSelectedGiveItem({ id: opt.id, title: opt.title })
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
                        {opt.subtitle && <span className="block text-muted text-xs mt-0.5">{opt.subtitle}</span>}
                      </span>
                      {uiSnapshot.party.length > 1 && (
                        <span className="text-muted text-xs group-hover:text-text transition-colors">&rsaquo;</span>
                      )}
                    </span>
                  </button>
                ))}
              </div>
            )
          )}

          {!isSubgroupStep2 && panel !== 'look' && panel !== 'overflow' && panel !== 'give' && genericOptions.length === 0 && (
            <p className="text-muted italic text-sm px-1">{t('hud.nothingAvailable')}</p>
          )}

          {!isSubgroupStep2 && panel !== 'look' && panel !== 'overflow' && panel !== 'give' && genericOptions.length > 0 && (() => {
            if (panelConfig?.layout === 'list') {
              const grouped = groupOptionsByTitle(genericOptions)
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
                          {opt.selected && <span className="text-pine ml-2" aria-label={t('hud.currentOrder')}>✓</span>}
                        </button>
                      )
                    }

                    const allDisabled = grp.options.every(o => o.disabled)
                    return (
                      <button
                        key={grp.baseTitle}
                        onClick={() => {
                          setSelectedSubgroup({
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
                              <span className="text-muted ml-1.5 font-normal text-xs">×{grp.totalCount}</span>
                            </span>
                          </span>
                          <span className="text-muted text-xs group-hover:text-text transition-colors">›</span>
                        </div>
                      </button>
                    )
                  })}
                </div>
              )
            }

            if (panel === 'talk' || panel === 'speak') {
              const partyIds = new Set((uiSnapshot.party ?? []).map(p => p.id))
              const roomActors = genericOptions.filter(opt => !partyIds.has(opt.id))
              const partyActors = genericOptions.filter(opt => partyIds.has(opt.id))

              const renderButton = (opt: api.PanelOptionData) => (
                <button
                  key={opt.id}
                  onClick={() => onSelectOption(panel, opt)}
                  disabled={busy || opt.disabled}
                  aria-pressed={opt.selected}
                  className={`group block w-full text-left px-3 py-2.5 rounded-xl border transition duration-200 ${
                    opt.selected
                      ? 'border-gold/50 bg-gold/10 text-text cursor-default'
                      : 'border-subtle hover:bg-overlay hover:border-muted cursor-pointer'
                  } disabled:cursor-not-allowed`}
                >
                  <span className="flex items-center justify-between gap-3">
                    <span>
                      <span className="block font-medium">{titleize(opt.title)}</span>
                      {opt.subtitle && opt.subtitle.toLowerCase() !== opt.title.toLowerCase() && (
                        <span className="block text-muted text-xs mt-0.5">{opt.subtitle}</span>
                      )}
                    </span>
                    {opt.selected && <span className="text-gold text-sm" aria-label={t('hud.currentOrder')}>✓</span>}
                  </span>
                </button>
              )

              if (roomActors.length > 0 && partyActors.length > 0) {
                return (
                  <div className="space-y-4">
                    <div className="space-y-2">
                      <p className="text-[11px] font-semibold text-muted uppercase tracking-wider px-1">
                        {t('hud.inThisRoom')}
                      </p>
                      <div className="grid gap-2 sm:grid-cols-2">
                        {roomActors.map(renderButton)}
                      </div>
                    </div>
                    <div className="space-y-2">
                      <p className="text-[11px] font-semibold text-muted uppercase tracking-wider px-1">
                        {t('hud.partyMembers')}
                      </p>
                      <div className="grid gap-2 sm:grid-cols-2">
                        {partyActors.map(renderButton)}
                      </div>
                    </div>
                  </div>
                )
              }
            }

            if (panel === 'teleport') {
              const groups = groupTeleportOptions(genericOptions, t)
              if (groups.length > 0) {
                return (
                  <div className="space-y-4">
                    {groups.map(([groupName, groupOpts]) => (
                      <div key={groupName} className="space-y-2">
                        <p className="text-[11px] font-semibold text-muted uppercase tracking-wider px-1">
                          {groupName}
                        </p>
                        <div className="grid gap-2 sm:grid-cols-2">
                          {groupOpts.map(opt => (
                            <button
                              key={opt.id}
                              onClick={() => onSelectOption(panel, opt)}
                              disabled={busy || opt.disabled}
                              aria-pressed={opt.selected}
                              className={`group block w-full text-left px-3 py-2.5 rounded-xl border transition duration-200 ${
                                opt.selected
                                  ? 'border-gold/50 bg-gold/10 text-text cursor-default'
                                  : 'border-subtle hover:bg-overlay hover:border-muted cursor-pointer'
                              } disabled:cursor-not-allowed`}
                            >
                              <span className="flex items-center justify-between gap-3">
                                <span>
                                  <span className="block font-medium">{titleize(opt.title)}</span>
                                  {opt.subtitle && opt.subtitle !== 'permanent' && opt.subtitle !== 'ephemeral' && (
                                    <span className="block text-muted text-xs mt-0.5">{opt.subtitle}</span>
                                  )}
                                </span>
                                {opt.selected && <span className="text-gold text-sm" aria-label={t('hud.currentOrder')}>✓</span>}
                              </span>
                            </button>
                          ))}
                        </div>
                      </div>
                    ))}
                  </div>
                )
              }
            }

            const hasGroups = genericOptions.some(opt => Boolean(opt.group))
            if (hasGroups) {
              const groupMap = new Map<string, api.PanelOptionData[]>()
              for (const opt of genericOptions) {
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
                            {groupName}
                          </p>
                        )}
                        <div className="grid gap-2 sm:grid-cols-2">
                          {grouped.map(grp => {
                            if (grp.options.length === 1) {
                              const opt = grp.options[0]
                              const isSelected = opt.selected
                              const isDisabled = busy || opt.disabled
                              return (
                                <button
                                  key={opt.id}
                                  onClick={() => onSelectOption(panel, opt)}
                                  disabled={isDisabled}
                                  aria-pressed={isSelected}
                                  className={`group block w-full text-left px-3 py-2.5 rounded-xl border transition duration-200 ${
                                    isSelected
                                      ? 'border-gold/50 bg-gold/10 text-text cursor-default'
                                      : 'border-subtle hover:bg-overlay hover:border-muted cursor-pointer'
                                  } disabled:cursor-not-allowed`}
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
                                    {isSelected && <span className="text-gold text-sm" aria-label={t('hud.currentOrder')}>✓</span>}
                                  </span>
                                </button>
                              )
                            }

                            const allDisabled = grp.options.every(o => o.disabled)
                            return (
                              <button
                                key={grp.baseTitle}
                                onClick={() => {
                                  setSelectedSubgroup({
                                    title: groupName ? `${titleize(grp.baseTitle)} (${groupName})` : titleize(grp.baseTitle),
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
                                    <span className="text-muted ml-1.5 font-normal text-xs">×{grp.totalCount}</span>
                                  </span>
                                  <span className="text-muted text-xs group-hover:text-text transition-colors">›</span>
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
            const grouped = groupOptionsByTitle(genericOptions)

            return (
              <div className="grid gap-2 sm:grid-cols-2">
                {grouped.map(grp => {
                  if (grp.options.length === 1) {
                    const opt = grp.options[0]
                    const isSelected = opt.selected
                    const isDisabled = busy || opt.disabled

                    return (
                      <button
                        key={opt.id}
                        onClick={() => onSelectOption(panel, opt)}
                        disabled={isDisabled}
                        aria-pressed={isSelected}
                        className={`group block w-full text-left px-3 py-2.5 rounded-xl border transition duration-200 ${
                          isSelected
                            ? 'border-gold/50 bg-gold/10 text-text cursor-default'
                            : 'border-subtle hover:bg-overlay hover:border-muted cursor-pointer'
                        } disabled:cursor-not-allowed`}
                      >
                        <span className="flex items-center justify-between gap-3">
                          <span>
                            <span className="block font-medium">
                              {cleanDisplayTitle(grp.baseTitle)}
                              {opt.count && opt.count > 1 ? (
                                <span className="text-muted ml-1.5 font-normal text-xs">×{opt.count}</span>
                              ) : null}
                            </span>
                            {opt.subtitle && opt.subtitle.toLowerCase() !== grp.baseTitle.toLowerCase() && (
                              <span className="block text-muted text-xs mt-0.5">{opt.subtitle}</span>
                            )}
                          </span>
                          {isSelected && <span className="text-gold text-sm" aria-label={t('hud.currentOrder')}>✓</span>}
                        </span>
                      </button>
                    )
                  }

                  const allDisabled = grp.options.every(o => o.disabled)

                  return (
                    <button
                      key={grp.baseTitle}
                      onClick={() => {
                        setSelectedSubgroup({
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
                            <span className="text-muted ml-1.5 font-normal text-xs">×{grp.totalCount}</span>
                          </span>
                        </span>
                        <span className="text-muted text-xs group-hover:text-text transition-colors">›</span>
                      </span>
                    </button>
                  )
                })}
              </div>
            )
          })()}
        </div>
      </div>
    </div>
  )
})

export default QuickActionPanel
