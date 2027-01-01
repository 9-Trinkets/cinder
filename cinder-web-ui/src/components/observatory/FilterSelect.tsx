import type { ComponentProps } from 'react'

export default function FilterSelect({ className, wrapperClassName, ...props }: ComponentProps<'select'> & { wrapperClassName?: string }) {
  return (
    <span className={`relative block ${wrapperClassName ?? ''}`}>
      <select {...props} className={`block w-full appearance-none rounded border border-subtle bg-overlay
        py-2 pl-3 pr-9 text-text focus-visible:outline-foam forced-colors:appearance-auto ${className ?? ''}`} />
      <svg aria-hidden="true" viewBox="0 0 16 16" fill="none" stroke="currentColor" strokeWidth="1.5"
        className="pointer-events-none absolute right-3 top-1/2 size-4 -translate-y-1/2 text-muted forced-colors:hidden">
        <path d="m4 6 4 4 4-4" />
      </svg>
    </span>
  )
}
