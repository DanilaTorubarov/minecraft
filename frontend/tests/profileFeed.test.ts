import { describe, it } from 'node:test'
import assert from 'node:assert/strict'
import {
  badgeProgressPercent,
  countUnlockedBadges,
  formatContractProgressPercent,
} from '../src/lib/profileFeed.ts'

describe('profile feed helpers', () => {
  it('clamps badge and contract progress percentages safely between 0 and 100', () => {
    assert.equal(badgeProgressPercent(-5, 100), 0)
    assert.equal(badgeProgressPercent(0, 100), 0)
    assert.equal(badgeProgressPercent(50, 0), 0)
    assert.equal(badgeProgressPercent(75, 200), 37)
    assert.equal(badgeProgressPercent(400, 200), 100)
    assert.equal(formatContractProgressPercent(100, 200), 50)
  })

  it('counts unlocked badges accurately', () => {
    assert.equal(countUnlockedBadges([]), 0)
    assert.equal(
      countUnlockedBadges([
        { unlocked: true },
        { unlocked: false },
        { unlocked: true },
      ]),
      2,
    )
  })
})
