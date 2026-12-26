import { useState } from 'react'

export default function Section({
  title,
  badge,
  defaultOpen = false,
  children,
}: {
  title: string
  badge?: React.ReactNode
  defaultOpen?: boolean
  children: React.ReactNode
}) {
  const [open, setOpen] = useState(defaultOpen)
  return (
    <div className="border-b border-subtle pb-1">
      <button
        type="button"
        onClick={() => setOpen(open => !open)}
        className="flex w-full items-center justify-between gap-2 py-2 text-left text-xs uppercase tracking-wider text-muted hover:text-text transition-colors cursor-pointer"
        aria-expanded={open}
      >
        <span className="truncate">{title}</span>
        <span className="flex items-center gap-2 shrink-0">
          {badge}
          <span className={`transition-transform duration-200 ${open ? 'rotate-90' : ''}`}>›</span>
        </span>
      </button>
      {open && <div className="pb-2 space-y-1.5">{children}</div>}
    </div>
  )
}
