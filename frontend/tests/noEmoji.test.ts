import assert from 'node:assert/strict'
import { readdirSync, readFileSync } from 'node:fs'
import { join } from 'node:path'
import { test } from 'node:test'

function collectTsFiles(dir: string, out: string[] = []): string[] {
  for (const entry of readdirSync(dir, { withFileTypes: true })) {
    const full = join(dir, entry.name)
    if (entry.isDirectory()) {
      collectTsFiles(full, out)
    } else if (entry.name.endsWith('.ts') || entry.name.endsWith('.tsx')) {
      out.push(full)
    }
  }
  return out
}

test('frontend source and locale files contain zero pictographic emojis', () => {
  const emojiPattern = /\p{Extended_Pictographic}/u
  const srcRoot = new URL('../src', import.meta.url).pathname.replace(/^\/([A-Za-z]:)/, '$1')
  const files = collectTsFiles(srcRoot)
  const violations: string[] = []

  for (const file of files) {
    const lines = readFileSync(file, 'utf8').split(/\r?\n/)
    lines.forEach((line, idx) => {
      if (emojiPattern.test(line)) {
        violations.push(`${file}:${idx + 1}: ${line.trim()}`)
      }
    })
  }

  assert.deepEqual(violations, [])
})
