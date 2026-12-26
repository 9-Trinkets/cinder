import * as api from '../../api'
import Section from '../Section'
import { titleize } from '../../utils/text'
import { useI18n } from '../../i18n'

const skillKindClasses: Record<api.SkillKind, string> = {
  attack: 'border-rose/30 bg-rose/10 text-rose',
  defend: 'border-pine/30 bg-pine/10 text-pine',
  heal: 'border-foam/30 bg-foam/10 text-foam',
  spell: 'border-iris/30 bg-iris/10 text-iris',
  passive: 'border-gold/30 bg-gold/10 text-gold',
  support: 'border-crt-glow/30 bg-crt-glow/10 text-crt-glow',
}

function formatOrderLabel(
  order: string,
  t: ReturnType<typeof useI18n>['t'],
): string {
  const known: Record<string, string> = {
    guard: t('hud.orderGuard'),
    follow: t('hud.orderFollow'),
    patrol: t('hud.orderPatrol'),
  }
  if (known[order]) return known[order]
  if (order.startsWith('deploy ') || order.startsWith('deploy:')) {
    const target = order.replace(/^deploy[:\s]+/, '').trim()
    return target ? t('hud.deployingTo', { target: titleize(target) }) : t('hud.deployed')
  }
  if (order === 'deploy') return t('hud.deployed')
  return t('hud.order', { order })
}

function MeterRow({
  label,
  valueText,
  current,
  max,
  colorVar,
}: {
  label: string
  valueText: string
  current: number
  max: number
  colorVar: string
}) {
  const pct = max > 0 ? Math.min(100, Math.max(0, (current / max) * 100)) : 0

  return (
    <div className="space-y-1.5">
      <div className="flex items-baseline justify-between gap-2 text-xs">
        <span className="text-text/90 font-medium">{label}</span>
        <span className="text-muted font-mono tabular-nums">{valueText}</span>
      </div>
      <div className="h-1.5 w-full rounded-full bg-overlay overflow-hidden">
        <div
          role="progressbar"
          aria-valuenow={current}
          aria-valuemin={0}
          aria-valuemax={max || 1}
          className="h-full rounded-full transition-all duration-300"
          style={{ width: `${pct}%`, backgroundColor: colorVar }}
        />
      </div>
    </div>
  )
}

function LevelMeter({ player }: { player: api.PlayerStatus }) {
  const { t } = useI18n()
  const levelText = player.level_label
    ? `${player.level_label} ${player.level}`
    : t('hud.levelN', { n: player.level })
  const xpText =
    player.xp_max > 0
      ? player.xp_label
        ? `${player.xp} / ${player.xp_max} ${player.xp_label}`
        : t('hud.xpOfMax', { current: player.xp, max: player.xp_max })
      : t('hud.max')

  return (
    <MeterRow
      label={levelText}
      valueText={xpText}
      current={player.xp_max > 0 ? player.xp : 1}
      max={player.xp_max > 0 ? player.xp_max : 1}
      colorVar="var(--color-gold)"
    />
  )
}

function VitalsMeters({
  player,
  showVitals,
  showLevel,
}: {
  player: api.PlayerStatus
  showVitals: boolean
  showLevel: boolean
}) {
  const { t } = useI18n()

  return (
    <div className="space-y-3.5">
      {showVitals && (
        <>
          <MeterRow
            label={t('hud.hp')}
            valueText={`${player.hp} / ${player.hp_max}`}
            current={player.hp}
            max={player.hp_max}
            colorVar="var(--color-pine)"
          />
          {player.mp !== undefined && player.mp_max !== undefined && (
            <MeterRow
              label={t('hud.mp')}
              valueText={`${player.mp} / ${player.mp_max}`}
              current={player.mp}
              max={player.mp_max}
              colorVar="var(--color-iris)"
            />
          )}
        </>
      )}
      {showLevel && <LevelMeter player={player} />}
    </div>
  )
}

/** Breathable, consistent vitals section for the desktop HUD rail. */
export function HudVitals({
  player,
  showVitals,
  showLevel,
}: {
  player: api.PlayerStatus
  showVitals: boolean
  showLevel: boolean
}) {
  const { t } = useI18n()
  if (!showVitals && !showLevel) return null

  const title = showVitals ? t('hud.vitals') : (player.level_label ?? t('hud.level'))

  return (
    <Section title={title}>
      <VitalsMeters player={player} showVitals={showVitals} showLevel={showLevel} />
    </Section>
  )
}

