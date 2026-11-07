import { memo, useState, useRef } from 'react'
import * as api from '../api'
import { groupLookOptions, groupOverflowActions, groupTeleportOptions } from '../utils/grouping'
import { titleize } from '../utils/text'
import type { QuickPanel } from '../hooks/playUtils'
import { useI18n } from '../i18n'

function parseOptionNumberedInfo(title: string): { base: string; formattedTitle: string } | null {
  const m1 = title.match(/^(.*) #(\d+)$/)
  if (m1) {
    return { base: m1[1], formattedTitle: `${m1[1]} #${m1[2]}` }
  }
  const m2 = title.match(/^(.*)[_ ]husk[_ ]#?(\d+)$/i)
  if (m2) {
    const base = `${titleize(m2[1].replace(/_/g, ' '))} Husk`
    return { base, formattedTitle: `${base} #${m2[2]}` }
  }
  const m3 = title.match(/^(.*)[_ ](\d+)$/)
  if (m3 && m3[1].toLowerCase().includes('husk')) {
    const base = titleize(m3[1].replace(/_/g, ' '))
    return { base, formattedTitle: `${base} #${m3[2]}` }
  }
  return null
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

  // Reset give selection whenever panel switches or closes
  const prevPanelRef = useRef(panel)
  if (prevPanelRef.current !== panel) {
    prevPanelRef.current = panel
    if (selectedGiveItem !== null) {
      setSelectedGiveItem(null)
    }
  }

  if (!panel || !uiSnapshot) return null

  const genericOptions = uiSnapshot.panel_options?.[panel] ?? []

  const isGiveStep2 = panel === 'give' && selectedGiveItem !== null
  const isDeploySubpanel = panel.startsWith('party-order-deploy:')
  const deployMemberId = isDeploySubpanel ? panel.slice('party-order-deploy:'.length) : null

  const title = isGiveStep2
    ? t('hud.giveItem', { item: titleize(selectedGiveItem.title) })
    : (panelConfig?.title
      ?? (panel === 'look'
        ? uiSnapshot.ui_text.look_panel_title
        : panel === 'overflow'
          ? uiSnapshot.ui_text.commands_panel_title
          : panel))

  const prompt = isGiveStep2
    ? t('hud.chooseCompanion')
    : panelConfig?.prompt

  const handleClose = () => {
    setSelectedGiveItem(null)
    onClose()
  }

  return (
    <div className="absolute bottom-full inset-x-0 z-20 px-4 pb-2 flex justify-center pointer-events-none">
      <div className="max-w-2xl w-full pointer-events-auto rounded-2xl border border-subtle bg-surface/98 shadow-2xl backdrop-blur-sm">
        <div className="flex items-center justify-between px-4 py-3 border-b border-subtle">
          <div className="flex items-center gap-2.5">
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
          {panel === 'look' && (
            (uiSnapshot.look_options ?? []).length === 0 ? (
              <p className="text-muted italic text-sm px-1">{t('hud.nothingInteresting')}</p>
            ) : (
              groupLookOptions(uiSnapshot.look_options, uiSnapshot.ui_text, t, uiSnapshot.party).map(([group, options]) => {
                const renderLookButton = (opt: api.PanelOptionData) => {
                  const info = parseOptionNumberedInfo(opt.title)
                  const displayTitle = info ? info.formattedTitle : titleize(opt.title.replace(/_/g, ' '))
                  return (
                    <button
                      key={opt.id}
                      onClick={() => { void onLook(opt.command || opt.id) }}
                      disabled={busy}
                      className="block w-full text-left px-3 py-2 rounded-xl hover:bg-overlay border border-subtle disabled:opacity-50 cursor-pointer"
                    >
                      {displayTitle}
                    </button>
                  )
                }

                const groups = new Map<string, api.PanelOptionData[]>()
                const groupBaseTitles = new Map<string, string>()
                const orderedKeys: string[] = []
                for (const opt of options) {
                  const info = parseOptionNumberedInfo(opt.title)
                  const key = info ? info.base : opt.id
                  if (!groups.has(key)) {
                    groups.set(key, [])
                    orderedKeys.push(key)
                    if (info) {
                      groupBaseTitles.set(key, info.base)
                    }
                  }
                  groups.get(key)!.push(opt)
                }

                const hasNumberedGroups = Array.from(groups.entries()).some(
                  ([key, opts]) => opts.length > 1 && groupBaseTitles.has(key)
                )

                return (
                  <div key={group} className="space-y-2">
                    <p className="text-[11px] text-muted uppercase tracking-wider px-1">{group}</p>
                    {!hasNumberedGroups ? (
                      <div className="grid gap-2 sm:grid-cols-2">
                        {options.map(renderLookButton)}
                      </div>
                    ) : (
                      <div className="space-y-2">
                        {orderedKeys.map(key => {
                          const opts = groups.get(key)!
                          const baseTitle = groupBaseTitles.get(key)
                          if (baseTitle && opts.length > 1) {
                            return (
                              <details key={key} className="group border border-subtle rounded-xl overflow-hidden">
                                <summary className="p-3 bg-overlay/40 hover:bg-overlay cursor-pointer flex items-center justify-between font-medium select-none list-none">
                                  <span className="flex items-center gap-2">
                                    <span className="text-muted group-open:rotate-90 transition-transform inline-block font-mono text-xs">▶</span>
                                    <span>{titleize(baseTitle)}</span>
                                  </span>
                                  <span className="text-muted text-xs font-mono">×{opts.length}</span>
                                </summary>
                                <div className="p-2 grid gap-2 sm:grid-cols-2 bg-overlay/10 border-t border-subtle">
                                  {opts.map(renderLookButton)}
                                </div>
                              </details>
                            )
                          }
                          return (
                            <div key={key} className="grid gap-2 sm:grid-cols-2">
                              {opts.map(renderLookButton)}
                            </div>
                          )
                        })}
                      </div>
                    )}
                  </div>
                )
              })
            )
          )}

          {panel === 'overflow' && (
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

          {panel === 'give' && isGiveStep2 && (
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

          {panel === 'give' && !isGiveStep2 && (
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
                        <span className="block font-medium text-text">{titleize(opt.title)}</span>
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

          {panel !== 'look' && panel !== 'overflow' && panel !== 'give' && genericOptions.length === 0 && (
            <p className="text-muted italic text-sm px-1">{t('hud.nothingAvailable')}</p>
          )}

          {panel !== 'look' && panel !== 'overflow' && panel !== 'give' && genericOptions.length > 0 && (() => {
            if (panelConfig?.layout === 'list') {
              // One option per row, in the player's own words: no title-casing.
              return (
                <div className="space-y-2">
                  {genericOptions.map((opt, index) => (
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
                      <span className="font-medium">{opt.title}</span>
                      {opt.subtitle && <span className="text-muted ml-2">— {opt.subtitle}</span>}
                      {opt.selected && <span className="text-pine ml-2" aria-label={t('hud.currentOrder')}>✓</span>}
                    </button>
                  ))}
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

            const renderOptionButton = (opt: api.PanelOptionData) => {
              const info = parseOptionNumberedInfo(opt.title)
              const displayTitle = info ? info.formattedTitle : titleize(opt.title.replace(/_/g, ' '))
              return (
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
                      <span className="block font-medium">{displayTitle}</span>
                      {opt.subtitle && opt.subtitle.toLowerCase() !== opt.title.toLowerCase() && (
                        <span className="block text-muted text-xs mt-0.5">{opt.subtitle}</span>
                      )}
                    </span>
                    {opt.selected && <span className="text-gold text-sm" aria-label={t('hud.currentOrder')}>✓</span>}
                  </span>
                </button>
              )
            }

            // Check if options have numbered items like `<Base> #<N>`
            const groups = new Map<string, api.PanelOptionData[]>()
            const groupBaseTitles = new Map<string, string>()
            const orderedKeys: string[] = []
            for (const opt of genericOptions) {
              const info = parseOptionNumberedInfo(opt.title)
              const key = info ? info.base : opt.id
              if (!groups.has(key)) {
                groups.set(key, [])
                orderedKeys.push(key)
                if (info) {
                  groupBaseTitles.set(key, info.base)
                }
              }
              groups.get(key)!.push(opt)
            }

            const hasNumberedGroups = Array.from(groups.entries()).some(
              ([key, opts]) => opts.length > 1 && groupBaseTitles.has(key)
            )

            if (!hasNumberedGroups) {
              return (
                <div className="grid gap-2 sm:grid-cols-2">
                  {genericOptions.map(renderOptionButton)}
                </div>
              )
            }

            return (
              <div className="space-y-3">
                {orderedKeys.map(key => {
                  const opts = groups.get(key)!
                  const baseTitle = groupBaseTitles.get(key)
                  if (baseTitle && opts.length > 1) {
                    return (
                      <details key={key} className="group border border-subtle rounded-xl overflow-hidden">
                        <summary className="p-3 bg-overlay/40 hover:bg-overlay cursor-pointer flex items-center justify-between font-medium select-none list-none">
                          <span className="flex items-center gap-2">
                            <span className="text-muted group-open:rotate-90 transition-transform inline-block font-mono text-xs">▶</span>
                            <span>{titleize(baseTitle)}</span>
                          </span>
                          <span className="text-muted text-xs font-mono">×{opts.length}</span>
                        </summary>
                        <div className="p-2 grid gap-2 sm:grid-cols-2 bg-overlay/10 border-t border-subtle">
                          {opts.map(renderOptionButton)}
                        </div>
                      </details>
                    )
                  }
                  return (
                    <div key={key} className="grid gap-2 sm:grid-cols-2">
                      {opts.map(renderOptionButton)}
                    </div>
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
