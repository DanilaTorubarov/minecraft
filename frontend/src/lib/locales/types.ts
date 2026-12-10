export type Locale = 'ru' | 'en'

export type LocaleDict = Record<Locale, Record<string, string>>

export type PluralForms = {
  one: string
  few?: string
  many?: string
  other: string
}
