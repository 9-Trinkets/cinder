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

function LevelBar({ player }: { player: api.PlayerStatus }) {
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
    <div>
      <div className="flex items-baseline justify-between text-xs">
        <span className="text-text font-medium">{levelText}</span>
        <span className="text-muted font-mono text-[11px] tabular-nums">{xpText}</span>
      </div>
      <div className="mt-1 h-1.5 w-full rounded-full bg-overlay overflow-hidden">
        <div
          role="progressbar"
          aria-valuenow={player.xp}
          aria-valuemin={0}
          aria-valuemax={player.xp_max || 1}
          className="h-full rounded-full transition-all duration-300"
          style={{
            width: `${player.xp_max > 0 ? (player.xp / player.xp_max) * 100 : 100}%`,
            backgroundColor: 'var(--color-gold)',
          }}
        />
      </div>
    </div>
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

  const levelBadge = showLevel ? (
    <span className="normal-case tracking-normal font-mono text-[11px] text-gold tabular-nums">
      {player.level_label ? `${player.level_label} ${player.level}` : t('hud.lv', { n: player.level })}
    </span>
  ) : undefined

  return (
    <Section title={t('hud.vitals')} badge={levelBadge} defaultOpen>
      <div className="flex items-baseline justify-between text-xs">
        <span className="text-text">{t('hud.hp')}</span>
        <span className="text-muted font-mono text-[11px] tabular-nums">
          {player.hp}/{player.hp_max}
        </span>
      </div>
      <div className="h-1.5 w-full rounded-full bg-overlay overflow-hidden">
        <div
          className="h-full rounded-full transition-all duration-300"
          style={{
            width: `${player.hp_max > 0 ? (player.hp / player.hp_max) * 100 : 0}%`,
            backgroundColor: 'var(--color-pine)',
          }}
        />
      </div>
      {player.mp !== undefined && player.mp_max !== undefined && (
        <>
          <div className="flex items-baseline justify-between text-xs mt-1.5">
            <span className="text-text">{t('hud.mp')}</span>
            <span className="text-muted font-mono text-[11px] tabular-nums">
              {player.mp}/{player.mp_max}
            </span>
          </div>
          <div className="h-1.5 w-full rounded-full bg-overlay overflow-hidden">
            <div
              className="h-full rounded-full transition-all duration-300"
              style={{
                width: `${player.mp_max > 0 ? (player.mp / player.mp_max) * 100 : 0}%`,
                backgroundColor: 'var(--color-iris)',
              }}
            />
          </div>
        </>
      )}
      {showLevel && (
        <div className="pt-1.5">
          <LevelBar player={player} />
        </div>
      )}
      {statPairs.length > 0 && (
        <div className="grid grid-cols-2 gap-x-3 gap-y-1 text-xs pt-1.5 border-t border-overlay/40">
          {statPairs.map(stat => (
            <div key={stat.key} className="flex items-baseline justify-between gap-1.5">
              <span className="text-muted truncate">{stat.label}</span>
              <span className="text-text font-medium font-mono text-[11px] tabular-nums">
                {stat.value}
              </span>
            </div>
          ))}
        </div>
      )}
    </Section>
  )
}

export function LevelSection({ player }: { player: api.PlayerStatus }) {
  const { t } = useI18n()
  const levelTitle = player.level_label ?? t('hud.level')

  return (
    <Section title={levelTitle} defaultOpen>
      <LevelBar player={player} />
    </Section>
  )
}

