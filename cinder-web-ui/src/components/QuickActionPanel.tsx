import { memo, useState, useRef } from 'react'
import * as api from '../api'
import type { QuickPanel } from '../hooks/playUtils'
import { useI18n } from '../i18n'
import { type SubgroupSelection, cleanDisplayTitle } from './quickAction/formatters'
import {
  GivePanelView,
  LookPanelView,
  OverflowPanelView,
  SubgroupPanelView,
} from './quickAction/SpecialPanelViews'
import { GenericPanelView } from './quickAction/GenericPanelView'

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
  const [selectedGiveItem, setSelectedGiveItem] = useState<{ id: string; title: string } | null>(
    null,
  )
  const [selectedSubgroup, setSelectedSubgroup] = useState<SubgroupSelection | null>(null)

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
  const isCastTargetSubpanel = panel.startsWith('cast-target:')
  const isShopSubpanel = panel === 'shop-buy' || panel === 'shop-sell'

  const title = isSubgroupStep2
    ? selectedSubgroup.title
    : isGiveStep2
      ? t('hud.giveItem', { item: cleanDisplayTitle(selectedGiveItem.title) })
      : (panelConfig?.title ??
        (panel === 'look'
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
            {isShopSubpanel && (
              <button
                type="button"
                onClick={() =>
                  onSelectOption(panel, {
                    id: 'back',
                    title: t('hud.back'),
                    panel: 'shop',
                  })
                }
                className="text-xs text-muted hover:text-text px-2 py-0.5 rounded-md border border-subtle hover:border-muted cursor-pointer transition-colors"
                title={t('hud.backToShop')}
              >
                &larr; {t('hud.back')}
              </button>
            )}
            {isCastTargetSubpanel && (
              <button
                type="button"
                onClick={() =>
                  onSelectOption(panel, {
                    id: 'back',
                    title: t('hud.back'),
                    panel: 'cast',
                  })
                }
                className="text-xs text-muted hover:text-text px-2 py-0.5 rounded-md border border-subtle hover:border-muted cursor-pointer transition-colors"
                title={t('hud.backToSkills')}
              >
                &larr; {t('hud.back')}
              </button>
            )}
            {isDeploySubpanel && (
              <button
                type="button"
                onClick={() =>
                  onSelectOption(panel, {
                    id: 'back',
                    title: t('hud.back'),
                    panel: `party-order:${deployMemberId}`,
                  })
                }
                className="text-xs text-muted hover:text-text px-2 py-0.5 rounded-md border border-subtle hover:border-muted cursor-pointer transition-colors"
                title={t('hud.backToOrders')}
              >
                &larr; {t('hud.back')}
              </button>
            )}
            <div>
              <h3 className="text-sm font-semibold text-text">{title}</h3>
              {prompt && <p className="text-xs text-muted mt-0.5">{prompt}</p>}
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
            <SubgroupPanelView
              panel={panel}
              subgroup={selectedSubgroup}
              busy={busy}
              onClearSubgroup={() => setSelectedSubgroup(null)}
              onLook={onLook}
              onSelectOption={onSelectOption}
            />
          )}

          {!isSubgroupStep2 && panel === 'look' && (
            <LookPanelView
              uiSnapshot={uiSnapshot}
              busy={busy}
              onLook={onLook}
              onSelectSubgroup={setSelectedSubgroup}
            />
          )}

          {!isSubgroupStep2 && panel === 'overflow' && (
            <OverflowPanelView uiSnapshot={uiSnapshot} busy={busy} onOverflow={onOverflow} />
          )}

          {!isSubgroupStep2 && panel === 'give' && (
            <GivePanelView
              uiSnapshot={uiSnapshot}
              options={genericOptions}
              selectedGiveItem={selectedGiveItem}
              busy={busy}
              onSelectGiveItem={setSelectedGiveItem}
              onSelectOption={onSelectOption}
            />
          )}

          {!isSubgroupStep2 && panel !== 'look' && panel !== 'overflow' && panel !== 'give' && (
            <GenericPanelView
              panel={panel}
              panelConfig={panelConfig}
              uiSnapshot={uiSnapshot}
              options={genericOptions}
              busy={busy}
              onSelectOption={onSelectOption}
              onSelectSubgroup={setSelectedSubgroup}
            />
          )}
        </div>
      </div>
    </div>
  )
})

export default QuickActionPanel
