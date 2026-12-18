import assert from 'node:assert/strict'
import { test } from 'node:test'
import {
  DESKTOP_STATE_STORAGE_KEY,
  clearWindowLayout,
  readDesktopState,
  readOpenWindows,
  readWindowLayout,
  writeOpenWindows,
  writeWindowLayout,
} from '../src/lib/desktopState.ts'

function memoryStorage(initial: Record<string, string> = {}) {
  const data = new Map<string, string>(Object.entries(initial))
  return {
    getItem(key: string) {
      return data.get(key) ?? null
    },
    setItem(key: string, value: string) {
      data.set(key, value)
    },
  }
}

test('openWindows restores saved stack order, deduplicates, and preserves empty state', () => {
  const storage = memoryStorage()
  assert.deepEqual(readOpenWindows(['account'], storage), ['account'])

  writeOpenWindows(['account', 'chat', 'market', 'chat'], storage)
  assert.deepEqual(readOpenWindows(['account'], storage), ['account', 'chat', 'market'])

  writeOpenWindows([], storage)
  assert.deepEqual(readOpenWindows(['account'], storage), [])
})

test('window layouts save, restore, and clear per window kind without clobbering openWindows', () => {
  const storage = memoryStorage()
  writeOpenWindows(['account', 'map'], storage)
  writeWindowLayout('map', {
    rect: { x: 40, y: 24, width: 720, height: 500 },
    maximized: true,
  }, storage)

  assert.deepEqual(readOpenWindows(['account'], storage), ['account', 'map'])
  assert.deepEqual(readWindowLayout('map', storage), {
    rect: { x: 40, y: 24, width: 720, height: 500 },
    maximized: true,
  })
  assert.equal(readWindowLayout('chat', storage), null)

  clearWindowLayout('map', storage)
  assert.equal(readWindowLayout('map', storage), null)
  assert.deepEqual(readOpenWindows(['account'], storage), ['account', 'map'])
})

test('malformed JSON, unknown window IDs, invalid rects, and throwing storage degrade safely', () => {
  const brokenJson = memoryStorage({ [DESKTOP_STATE_STORAGE_KEY]: '{not-valid-json' })
  assert.deepEqual(readDesktopState(brokenJson), { windows: {} })
  assert.deepEqual(readOpenWindows(['account'], brokenJson), ['account'])

  const dirty = memoryStorage({
    [DESKTOP_STATE_STORAGE_KEY]: JSON.stringify({
      openWindows: ['settings', 'nonexistent', 42, 'chat', 'settings'],
      windows: {
        settings: { rect: { x: 10, y: 20, width: -100, height: 300 }, maximized: false },
        chat: { rect: { x: 15, y: 25, width: 640, height: 480 }, maximized: 'yes' },
        stats: { rect: { x: 20, y: 30, width: 700, height: 500 }, maximized: false },
      },
    }),
  })
  assert.deepEqual(readOpenWindows(['account'], dirty), ['settings', 'chat'])
  assert.equal(readWindowLayout('settings', dirty), null)
  assert.equal(readWindowLayout('chat', dirty), null)
  assert.deepEqual(readWindowLayout('stats', dirty), {
    rect: { x: 20, y: 30, width: 700, height: 500 },
    maximized: false,
  })

  const throwingStorage = {
    getItem() {
      throw new Error('blocked')
    },
    setItem() {
      throw new Error('quota')
    },
  }
  assert.deepEqual(readOpenWindows(['account'], throwingStorage), ['account'])
  assert.doesNotThrow(() => writeOpenWindows(['chat'], throwingStorage))
  assert.doesNotThrow(() => writeWindowLayout('chat', { rect: { x: 0, y: 0, width: 500, height: 400 }, maximized: false }, throwingStorage))
  assert.doesNotThrow(() => clearWindowLayout('chat', throwingStorage))
})