/** Calm, consistent companion rows for the desktop HUD rail. */
export function HudPartyList({
  party,
  levelsRevealed,
  onOpenPanel,
}: {
  party: api.PartyMember[]
  levelsRevealed: boolean
  onOpenPanel?: (panel: string) => void
}) {
  const { t } = useI18n()
  if (party.length === 0) return null

  return (
    <Section title={t('hud.party')}>
      <ul className="divide-y divide-subtle/40">
        {party.map(member => {
          const pct =
            member.hp_max > 0 ? Math.min(100, Math.max(0, (member.hp / member.hp_max) * 100)) : 0
          return (
            <li key={member.id} className="py-2.5 first:pt-0 last:pb-0">
              <button
                type="button"
                onClick={() => onOpenPanel?.(member.order_panel)}
                className="group w-full text-left space-y-1.5 cursor-pointer"
              >
                <div className="flex items-baseline justify-between gap-2 text-xs">
                  <span className="min-w-0 truncate font-medium text-text/90 group-hover:text-foam transition-colors">
                    {member.label}
                  </span>
                  <span className="shrink-0 flex items-center gap-1.5 font-mono text-muted tabular-nums">
                    <span>
                      {member.hp} / {member.hp_max}
                    </span>
                    <span className="text-muted/60 group-hover:text-text transition-colors">
                      &rsaquo;
                    </span>
                  </span>
                </div>
                <div className="h-1.5 w-full overflow-hidden rounded-full bg-overlay">
                  <div
                    className="h-full rounded-full bg-pine transition-[width] duration-300"
                    style={{ width: `${pct}%` }}
                  />
                </div>
                <div className="text-[11px] text-muted truncate">
                  {member.order ? formatOrderLabel(member.order, t) : t('hud.noOrder')}
                  {levelsRevealed ? ` · ${t('hud.lv', { n: member.level })}` : ''}
                </div>
              </button>
            </li>
          )
        })}
      </ul>
    </Section>
  )
}

export function VitalsSection({
  player,
  showLevel = false,
}: {
  player: api.PlayerStatus
  showLevel?: boolean
}) {
  const { t } = useI18n()
  const statPairs: Array<{ key: string; label: string; value: number }> = []
  if (player.attack !== undefined) {
    statPairs.push({ key: 'attack', label: t('hud.attack'), value: player.attack })
  }
  if (player.defense !== undefined) {
    statPairs.push({ key: 'defense', label: t('hud.defense'), value: player.defense })
  }
  for (const stat of player.stats) {
    statPairs.push({
      key: stat.id,
      label: titleize(stat.id.replace(/_/g, ' ')),
      value: stat.value,
    })
  }

  return (
    <Section title={t('hud.vitals')}>
      <div className="space-y-4">
        <VitalsMeters player={player} showVitals showLevel={showLevel} />

        {statPairs.length > 0 && (
          <div className="grid grid-cols-3 gap-2 pt-1">
            {statPairs.map(stat => (
              <div
                key={stat.key}
                className="rounded-lg border border-subtle/60 bg-canvas/45 px-2.5 py-2"
              >
                <div className="text-[11px] text-muted truncate">{stat.label}</div>
                <div className="mt-0.5 text-base font-mono font-medium text-text tabular-nums">
                  {stat.value}
                </div>
              </div>
            ))}
          </div>
        )}
      </div>
    </Section>
  )
}

export function LevelSection({ player }: { player: api.PlayerStatus }) {
  const { t } = useI18n()
  const levelTitle = player.level_label ?? t('hud.level')

  return (
    <Section title={levelTitle}>
      <LevelMeter player={player} />
    </Section>
  )
}

export function SkillsSection({ skills }: { skills?: api.PlayerSkillItem[] }) {
  const { t } = useI18n()
  if (!skills || skills.length === 0) return null

  return (
    <Section title={t('hud.skills')}>
      <ul className="divide-y divide-subtle/40">
        {skills.map(skill => {
          const isMax = skill.level >= 10
          const spSpan = skill.sp_level_max - skill.sp_level_min
          const spProgress = isMax
            ? 100
            : spSpan > 0
              ? Math.min(100, Math.max(0, ((skill.sp - skill.sp_level_min) / spSpan) * 100))
              : 0
          return (
            <li key={skill.id} className="py-2.5 first:pt-0 last:pb-0">
              <div className="flex items-baseline justify-between gap-2">
                <span className="min-w-0 truncate text-sm font-medium text-text">
                  {skill.label}
                  <span className="ml-2 text-xs font-mono text-pine">
                    {t('hud.lv', { n: skill.level })}
                  </span>
                </span>
                <span className="shrink-0 text-xs tabular-nums text-muted font-mono">
                  {isMax
                    ? t('hud.max')
                    : t('hud.spOfMax', { sp: skill.sp, max: skill.sp_level_max })}
                </span>
              </div>
              <div className="mt-1.5 h-1.5 w-full rounded-full bg-overlay overflow-hidden">
                <div
                  role="progressbar"
                  aria-valuenow={skill.sp}
                  aria-valuemin={skill.sp_level_min}
                  aria-valuemax={skill.sp_level_max}
                  className="h-full rounded-full transition-all duration-300"
                  style={{
                    width: `${spProgress}%`,
                    backgroundColor: 'var(--color-iris)',
                  }}
                />
              </div>
              {skill.scalar_summary && (
                <div className="mt-1 text-xs text-muted leading-relaxed">
                  {skill.scalar_summary}
                </div>
              )}
            </li>
          )
        })}
      </ul>
    </Section>
  )
}

