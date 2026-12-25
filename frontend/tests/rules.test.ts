import assert from 'node:assert/strict'
import { test } from 'node:test'
import { TRANSLATIONS, translate } from '../src/lib/i18n.ts'
import { UNKNOWN, crystalHours, fullTank, ruleVars, zoneBlocks, zoneChunks } from '../src/lib/rules.ts'
import { rules } from './rulesFixture.ts'

test('zones and crystals follow the server rules', () => {
  assert.equal(zoneChunks(rules, 1, 1), '1×1')
  assert.equal(zoneChunks(rules, 2, 4), '16×16')
  assert.equal(zoneChunks(rules, 3, 4), '30×30')
  assert.equal(zoneBlocks(rules, 1, 4), '96×96')
  assert.equal(crystalHours(rules, 4), 6)
})

test('a full tank is counted in crystals and days', () => {
  assert.deepEqual([1, 2, 3, 4].map((tier) => fullTank(rules, tier)?.crystals), [36, 24, 18, 12])
  assert.equal(fullTank(rules, 1)?.days, 3)
  assert.equal(fullTank(null, 1), null)
})

test('nothing is guessed before the rules arrive', () => {
  assert.ok(Object.values(ruleVars(null, 'en')).every((value) => value === UNKNOWN))
  assert.equal(crystalHours(null, 1), UNKNOWN)
})

test('every guide text gets its numbers in both languages', () => {
  for (const locale of ['ru', 'en'] as const) {
    const vars = ruleVars(rules, locale)
    for (const key of Object.keys(TRANSLATIONS[locale]).filter((name) => /^guide\.(cmd|step|topic)\./.test(name))) {
      assert.doesNotMatch(translate(locale, key, vars), /\{\w+\}/, key)
    }
  }
  assert.match(translate('en', 'guide.cmd.ps_buy', ruleVars(rules, 'en')), /400.*12,000.*30,000/)
})
