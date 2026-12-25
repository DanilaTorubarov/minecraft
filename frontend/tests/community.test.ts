import assert from 'node:assert/strict'
import { test } from 'node:test'
import { SERVER_ADDRESS, SOCIAL_LINKS } from '../src/lib/community.ts'
import { translate } from '../src/lib/i18n.ts'

test('newcomers get a bare server address and secure community links in both languages', () => {
  assert.match(SERVER_ADDRESS, /^[a-z0-9.-]+$/)
  for (const { id, url } of SOCIAL_LINKS) {
    assert.match(url, /^https:\/\/(t\.me|discord\.gg)\/\w+$/)
    for (const locale of ['en', 'ru'] as const) assert.notEqual(translate(locale, `join.${id}`), `join.${id}`)
  }
})
