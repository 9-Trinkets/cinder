import { useState, useMemo } from 'react'
import { useNavigate, useLocation } from 'react-router-dom'
import Button from './Button'
import Modal from './Modal'
import { useI18n } from '../i18n'
import { LOCALE_LABELS, localeFromPath } from '../i18n'

/**
 * Account-level display-language picker. Offers the union of locales shipped by
 * any pack (from the account profile) and persists the choice to the account.
 */
export default function LanguagePicker() {
  const { locale, setLocale, localeOptions, t } = useI18n()
  const [open, setOpen] = useState(false)
  const [busy, setBusy] = useState(false)
  const navigate = useNavigate()
  const location = useLocation()

  const currentLabel = LOCALE_LABELS[locale] ?? locale
  const options = useMemo(() => {
    if (localeOptions.length === 0) {
      return Object.entries(LOCALE_LABELS).map(([code, label]) => ({ code, label }))
    }
    const merged = [...localeOptions]
    for (const [code, label] of Object.entries(LOCALE_LABELS)) {
      if (!merged.some(o => o.code === code)) {
        merged.push({ code, label })
      }
    }
    return merged
  }, [localeOptions])

  async function choose(code: string) {
    if (code === locale || busy) {
      setOpen(false)
      return
    }
    setBusy(true)
    try {
      await setLocale(code)
      const path = location.pathname
      const currentUrlLocale = localeFromPath(path)
      if (currentUrlLocale) {
        const newPath = path.replace(/^\/[^/]+/, `/${code}`)
        navigate(newPath + location.search + location.hash, { replace: true })
      } else if (path === '/login' || path === '/') {
        navigate(`/${code}/login` + location.search + location.hash, { replace: true })
      }
    } finally {
      setBusy(false)
      setOpen(false)
    }
  }

  return (
    <>
      <Button
        variant="ghost"
        size="sm"
        onClick={() => setOpen(true)}
        className="font-mono text-xs uppercase tracking-wider text-muted hover:text-text cursor-pointer"
        title={t('common.displayLanguage')}
      >
        {t('common.language')}: {currentLabel}
      </Button>

      {open && (
        <Modal title={t('common.displayLanguage')} onClose={() => setOpen(false)}>
          <div className="divide-y divide-subtle/40 border-t border-b border-subtle/40">
            {options.map(option => (
              <button
                key={option.code}
                type="button"
                onClick={() => void choose(option.code)}
                disabled={busy && option.code !== locale}
                className={`w-full py-3 px-1 flex items-center justify-between text-left transition-colors cursor-pointer ${
                  option.code === locale
                    ? 'text-foam font-semibold'
                    : 'text-text hover:text-foam'
                }`}
              >
                <span className="text-sm">{option.label}</span>
                {option.code === locale && (
                  <span className="text-xs font-mono uppercase tracking-wider text-foam bg-pine/15 px-2 py-0.5 rounded border border-pine/30">
                    {t('common.current')}
                  </span>
                )}
              </button>
            ))}
          </div>
        </Modal>
      )}
    </>
  )
}
