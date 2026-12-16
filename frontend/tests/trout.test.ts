import assert from 'node:assert/strict'
import { test } from 'node:test'
import { TRANSLATIONS } from '../src/lib/i18n.ts'
import {
  TROUT_ACHIEVEMENTS,
  advanceSecretTrigger,
  evaluateTroutAchievements,
  isFastCombo,
  nextClickMilestone,
} from '../src/lib/trout.ts'

test('trout achievements unlock across powers of 10 up to 10M, fast combo, and golden proc', () => {
  const step1 = evaluateTroutAchievements(1, 0, false, [])
  assert.deepEqual(step1.newlyUnlocked, ['clicks_1'])
  assert.deepEqual(step1.achievements, ['clicks_1'])

  const step2 = evaluateTroutAchievements(1_234, 1, true, step1.achievements)
  assert.deepEqual(step2.newlyUnlocked, [
    'clicks_10',
    'clicks_100',
    'clicks_1000',
    'fast_combo',
    'golden_trout',
  ])

  const step3 = evaluateTroutAchievements(10_000_000, 1, false, step2.achievements)
  assert.deepEqual(step3.newlyUnlocked, [
    'clicks_10000',
    'clicks_100000',
    'clicks_1000000',
    'clicks_10000000',
  ])
  assert.equal(step3.achievements.length, 10)
})

test('isFastCombo detects 15 clicks inside 3 seconds', () => {
  const base = 10_000
  const fourteen = Array.from({ length: 14 }, (_, i) => base + i * 100)
  assert.equal(isFastCombo(fourteen, base + 2000), false)

  const fifteen = Array.from({ length: 15 }, (_, i) => base + i * 100)
  assert.equal(isFastCombo(fifteen, base + 2000), true)

  // Stale clicks outside 3s window do not count
  assert.equal(isFastCombo(fifteen, base + 5000), false)
})

test('nextClickMilestone tracks powers of 10 cleanly', () => {
  assert.equal(nextClickMilestone(0), 1)
  assert.equal(nextClickMilestone(1), 10)
  assert.equal(nextClickMilestone(999), 1000)
  assert.equal(nextClickMilestone(10_000_000), null)
})

test('secret trigger fires on 5 rapid clicks and resets', () => {
  let state: number[] = []
  for (let i = 0; i < 4; i += 1) {
    const res = advanceSecretTrigger(state, 1000 + i * 200)
    assert.equal(res.triggered, false)
    state = res.nextTimestamps
  }
  const fifth = advanceSecretTrigger(state, 1800)
  assert.equal(fifth.triggered, true)
  assert.deepEqual(fifth.nextTimestamps, [])

  // Slow clicks expire after window
  const expired = advanceSecretTrigger([100, 200, 300, 400], 5000)
  assert.equal(expired.triggered, false)
  assert.deepEqual(expired.nextTimestamps, [5000])
})

test('every trout achievement has RU and EN translations', () => {
  for (const item of TROUT_ACHIEVEMENTS) {
    assert.ok(TRANSLATIONS.en[`trout.ach.${item.id}.title`])
    assert.ok(TRANSLATIONS.en[`trout.ach.${item.id}.desc`])
    assert.ok(TRANSLATIONS.ru[`trout.ach.${item.id}.title`])
    assert.ok(TRANSLATIONS.ru[`trout.ach.${item.id}.desc`])
  }
})
