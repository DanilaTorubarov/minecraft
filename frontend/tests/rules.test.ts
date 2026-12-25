import assert from 'node:assert/strict'
import { readFileSync } from 'node:fs'
import { test } from 'node:test'
import { TRANSLATIONS, translate } from '../src/lib/i18n.ts'
import { UNKNOWN, crystalHours, fillVars, ruleVars, zoneBlocks, zoneChunks } from '../src/lib/rules.ts'
import { rules } from './rulesFixture.ts'

test('zones and crystals follow the server rules', () => {
  assert.equal(zoneChunks(rules, 1, 1), '1×1')
  assert.equal(zoneChunks(rules, 2, 4), '16×16')
  assert.equal(zoneChunks(rules, 3, 4), '30×30')
  assert.equal(zoneBlocks(rules, 1, 4), '96×96')
  assert.equal(crystalHours(rules, 4), 6)
})

test('nothing is guessed before the rules arrive', () => {
  assert.ok(Object.values(ruleVars(null, 'en')).every((value) => value === UNKNOWN))
  assert.equal(crystalHours(null, 1), UNKNOWN)
})

test('every guide text gets its numbers in both languages', () => {
  const guide = readFileSync(new URL('../src/pages/GuidePage.tsx', import.meta.url), 'utf8')
  for (const locale of ['ru', 'en'] as const) {
    const vars = ruleVars(rules, locale)
    for (const key of Object.keys(TRANSLATIONS[locale]).filter((name) => /^guide\.(cmd|step)\./.test(name))) {
      assert.doesNotMatch(translate(locale, key, vars), /\{\w+\}/, key)
    }
    const cards = guide.slice(guide.indexOf('const FEATURE_CARDS'), guide.indexOf('export default'))
    for (const [, text] of cards.matchAll(/'([^'\n]*\{\w+\}[^'\n]*)'/g)) {
      assert.doesNotMatch(fillVars(text, vars), /\{\w+\}/, text)
    }
  }
  assert.match(translate('en', 'guide.cmd.ps_buy', ruleVars(rules, 'en')), /400.*12,000.*30,000/)
})
