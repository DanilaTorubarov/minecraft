import { core } from './locales/core.ts'
import { account } from './locales/account.ts'
import { social } from './locales/social.ts'
import { economy } from './locales/economy.ts'
import { guide } from './locales/guide.ts'
import { minigames } from './locales/minigames.ts'
import { admin } from './locales/admin.ts'
import type { Locale, LocaleDict, PluralForms } from './locales/types.ts'

export type { Locale, LocaleDict, PluralForms }

export const LOCALE_STORAGE_KEY = 'oasis.locale.v1'

function mergeDicts(...dicts: LocaleDict[]): Record<Locale, Record<string, string>> {
  const en: Record<string, string> = {}
  const ru: Record<string, string> = {}
  for (const dict of dicts) {
    Object.assign(en, dict.en)
    Object.assign(ru, dict.ru)
  }
  return { en, ru }
}

export const TRANSLATIONS: Record<Locale, Record<string, string>> = mergeDicts(
  core,
  account,
  social,
  economy,
  guide,
  minigames,
  admin,
)

export function parseLocale(raw: unknown): Locale | null {
  if (raw === 'ru' || raw === 'en') return raw
  return null
}

export function detectDefaultLocale(navLang?: string): Locale {
  if (navLang && navLang.toLowerCase().startsWith('en')) {
    return 'en'
  }
  return 'ru'
}

export function readLocale(
  storage?: Pick<Storage, 'getItem'> | null,
  navLang?: string,
): Locale {
  try {
    const store = storage ?? (typeof globalThis.localStorage !== 'undefined' ? globalThis.localStorage : null)
    if (store) {
      const saved = parseLocale(store.getItem(LOCALE_STORAGE_KEY))
      if (saved) return saved
    }
  } catch {
    // ignore storage errors
  }
  const detected = navLang ?? (typeof globalThis.navigator !== 'undefined' ? globalThis.navigator.language : undefined)
  return detectDefaultLocale(detected)
}

export function writeLocale(locale: Locale, storage?: Pick<Storage, 'setItem'> | null): void {
  try {
    const store = storage ?? (typeof globalThis.localStorage !== 'undefined' ? globalThis.localStorage : null)
    if (!store) return
    store.setItem(LOCALE_STORAGE_KEY, locale)
  } catch {
    // ignore storage errors
  }
}

export function translate(
  locale: Locale,
  key: string,
  vars?: Record<string, string | number>,
): string {
  const raw = TRANSLATIONS[locale]?.[key] ?? TRANSLATIONS.en[key] ?? key
  if (!vars) return raw
  return raw.replace(/\{([a-zA-Z0-9_]+)\}/g, (_, name: string) =>
    name in vars ? String(vars[name]) : `{${name}}`,
  )
}

export function plural(locale: Locale, n: number, forms: PluralForms): string {
  const abs = Math.abs(n)
  if (locale === 'en') {
    return abs === 1 ? forms.one : forms.other
  }
  if (!Number.isInteger(abs)) {
    return forms.few ?? forms.other
  }
  const mod100 = abs % 100
  const mod10 = abs % 10
  if (mod100 >= 11 && mod100 <= 14) {
    return forms.many ?? forms.other
  }
  if (mod10 === 1) {
    return forms.one
  }
  if (mod10 >= 2 && mod10 <= 4) {
    return forms.few ?? forms.other
  }
  return forms.many ?? forms.other
}

export function intlLocale(locale: Locale): string {
  return locale === 'en' ? 'en-US' : 'ru-RU'
}

export function formatNumber(
  locale: Locale,
  n: number,
  options?: Intl.NumberFormatOptions,
): string {
  return n.toLocaleString(intlLocale(locale), options)
}

export function formatDateTime(
  locale: Locale,
  value: string | number | Date,
  options?: Intl.DateTimeFormatOptions,
): string {
  const date = value instanceof Date ? value : new Date(value)
  if (Number.isNaN(date.getTime())) {
    return typeof value === 'string' ? value : ''
  }
  return date.toLocaleString(intlLocale(locale), options)
}

let currentLocale: Locale = readLocale()
const listeners = new Set<() => void>()
let storageBound = false

function ensureStorageListener() {
  if (storageBound || typeof window === 'undefined') return
  storageBound = true
  window.addEventListener('storage', (event) => {
    if (event.key === LOCALE_STORAGE_KEY || event.key === null) {
      const next = readLocale()
      if (next !== currentLocale) {
        currentLocale = next
        if (typeof document !== 'undefined') {
          document.documentElement.lang = next
        }
        for (const fn of listeners) fn()
      }
    }
  })
}

export function getAppLocale(): Locale {
  return currentLocale
}

export function setAppLocale(next: Locale): void {
  currentLocale = next
  writeLocale(next)
  if (typeof document !== 'undefined') {
    document.documentElement.lang = next
  }
  for (const fn of listeners) fn()
}

export function subscribeLocale(listener: () => void): () => void {
  ensureStorageListener()
  listeners.add(listener)
  return () => {
    listeners.delete(listener)
  }
}