export function SkillsSection({ skills }: { skills?: api.PlayerSkillItem[] }) {
  const { t } = useI18n()
  if (!skills || skills.length === 0) return null

  return (
    <Section
      title={t('hud.skills')}
      badge={
        <span className="normal-case tracking-normal font-mono text-[11px] text-muted tabular-nums">
          {skills.length}
        </span>
      }
    >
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
            <li key={skill.id} className="py-1.5 first:pt-0 last:pb-0 text-xs">
              <div className="flex items-baseline justify-between gap-2">
                <span className="min-w-0 truncate font-medium text-text">
                  {skill.label}
                  <span className="ml-1.5 text-[10px] font-mono text-pine">
                    {t('hud.lv', { n: skill.level })}
                  </span>
                </span>
                <span className="shrink-0 text-[10px] tabular-nums text-muted font-mono">
                  {isMax
                    ? t('hud.max')
                    : t('hud.spOfMax', { sp: skill.sp, max: skill.sp_level_max })}
                </span>
              </div>
              <div className="mt-1 h-1 w-full rounded-full bg-overlay overflow-hidden">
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
                <div className="mt-0.5 text-[10px] text-muted">{skill.scalar_summary}</div>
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

  const orderLabel = (order: string) => {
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

  return (
    <Section
      title={t('hud.party')}
      badge={
        <span className="normal-case tracking-normal font-mono text-[11px] text-muted tabular-nums">
          {party.length}
        </span>
      }
      defaultOpen
    >
      <ul className="space-y-2">
        {party.map(member => (
          <li
            key={member.id}
            className="rounded-lg border border-subtle bg-surface/40 p-2.5 transition duration-200"
          >
            <button
              type="button"
              onClick={() => onOpenPanel?.(member.order_panel)}
              className="group w-full text-left transition duration-200 hover:text-pine cursor-pointer"
            >
              <span className="flex items-start justify-between gap-2">
                <span className="min-w-0">
                  <span className="block truncate text-xs font-medium text-text">
                    {member.label}
                  </span>
                  <span className="mt-0.5 block text-[10px] uppercase tracking-[0.14em] text-pine">
                    {member.order ? orderLabel(member.order) : t('hud.noOrder')}
                    {levelsRevealed ? ` · ${t('hud.lv', { n: member.level })}` : ''}
                  </span>
                </span>
                <span className="text-muted transition-transform duration-200 group-hover:translate-x-0.5">
                  ›
                </span>
              </span>
              <span className="mt-1.5 flex items-center gap-2">
                <span className="h-1 flex-1 overflow-hidden rounded-full bg-overlay">
                  <span
                    className="block h-full rounded-full bg-pine transition-[width] duration-300"
                    style={{
                      width: `${member.hp_max > 0 ? (member.hp / member.hp_max) * 100 : 0}%`,
                    }}
                  />
                </span>
                <span className="text-[10px] tabular-nums text-muted font-mono">
                  {member.hp}/{member.hp_max}
                </span>
              </span>
            </button>

            {member.skills && member.skills.length > 0 && (
              <ul
                aria-label={t('hud.memberSkills', { name: member.label })}
                className="mt-2 flex flex-wrap gap-1"
              >
                {member.skills.map(skill => (
                  <li
                    key={skill.id}
                    title={
                      skill.kind ? `${titleize(skill.kind)} ${t('hud.skill')}` : t('hud.skill')
                    }
                    className={`max-w-full truncate rounded-full border px-1.5 py-0.5 text-[9px] font-medium leading-none ${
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
              <div className="mt-2 pt-2 border-t border-subtle/50 text-[11px]">
                <div className="text-[10px] uppercase tracking-wider text-muted font-mono mb-1">
                  {t('hud.equipped')}
                </div>
                <ul className="space-y-0.5">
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
              <div className="mt-2 pt-1.5 border-t border-subtle/50 text-[11px]">
                <div className="text-[10px] uppercase tracking-wider text-muted font-mono mb-1">
                  {t('hud.carrying')}
                </div>
                <ul className="space-y-0.5">
                  {member.inventory.map((item, i) => (
                    <li key={i} className="flex items-baseline justify-between gap-2 text-xs">
                      <span className="text-text truncate">{titleize(item.label)}</span>
                      {item.count > 1 && (
                        <span className="text-muted font-mono text-[11px] tabular-nums shrink-0">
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
