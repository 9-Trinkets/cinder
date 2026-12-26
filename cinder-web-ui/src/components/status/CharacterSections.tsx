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

export function VitalsSection({ player }: { player: api.PlayerStatus }) {
  const { t } = useI18n()
  return (
    <Section title={t('hud.vitals')} defaultOpen>
      <div className="flex items-baseline justify-between text-xs">
        <span className="text-text">{t('hud.hp')}</span>
        <span className="text-muted">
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
            <span className="text-muted">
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
      {(player.attack !== undefined || player.defense !== undefined) && (
        <div className="grid grid-cols-2 gap-2 text-xs pt-1.5 pb-1 border-t border-overlay/40">
          {player.attack !== undefined && (
            <div className="flex justify-between">
              <span className="text-muted">{t('hud.attack')}</span>
              <span className="text-text font-medium">{player.attack}</span>
            </div>
          )}
          {player.defense !== undefined && (
            <div className="flex justify-between">
              <span className="text-muted">{t('hud.defense')}</span>
              <span className="text-text font-medium">{player.defense}</span>
            </div>
          )}
        </div>
      )}
      {player.currency && (
        <div className="flex items-baseline justify-between text-xs pt-1.5 border-t border-overlay/40">
          <span className="text-muted">{player.currency.label}</span>
          <span className="text-gold font-semibold tabular-nums">{player.currency.amount}</span>
        </div>
      )}
      {player.stats.length > 0 && (
        <ul className="space-y-0.5 pt-1 border-t border-overlay/30">
          {player.stats.map(stat => (
            <li key={stat.id} className="flex justify-between text-xs">
              <span className="text-muted">{stat.id}</span>
              <span className="text-text">{stat.value}</span>
            </li>
          ))}
        </ul>
      )}
    </Section>
  )
}

export function LevelSection({ player }: { player: api.PlayerStatus }) {
  const { t } = useI18n()
  const levelTitle = player.level_label ?? t('hud.level')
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
    <Section title={levelTitle} defaultOpen>
      <div className="flex items-baseline justify-between text-xs">
        <span className="text-text font-medium">{levelText}</span>
        <span className="text-muted">{xpText}</span>
      </div>
      <div className="h-1.5 w-full rounded-full bg-overlay overflow-hidden">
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
    </Section>
  )
}

export function SkillsSection({ skills }: { skills?: api.PlayerSkillItem[] }) {
  const { t } = useI18n()
  if (!skills || skills.length === 0) return null

  return (
    <Section title={t('hud.skills')} defaultOpen>
      <ul className="space-y-2">
        {skills.map(skill => {
          const isMax = skill.level >= 10
          const spSpan = skill.sp_level_max - skill.sp_level_min
          const spProgress = isMax
            ? 100
            : spSpan > 0
              ? Math.min(100, Math.max(0, ((skill.sp - skill.sp_level_min) / spSpan) * 100))
              : 0
          return (
            <li
              key={skill.id}
              className="rounded-lg border border-subtle bg-surface/40 p-2 text-xs"
            >
              <div className="flex items-baseline justify-between">
                <span className="font-medium text-text">
                  {skill.label}
                  <span className="ml-1.5 text-[10px] font-mono text-pine">
                    {t('hud.lv', { n: skill.level })}
                  </span>
                </span>
                <span className="text-[10px] tabular-nums text-muted font-mono">
                  {isMax
                    ? t('hud.max')
                    : t('hud.spOfMax', { sp: skill.sp, max: skill.sp_level_max })}
                </span>
              </div>
              <div className="mt-1 h-1.5 w-full rounded-full bg-overlay overflow-hidden">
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
                <div className="mt-1 text-[10px] text-muted">{skill.scalar_summary}</div>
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
    <Section title={t('hud.party')} defaultOpen>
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
                <span className="text-[10px] tabular-nums text-muted">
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
                <ul className="space-y-0.5 pl-1">
                  {member.equipped_items.map((item, i) => (
                    <li key={i} className="text-text">
                      <span className="text-muted">{item.slot}:</span> {titleize(item.label)}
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
                <ul className="space-y-0.5 pl-1">
                  {member.inventory.map((item, i) => (
                    <li key={i} className="text-text flex items-center justify-between py-0.5">
                      <span>• {titleize(item.label)}</span>
                      {item.count > 1 ? (
                        <span className="text-text font-mono text-[10px] px-1.5 py-0.5 rounded bg-surface border border-subtle">
                          ×{item.count}
                        </span>
                      ) : null}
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
