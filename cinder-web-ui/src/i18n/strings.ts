import { en, type MessageKey } from './locales/en'
import { zhTW } from './locales/zh-TW'

export { en, zhTW, type MessageKey }

export const DEFAULT_UI_LOCALE = 'en'

export const LOCALES: Record<string, Record<MessageKey, string>> = {
  en,
  'zh-TW': zhTW,
}

/** Human-readable names for locales the web UI itself can render. */
export const LOCALE_LABELS: Record<string, string> = {
  en: 'English',
  'zh-TW': '繁體中文',
}

export const DEFAULT_LOCALE_OPTIONS: { code: string; label: string }[] = Object.entries(
  LOCALE_LABELS,
).map(([code, label]) => ({ code, label }))

/** Falls back to the default locale when the UI has no strings for `code`. */
export function resolveLocale(code: string | null | undefined): string {
  if (code && LOCALES[code]) return code
  return DEFAULT_UI_LOCALE
}

/**
 * Extracts a supported locale from the leading path segment of a URL, e.g.
 * `/zh-TW/login` -> `'zh-TW'` or `/en/` -> `'en'`. Returns null if the path has
 * no supported locale prefix.
 */
export function localeFromPath(pathname: string): string | null {
  const segment = pathname.split('/').filter(Boolean)[0]
  if (!segment) return null
  const lower = segment.toLowerCase()
  if (lower === 'zh-tw' || lower === 'zh_tw') return 'zh-TW'
  if (lower === 'en') return 'en'
  return null
}
