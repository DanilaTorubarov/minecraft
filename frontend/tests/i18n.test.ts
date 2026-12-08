import { describe, it } from 'node:test'
import assert from 'node:assert/strict'
import {
  LOCALE_STORAGE_KEY,
  TRANSLATIONS,
  detectDefaultLocale,
  readLocale,
  translate,
  writeLocale,
} from '../src/lib/i18n.ts'

describe('i18n RU/EN helpers', () => {
  it('maintains 100% key parity between Russian and English dictionaries', () => {
    const enKeys = Object.keys(TRANSLATIONS.en).sort()
    const ruKeys = Object.keys(TRANSLATIONS.ru).sort()
    assert.deepEqual(ruKeys, enKeys)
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
