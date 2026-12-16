import assert from 'node:assert/strict'
import { test } from 'node:test'
import {
  WALLPAPER_PRESETS,
  getWallpaperPreference,
  parseWallpaper,
  readWallpaper,
  resolveWallpaper,
  subscribeWallpaper,
  writeWallpaper,
} from '../src/lib/wallpaper.ts'
import { TRANSLATIONS } from '../src/lib/i18n.ts'

test('wallpaper defaults to auto and ignores unknown values', () => {
  assert.equal(parseWallpaper(null), 'auto')
  assert.equal(parseWallpaper('auto'), 'auto')
  assert.equal(parseWallpaper('unknown-preset'), 'auto')
  assert.equal(parseWallpaper('asadal-stock-15'), 'asadal-stock-15')
})

test('unavailable storage falls back safely to auto', () => {
  const original = globalThis.localStorage
  Object.defineProperty(globalThis, 'localStorage', {
    configurable: true,
    get() {
      throw new Error('storage blocked')
    },
  })
  try {
    assert.equal(readWallpaper(), 'auto')
    writeWallpaper('perfect-hue-1')
    assert.equal(getWallpaperPreference(), 'perfect-hue-1')
  } finally {
    writeWallpaper('auto')
    Object.defineProperty(globalThis, 'localStorage', {
      configurable: true,
      value: original,
    })
  }
})

test('auto resolves to default Light and Dark wallpapers, while explicit choices override theme', () => {
  assert.equal(resolveWallpaper('auto', false).id, 'asadal-stock-18')
  assert.equal(resolveWallpaper('auto', true).id, 'night-park')

  assert.equal(resolveWallpaper('asadal-stock-15', true).id, 'asadal-stock-15')
  assert.equal(resolveWallpaper('perfect-hue-3', false).id, 'perfect-hue-3')
  assert.equal(resolveWallpaper('perfect-hue-3', false).isNight, true)
  assert.equal(resolveWallpaper('asadal-stock-18', false).sceneOffset, true)
  assert.equal(resolveWallpaper('asadal-stock-2', false).sceneOffset, false)
})

test('wallpaper subscriptions notify listeners on change and unsubscribe cleanly', () => {
  let calls = 0
  const unsub = subscribeWallpaper(() => {
    calls += 1
  })
  writeWallpaper('asadal-stock-2')
  assert.equal(calls, 1)
  unsub()
  writeWallpaper('auto')
  assert.equal(calls, 1)
})

test('every wallpaper preset has RU and EN labels', () => {
  for (const preset of WALLPAPER_PRESETS) {
    assert.ok(TRANSLATIONS.en[preset.labelKey], `Missing EN key: ${preset.labelKey}`)
    assert.ok(TRANSLATIONS.ru[preset.labelKey], `Missing RU key: ${preset.labelKey}`)
  }
})
