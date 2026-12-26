import { useEffect, useRef, type ReactNode } from 'react'
import { useI18n } from '../i18n'

export default function Modal({
  title,
  onClose,
  size = 'default',
  children,
}: {
  title: string
  onClose: () => void
  size?: 'default' | 'wide'
  children: ReactNode
}) {
  const { t } = useI18n()
  const dialogRef = useRef<HTMLDivElement>(null)

  useEffect(() => {
    function handleKeyDown(e: KeyboardEvent) {
      if (e.key === 'Escape') onClose()
    }
    document.addEventListener('keydown', handleKeyDown)
    return () => document.removeEventListener('keydown', handleKeyDown)
  }, [onClose])

  useEffect(() => {
    dialogRef.current?.focus()
  }, [])

  const widthClass = size === 'wide' ? 'max-w-3xl' : 'max-w-2xl'

  return (
    <div
      className="fixed inset-0 z-50 flex items-end justify-center bg-black/60 sm:items-center"
      onClick={onClose}
      role="presentation"
    >
      <div
        ref={dialogRef}
        role="dialog"
        aria-modal="true"
        aria-label={title}
        tabIndex={-1}
        className={`bg-surface border border-subtle shadow-xl w-full ${widthClass} max-h-[88dvh] min-h-0 flex flex-col rounded-t-2xl sm:rounded-2xl sm:mx-4 outline-none`}
        onClick={e => e.stopPropagation()}
      >
        <div className="mx-auto mt-2.5 h-1 w-10 rounded-full bg-highlight-med sm:hidden" />
        <div className="flex items-center justify-between px-4 py-3 border-b border-subtle shrink-0 sm:px-6">
          <h2 className="text-base font-bold font-prose text-text tracking-tight">{title}</h2>
          <button
            onClick={onClose}
            aria-label={t('hud.close')}
            className="text-muted hover:text-text text-xl leading-none transition duration-200 active:scale-95 cursor-pointer"
          >
            &times;
          </button>
        </div>
        <div className="overflow-y-auto px-4 py-4 pb-[max(1.25rem,env(safe-area-inset-bottom))] text-sm text-text space-y-3 sm:px-6 sm:py-5">
          {children}
        </div>
      </div>
    </div>
  )
}
