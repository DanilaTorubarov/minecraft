import assert from 'node:assert/strict'
import test from 'node:test'
import { playerHeadSrc, playerSkinSrc } from '../src/lib/playerSkin.ts'

test('playerHeadSrc uses official Steve fallback when no texture hash is reported or image fails', () => {
  assert.equal(playerHeadSrc(null, null, '/assets/steve-head.png'), '/assets/steve-head.png')
  assert.equal(playerHeadSrc(undefined, null, '/assets/steve-head.png'), '/assets/steve-head.png')
  assert.equal(playerHeadSrc('   ', null, '/assets/steve-head.png'), '/assets/steve-head.png')
  assert.equal(playerHeadSrc('abc123', 'abc123', '/assets/steve-head.png'), '/assets/steve-head.png')
})

test('playerHeadSrc uses MCHeads avatar when server texture hash is present and healthy', () => {
  assert.equal(playerHeadSrc('deadbeef', null, '/assets/steve-head.png'), 'https://mc-heads.net/avatar/deadbeef/64')
  assert.equal(playerHeadSrc('  deadbeef  ', 'other', '/assets/steve-head.png'), 'https://mc-heads.net/avatar/deadbeef/64')
})

test('playerSkinSrc uses official Steve skin fallback when no texture hash is reported', () => {
  assert.equal(playerSkinSrc(null, '/assets/steve.png'), '/assets/steve.png')
  assert.equal(playerSkinSrc(undefined, '/assets/steve.png'), '/assets/steve.png')
  assert.equal(playerSkinSrc('', '/assets/steve.png'), '/assets/steve.png')
  assert.equal(playerSkinSrc('deadbeef', '/assets/steve.png'), 'https://textures.minecraft.net/texture/deadbeef')
})
