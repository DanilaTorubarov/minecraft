import { describe, it } from 'node:test'
import assert from 'node:assert/strict'
import {
  LOCALE_STORAGE_KEY,
  TRANSLATIONS,
  detectDefaultLocale,
  formatDateTime,
  formatNumber,
  plural,
  readLocale,
  translate,
  writeLocale,
} from '../src/lib/i18n.ts'

function extractPlaceholders(value: string): string[] {
  const matches = value.match(/\{[a-zA-Z0-9_]+\}/g) ?? []
  return [...new Set(matches)].sort()
}

describe('i18n RU/EN helpers', () => {
  it('maintains 100% key parity, non-empty strings, and matching placeholders between RU and EN', () => {
    const enKeys = Object.keys(TRANSLATIONS.en).sort()
    const ruKeys = Object.keys(TRANSLATIONS.ru).sort()
    assert.deepEqual(ruKeys, enKeys)

    for (const key of enKeys) {
      const enVal = TRANSLATIONS.en[key]
      const ruVal = TRANSLATIONS.ru[key]
      assert.ok(enVal.trim().length > 0, `Empty EN translation for ${key}`)
      assert.ok(ruVal.trim().length > 0, `Empty RU translation for ${key}`)
      assert.deepEqual(
        extractPlaceholders(ruVal),
        extractPlaceholders(enVal),
        `Placeholder mismatch for ${key}`,
      )
    }
  })

  it('interpolates template variables cleanly and falls back safely', () => {
    assert.equal(
      translate('ru', 'guide.progress', { done: 2, total: 5, percent: 40 }),
      'Выполнено: 2 / 5 (40%)',
    )
    assert.equal(
      translate('en', 'guide.progress', { done: 2, total: 5, percent: 40 }),
      '2 / 5 completed (40%)',
    )
    assert.equal(translate('ru', 'missing.key.example'), 'missing.key.example')
  })

  it('handles Russian and English plural forms properly', () => {
    const coinRu = { one: 'монета', few: 'монеты', many: 'монет', other: 'монет' }
    assert.equal(plural('ru', 1, coinRu), 'монета')
    assert.equal(plural('ru', 2, coinRu), 'монеты')
    assert.equal(plural('ru', 5, coinRu), 'монет')
    assert.equal(plural('ru', 11, coinRu), 'монет')
    assert.equal(plural('ru', 21, coinRu), 'монета')
    assert.equal(plural('ru', 24, coinRu), 'монеты')
    assert.equal(plural('ru', 112, coinRu), 'монет')

    const coinEn = { one: 'coin', other: 'coins' }
    assert.equal(plural('en', 1, coinEn), 'coin')
    assert.equal(plural('en', 2, coinEn), 'coins')
    assert.equal(plural('en', 0, coinEn), 'coins')
  })

  it('formats numbers and dates according to locale', () => {
    assert.equal(formatNumber('en', 12345), '12,345')
    assert.ok(formatNumber('ru', 12345).replace(/\u00a0/g, ' ') === '12 345')
    assert.ok(formatDateTime('ru', '2026-10-15T12:00:00Z').length > 0)
    assert.equal(formatDateTime('ru', 'not-a-date'), 'not-a-date')
  })

  it('persists locale and falls back gracefully on invalid or blocked storage', () => {
    const map = new Map<string, string>()
    const store = {
      getItem: (k: string) => map.get(k) ?? null,
      setItem: (k: string, v: string) => { map.set(k, v) },
    }
    writeLocale('en', store)
    assert.equal(map.get(LOCALE_STORAGE_KEY), 'en')
    assert.equal(readLocale(store, 'ru-RU'), 'en')

    assert.equal(detectDefaultLocale('ru-RU'), 'ru')
    assert.equal(detectDefaultLocale('en-US'), 'en')
    assert.equal(detectDefaultLocale(undefined), 'ru')

    const broken = {
      getItem: () => { throw new Error('blocked') },
      setItem: () => { throw new Error('blocked') },
    }
    assert.doesNotThrow(() => writeLocale('ru', broken))
    assert.equal(readLocale(broken, 'ru-RU'), 'ru')
  })
})
