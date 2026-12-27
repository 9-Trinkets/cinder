const MINOR_TITLE_WORDS = new Set([
  'a',
  'an',
  'and',
  'as',
  'at',
  'but',
  'by',
  'for',
  'from',
  'in',
  'nor',
  'of',
  'on',
  'or',
  'per',
  'the',
  'to',
  'via',
  'vs',
])

function normalizeApostropheSuffix(word: string): string {
  return word.replace(/(['’])(s|t|re|ve|ll|d|m)\b/gi, (_, apostrophe, suffix) => {
    return `${apostrophe}${suffix.toLowerCase()}`
  })
}

/** Formats an authored label as a title without over-capitalizing minor words. */
export function titleize(str: string): string {
  if (!str) return str
  let wordIndex = 0
  return str.replace(/_/g, ' ').replace(/[^\s\-/]+/g, word => {
    const normalized = normalizeApostropheSuffix(word)
    const lower = normalized.toLowerCase()
    const isMinor = wordIndex > 0 && MINOR_TITLE_WORDS.has(lower)
    wordIndex += 1
    if (isMinor) return lower
    return normalized.replace(/[A-Za-z0-9]/, first => first.toUpperCase())
  })
}
