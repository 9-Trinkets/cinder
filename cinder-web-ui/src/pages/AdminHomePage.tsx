import { useEffect, useState } from 'react'
import { Link } from 'react-router-dom'
import { getMe } from '../api'
import { useAuth } from '../auth'
import Button from '../components/Button'
import Skeleton from '../components/Skeleton'
import { useI18n } from '../i18n'

type Access = 'loading' | 'allowed' | 'denied' | 'error'

export default function AdminHomePage() {
  const { token } = useAuth()
  return token ? <ObservatoryHome key={token} token={token} /> : null
}

function ObservatoryHome({ token }: { token: string }) {
  const { t } = useI18n()
  const [access, setAccess] = useState<Access>('loading')
  const [attempt, setAttempt] = useState(0)

  useEffect(() => {
    const request = new AbortController()
    getMe(token, request.signal)
      .then(profile => {
        if (!request.signal.aborted) setAccess(profile.is_admin ? 'allowed' : 'denied')
      })
      .catch(() => {
        if (!request.signal.aborted) setAccess('error')
      })
    return () => request.abort()
  }, [token, attempt])

  return (
    <main className="min-h-screen bg-surface text-text font-prose">
      <div className="max-w-5xl mx-auto px-4 sm:px-8 py-8 sm:py-12">
        <header className="mb-7 pb-6 border-b border-foam/40">
          <h1 className="text-3xl sm:text-4xl font-bold">{t('admin.observatory')}</h1>
        </header>
        {access === 'loading' && (
          <div role="status" aria-label={t('admin.checkingAccess')}><Skeleton lines={2} /></div>
        )}
        {access === 'denied' && <p role="alert">{t('admin.denied')}</p>}
        {access === 'error' && (
          <div role="alert" className="border-l-2 border-love pl-4">
            <p>{t('admin.homeError')}</p>
            <Button className="mt-3" onClick={() => { setAccess('loading'); setAttempt(value => value + 1) }}>
              {t('admin.retry')}
            </Button>
          </div>
        )}
        {access === 'allowed' && (
          <nav aria-label={t('admin.sections')} className="max-w-2xl">
            <Link to="/admin/users" className="group grid grid-cols-[1fr_auto] items-center gap-4
              border-y border-subtle px-3 py-5 hover:bg-overlay/50 focus-visible:outline-foam">
              <div>
                <span className="text-xl font-semibold text-foam">{t('admin.users')}</span>
                <p className="mt-1 text-sm text-muted">{t('admin.usersEntry')}</p>
              </div>
              <span aria-hidden="true" className="text-foam text-xl motion-safe:transition-transform motion-safe:group-hover:translate-x-1">
                &rarr;
              </span>
            </Link>
            <Link to="/admin/generation" className="group grid grid-cols-[1fr_auto] items-center gap-4
              border-b border-subtle px-3 py-5 hover:bg-overlay/50 focus-visible:outline-foam">
              <div>
                <span className="text-xl font-semibold text-foam">{t('generation.title')}</span>
                <p className="mt-1 text-sm text-muted">{t('generation.description')}</p>
              </div>
              <span aria-hidden="true" className="text-foam text-xl motion-safe:transition-transform motion-safe:group-hover:translate-x-1">
                &rarr;
              </span>
            </Link>
            <Link to="/admin/choices" className="group grid grid-cols-[1fr_auto] items-center gap-4
              border-b border-subtle px-3 py-5 hover:bg-overlay/50 focus-visible:outline-foam">
              <div>
                <span className="text-xl font-semibold text-foam">{t('choices.title')}</span>
                <p className="mt-1 text-sm text-muted">{t('choices.description')}</p>
              </div>
              <span aria-hidden="true" className="text-foam text-xl motion-safe:transition-transform motion-safe:group-hover:translate-x-1">
                &rarr;
              </span>
            </Link>
          </nav>
        )}
      </div>
    </main>
  )
}