export function PartySection({
  party,
  levelsRevealed,
  onOpenPanel,
}: {
  party: api.PartyMember[]
  levelsRevealed: boolean
  onOpenPanel?: (panel: string) => void
}) {
  const { t } = useI18n()
  if (party.length === 0) return null

  return (
    <Section title={t('hud.party')}>
      <ul className="space-y-3">
        {party.map(member => (
          <li
            key={member.id}
            className="rounded-xl border border-subtle/70 bg-canvas/40 p-3 transition duration-200"
          >
            <button
              type="button"
              onClick={() => onOpenPanel?.(member.order_panel)}
              className="group w-full text-left transition duration-200 hover:text-pine cursor-pointer"
            >
              <span className="flex items-start justify-between gap-2">
                <span className="min-w-0">
                  <span className="block truncate text-sm font-medium text-text">
                    {member.label}
                  </span>
                  <span className="mt-0.5 block text-xs text-pine">
                    {member.order ? formatOrderLabel(member.order, t) : t('hud.noOrder')}
                    {levelsRevealed ? ` · ${t('hud.lv', { n: member.level })}` : ''}
                  </span>
                </span>
                <span className="text-muted transition-transform duration-200 group-hover:translate-x-0.5">
                  &rsaquo;
                </span>
              </span>
              <span className="mt-2 flex items-center gap-2.5">
                <span className="h-1.5 flex-1 overflow-hidden rounded-full bg-overlay">
                  <span
                    className="block h-full rounded-full bg-pine transition-[width] duration-300"
                    style={{
                      width: `${member.hp_max > 0 ? (member.hp / member.hp_max) * 100 : 0}%`,
                    }}
                  />
                </span>
                <span className="text-xs tabular-nums text-muted font-mono">
                  {member.hp}/{member.hp_max}
                </span>
              </span>
            </button>

            {member.skills && member.skills.length > 0 && (
              <ul
                aria-label={t('hud.memberSkills', { name: member.label })}
                className="mt-2.5 flex flex-wrap gap-1.5"
              >
                {member.skills.map(skill => (
                  <li
                    key={skill.id}
                    title={
                      skill.kind ? `${titleize(skill.kind)} ${t('hud.skill')}` : t('hud.skill')
                    }
                    className={`max-w-full truncate rounded border px-1.5 py-0.5 text-[11px] font-medium leading-tight ${
                      skill.kind
                        ? skillKindClasses[skill.kind]
                        : 'border-subtle bg-overlay/60 text-muted'
                    }`}
                  >
                    {skill.label}
                    {levelsRevealed && skill.level !== undefined
                      ? ` ${t('hud.lv', { n: skill.level })}`
                      : ''}
                  </li>
                ))}
              </ul>
            )}

            {member.equipped_items && member.equipped_items.length > 0 && (
              <div className="mt-2.5 pt-2 border-t border-subtle/50">
                <div className="text-[11px] uppercase tracking-wider text-muted font-mono mb-1">
                  {t('hud.equipped')}
                </div>
                <ul className="space-y-1">
                  {member.equipped_items.map((item, i) => (
                    <li key={i} className="flex items-baseline justify-between gap-2 text-xs">
                      <span className="text-muted shrink-0">{titleize(item.slot)}</span>
                      <span className="text-text truncate text-right">{titleize(item.label)}</span>
                    </li>
                  ))}
                </ul>
              </div>
            )}

            {member.inventory && member.inventory.length > 0 && (
              <div className="mt-2.5 pt-2 border-t border-subtle/50">
                <div className="text-[11px] uppercase tracking-wider text-muted font-mono mb-1">
                  {t('hud.carrying')}
                </div>
                <ul className="space-y-1">
                  {member.inventory.map((item, i) => (
                    <li key={i} className="flex items-baseline justify-between gap-2 text-xs">
                      <span className="text-text truncate">{titleize(item.label)}</span>
                      {item.count > 1 && (
                        <span className="text-muted font-mono text-xs tabular-nums shrink-0">
                          ×{item.count}
                        </span>
                      )}
                    </li>
                  ))}
                </ul>
              </div>
            )}
          </li>
        ))}
      </ul>
    </Section>
  )
}
