import assert from 'node:assert/strict'
import { test } from 'node:test'
import {
  formatCoordinates,
  mapTargetUrl,
  mapUrl,
  normalizeBlueMapId,
  spawnView,
} from '../src/lib/mapViews.ts'

function fields(url: string): string[] {
  return url.slice('/map/?v=2#'.length).split(':')
}

test('the 2D map asks BlueMap for an orthographic top-down camera', () => {
  const url = mapUrl('2d', 'perspective')
  const parts = fields(url)
  assert.equal(parts.length, 10)
  assert.equal(parts[0], 'world')
  assert.equal(parts[8], '1', 'orthographic projection')
  assert.equal(parts[6], '0', 'no camera angle')
  assert.equal(parts[7], '0', 'no tilt')
  assert.equal(parts[9], 'flat')
  assert.equal(mapUrl('2d', 'free'), url, 'the 2D view ignores the 3D camera preset')
})

test('each 3D camera keeps its own perspective address', () => {
  const perspective = fields(mapUrl('3d', 'perspective'))
  assert.equal(perspective[8], '0', 'perspective projection')
  assert.equal(perspective[9], 'perspective')

  const free = fields(mapUrl('3d', 'free'))
  assert.equal(free[8], '0', 'perspective projection')
  assert.equal(free[9], 'free')
})

test('centering keeps the 2D map orthographic and the 3D map perspective', () => {
  assert.deepEqual(spawnView('2d'), { distance: 1200, angle: 0, tilt: 0, ortho: 1 })
  assert.deepEqual(spawnView('3d'), { distance: 450, angle: 0.45, tilt: 0, ortho: 0 })
})

test('normalizeBlueMapId validates safe world names and falls back to world', () => {
  assert.equal(normalizeBlueMapId('world_nether'), 'world_nether')
  assert.equal(normalizeBlueMapId('  world '), 'world')
  assert.equal(normalizeBlueMapId(null), 'world')
  assert.equal(normalizeBlueMapId('../bad'), 'world')
})

test('mapTargetUrl focuses BlueMap coordinates in both 2D and 3D', () => {
  assert.equal(
    mapTargetUrl({ world: 'world', x: 124.7, y: 64.2, z: -310.4 }, '3d', 'perspective'),
    '/map/?v=2#world:125:64:-310:220:0:0.45:0:0:perspective',
  )
  assert.equal(
    mapTargetUrl({ world: null, x: -42, z: 88 }, '2d', 'free'),
    '/map/?v=2#world:-42:70:88:360:0:0:0:1:flat',
  )
})

test('formatCoordinates outputs rounded integer coordinates', () => {
  assert.equal(formatCoordinates(12.4, 64.6, -99.8), '12 65 -100')
})
