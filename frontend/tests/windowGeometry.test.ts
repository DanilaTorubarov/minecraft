import assert from 'node:assert/strict'
import { test } from 'node:test'
import { fitWindow, initialWindow, resizeWindow } from '../src/lib/windowGeometry.ts'

test('dragging cannot lose the title bar or window outside the desktop', () => {
  const area = { width: 1440, height: 752 }
  assert.deepEqual(fitWindow({ x: -500, y: -800, width: 800, height: 500 }, area), { x: 12, y: 8, width: 800, height: 500 })
  assert.deepEqual(fitWindow({ x: 2000, y: 1000, width: 800, height: 500 }, area), { x: 628, y: 244, width: 800, height: 500 })
})
test('resizing respects usable minimums and shrinks to a smaller viewport', () => {
  assert.deepEqual(fitWindow({ x: 10, y: 10, width: 20, height: 20 }, { width: 1000, height: 700 }), { x: 12, y: 10, width: 520, height: 240 })
  const fitted = fitWindow({ x: 400, y: 300, width: 1100, height: 800 }, { width: 390, height: 500 })
  assert.equal(fitted.width, 366)
  assert.equal(fitted.height, 484)
  assert.equal(fitted.x, 12)
  assert.equal(fitted.y, 8)
})
test('initial windows reserve space for the menu and dock', () => {
  const area = { width: 1280, height: 620 }
  for (const kind of ['account', 'settings', 'stats', 'casino', 'leaderboards', 'profile', 'music'] as const) {
    const rect = initialWindow(area, kind)
    assert.ok(rect.x >= 12 && rect.y >= 8)
    assert.ok(rect.x + rect.width <= area.width - 12)
    assert.ok(rect.y + rect.height <= area.height - 8)
  }
})

test('each app window starts at its own place on the desktop', () => {
  const area = { width: 1280, height: 620 }
  const account = initialWindow(area, 'account')
  const settings = initialWindow(area, 'settings')
  const stats = initialWindow(area, 'stats')
  // Account is the wide centered work window, Settings the small right-hand one.
  assert.ok(account.width >= settings.width)
  assert.ok(settings.x > account.x)
  // Statistics sits between them in height and starts below Account's title bar.
  assert.ok(stats.height >= settings.height && stats.height <= account.height)
  assert.ok(stats.y > account.y)
})

test('resizing works from all four edges and corners while keeping opposite edges anchored', () => {
  const area = { width: 1440, height: 752 }
  const start = { x: 200, y: 120, width: 640, height: 360 }

  assert.deepEqual(resizeWindow(start, 'e', 80, 50, area), { x: 200, y: 120, width: 720, height: 360 })
  assert.deepEqual(resizeWindow(start, 's', 50, 90, area), { x: 200, y: 120, width: 640, height: 450 })
  assert.deepEqual(resizeWindow(start, 'w', -60, 0, area), { x: 140, y: 120, width: 700, height: 360 })
  assert.deepEqual(resizeWindow(start, 'n', 0, -40, area), { x: 200, y: 80, width: 640, height: 400 })
  assert.deepEqual(resizeWindow(start, 'nw', -50, -30, area), { x: 150, y: 90, width: 690, height: 390 })
  assert.deepEqual(resizeWindow(start, 'ne', 70, -20, area), { x: 200, y: 100, width: 710, height: 380 })
  assert.deepEqual(resizeWindow(start, 'sw', -40, 60, area), { x: 160, y: 120, width: 680, height: 420 })
  assert.deepEqual(resizeWindow(start, 'se', 40, 60, area), { x: 200, y: 120, width: 680, height: 420 })

  // Shrinking from west or north stops at minWidth/minHeight with opposite edge anchored.
  assert.deepEqual(resizeWindow(start, 'w', 400, 0, area, 520, 240), { x: 320, y: 120, width: 520, height: 360 })
  assert.deepEqual(resizeWindow(start, 'n', 0, 300, area, 520, 240), { x: 200, y: 240, width: 640, height: 240 })

  // Growing past desktop margins clamps cleanly without shifting anchored edge.
  assert.deepEqual(resizeWindow(start, 'w', -500, 0, area), { x: 12, y: 120, width: 828, height: 360 })
  assert.deepEqual(resizeWindow(start, 'n', 0, -500, area), { x: 200, y: 8, width: 640, height: 472 })
})
