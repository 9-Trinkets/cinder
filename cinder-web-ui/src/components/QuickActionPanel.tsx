import { memo, useState, useRef } from 'react'
import * as api from '../api'
import { groupLookOptions, groupOverflowActions, groupTeleportOptions } from '../utils/grouping'
import { titleize } from '../utils/text'
import type { QuickPanel } from '../hooks/playUtils'
import { useI18n } from '../i18n'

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
                const titleCounts = new Map<string, number>()
                for (const opt of options) {
                  titleCounts.set(opt.title, (titleCounts.get(opt.title) ?? 0) + 1)
                }
                const titleIndices = new Map<string, number>()

                return (
                  <div key={group} className="space-y-2">
                    <p className="text-[11px] text-muted uppercase tracking-wider px-1">{group}</p>
                    <div className="grid gap-2 sm:grid-cols-2">
                      {options.map(opt => {
                        const total = titleCounts.get(opt.title) ?? 1
                        const idx = (titleIndices.get(opt.title) ?? 0) + 1
                        titleIndices.set(opt.title, idx)

                        let displayTitle = titleize(opt.title.replace(/_/g, ' '))
                        if (total > 1 && !/#\d+$/.test(displayTitle)) {
                          displayTitle = `${displayTitle} #${idx}`
                        }

                        return (
                          <button
                            key={opt.id}
                            onClick={() => { void onLook(opt.command || opt.id) }}
                            disabled={busy}
                            className="block w-full text-left px-3 py-2 rounded-xl hover:bg-overlay border border-subtle disabled:opacity-50 cursor-pointer text-xs"
                          >
                            <span className="font-medium">{displayTitle}</span>
                          </button>
                        )
                      })}
                    </div>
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

            // Number options dynamically (#1, #2...) when multiple options share the same label
            const titleCounts = new Map<string, number>()
            for (const opt of genericOptions) {
              const key = opt.subtitle ? `${opt.title}:::${opt.subtitle}` : opt.title
              titleCounts.set(key, (titleCounts.get(key) ?? 0) + 1)
            }
            const titleIndices = new Map<string, number>()

            return (
              <div className="grid gap-2 sm:grid-cols-2">
                {genericOptions.map(opt => {
                  const key = opt.subtitle ? `${opt.title}:::${opt.subtitle}` : opt.title
                  const total = titleCounts.get(key) ?? 1
                  const idx = (titleIndices.get(key) ?? 0) + 1
                  titleIndices.set(key, idx)

                  let displayTitle = titleize(opt.title.replace(/_/g, ' '))
                  if (total > 1 && !/#\d+$/.test(displayTitle)) {
                    displayTitle = `${displayTitle} #${idx}`
                  }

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
                          <span className="block font-medium">{displayTitle}</span>
                          {opt.subtitle && opt.subtitle.toLowerCase() !== opt.title.toLowerCase() && (
                            <span className="block text-muted text-xs mt-0.5">{opt.subtitle}</span>
                          )}
                        </span>
                        {isSelected && <span className="text-gold text-sm" aria-label={t('hud.currentOrder')}>✓</span>}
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
