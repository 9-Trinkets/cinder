import type { OpportunitySnapshot } from '../../api/inspector'
import { MetricStrip } from '../../components/observatory/Metrics'
import { useI18n } from '../../i18n'

export default function OpportunityView({ data }: { data: OpportunitySnapshot }) {
  const { locale, t } = useI18n()
  const number = new Intl.NumberFormat(locale)
  const turn = (value: number | null) => value === null ? '—' : t('admin.opportunityTurn', { turn: number.format(value) })
  const columns = ['opportunity', 'presented', 'selected', 'outcome'] as const
  function milestone(value: { code: string; turn: number } | null) {
    if (!value) return '—'
    const code = value.code
    return <>
      {code === 'completed' || code === 'studied_site' || code === 'accepted' || code === 'turned_in'
        || code === 'invited' || code === 'recruited'
        ? t(`admin.opportunityCode.${code}`) : code}
      <small className="block text-muted">{turn(value.turn)}</small>
    </>
  }

  return (
    <>
      <p className="mb-4 text-sm text-muted">{t('admin.opportunityDescription')}</p>
      <MetricStrip metrics={[
        { label: t('admin.opportunity.presented'), value: number.format(data.presented) },
        { label: t('admin.opportunity.selected'), value: number.format(data.selected) },
        { label: t('admin.opportunity.outcome'), value: number.format(data.resolved) },
      ]} />
      {!data.page.rows.length ? <p className="mt-4 text-muted">{t('admin.opportunityEmpty')}</p> : (
        <div className="mt-5 overflow-x-auto">
          <table className="w-full text-left text-sm [&_th]:px-3 [&_td]:px-3 [&_td]:py-3">
            <thead className="bg-overlay text-muted">
              <tr>{columns.map(column => <th key={column} scope="col" className="py-2">{t(`admin.opportunity.${column}`)}</th>)}</tr>
            </thead>
            <tbody className="divide-y divide-subtle">
              {data.page.rows.map(row => (
                <tr key={JSON.stringify([row.source, row.id])}>
                  <th scope="row" className="font-medium">
                    {row.label}
                    <small className="block font-mono text-muted">{row.source} / {row.category}</small>
                  </th>
                  <td className="whitespace-nowrap">{turn(row.presented_turn)}</td>
                  <td className="whitespace-nowrap">{milestone(row.selection)}</td>
                  <td className="whitespace-nowrap">{milestone(row.outcome)}</td>
                </tr>
              ))}
            </tbody>
          </table>
        </div>
      )}
    </>
  )
}
