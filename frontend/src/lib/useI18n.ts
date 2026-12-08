import { useCallback, useSyncExternalStore } from 'react'
import {
  getAppLocale,
  setAppLocale,
  subscribeLocale,
  translate,
  type Locale,
} from './i18n'

export function useI18n(): {
  locale: Locale
  setLocale: (next: Locale) => void
  t: (key: string, vars?: Record<string, string | number>) => string
} {
  const locale = useSyncExternalStore(subscribeLocale, getAppLocale, () => 'ru' as Locale)
  const t = useCallback(
    (key: string, vars?: Record<string, string | number>) => translate(locale, key, vars),
    [locale],
  )
  return { locale, setLocale: setAppLocale, t }
}
