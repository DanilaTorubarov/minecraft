import assert from 'node:assert/strict'
import { test } from 'node:test'
import { fuzzyScore, highlightSegments, rankFuzzyMatches } from '../src/lib/fuzzySearch.ts'

test('fuzzy search is case-insensitive and ignores Bedrock leading dot', () => {
  const players = ['Alice', '.Kokochi7232', 'Danila_Teenager', 'Steve']
  assert.equal(rankFuzzyMatches('danila', players, (p) => p)[0], 'Danila_Teenager')
  assert.equal(rankFuzzyMatches('DANILA', players, (p) => p)[0], 'Danila_Teenager')
  assert.equal(rankFuzzyMatches('kokochi', players, (p) => p)[0], '.Kokochi7232')
  assert.equal(rankFuzzyMatches('.kokochi', players, (p) => p)[0], '.Kokochi7232')
})

test('fuzzy search orders exact > prefix > substring > typo', () => {
  assert.ok(fuzzyScore('bob', 'Bob') > fuzzyScore('bob', 'Bobby'))
  assert.ok(fuzzyScore('bob', 'Bobby') > fuzzyScore('bob', 'SuperBob'))
  assert.ok(fuzzyScore('bob', 'SuperBob') > fuzzyScore('bob', 'Bbo'))
})

test('fuzzy search never returns empty on typos and suggests closest match', () => {
  const players = ['Danila_Teenager', 'Kokochi7232', 'CyclicOFF', 'prqqt']
  const res1 = rankFuzzyMatches('danlia', players, (p) => p, 3)
  assert.equal(res1.length, 3)
  assert.equal(res1[0], 'Danila_Teenager')

  const res2 = rankFuzzyMatches('cylicof', players, (p) => p, 2)
  assert.equal(res2.length, 2)
  assert.equal(res2[0], 'CyclicOFF')

  const res3 = rankFuzzyMatches('zzzzzz', players, (p) => p, 1)
  assert.equal(res3.length, 1)
})

test('highlightSegments marks contiguous substring matches case-insensitively', () => {
  assert.deepEqual(highlightSegments('Danila_Teenager', 'nila'), [
    { text: 'Da', match: false },
    { text: 'nila', match: true },
    { text: '_Teenager', match: false },
  ])
})

test('highlightSegments falls back to in-order character highlights for typos', () => {
  const segs = highlightSegments('CyclicOFF', 'cycof')
  assert.ok(segs.some((s) => s.match))
  assert.equal(segs.map((s) => s.text).join(''), 'CyclicOFF')
})
