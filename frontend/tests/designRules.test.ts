import assert from 'node:assert/strict'
import { readdirSync, readFileSync } from 'node:fs'
import { test } from 'node:test'

const read = (path: string) => readFileSync(new URL(path, import.meta.url), 'utf8')

test('width rules come after every desktop rule they override', () => {
  const css = read('../src/assets/App.css')
  const start = css.indexOf('Responsive rules. Always last')
  assert.ok(start > 0, 'the responsive section marker is missing')
  const early = css.slice(0, start).split('\n')
    .filter((line) => /^\s*@(container|media)\b.*\b(max|min)-width/.test(line))
  assert.deepEqual(early, [])
})

test('pages do not set button sizes inline', () => {
  const offenders: string[] = []
  for (const dir of ['../src/pages/', '../src/components/']) {
    for (const file of readdirSync(new URL(dir, import.meta.url)).filter((name) => name.endsWith('.tsx'))) {
      for (const tag of read(dir + file).match(/<button\b[^>]*?className="btn\b[^>]*/g) ?? []) {
        if (/style=\{\{[^}]*\b(padding|height|minHeight|fontSize|borderRadius)\b/.test(tag)) offenders.push(`${file}: ${tag.slice(0, 90)}`)
      }
    }
  }
  assert.deepEqual(offenders, [])
})
