export default function Section({
  title,
  meta,
  children,
}: {
  title: string
  meta?: React.ReactNode
  children: React.ReactNode
}) {
  return (
    <section className="space-y-3">
      <div className="flex items-baseline justify-between gap-3 pb-1.5 border-b border-subtle/60">
        <h3 className="text-[11px] font-mono uppercase tracking-[0.14em] text-muted truncate">
          {title}
        </h3>
        {meta ? <span className="shrink-0">{meta}</span> : null}
      </div>
      <div>{children}</div>
    </section>
  )
}
