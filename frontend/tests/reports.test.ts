import assert from 'node:assert/strict'
import { test } from 'node:test'
import {
  MAX_REPORT_BODY,
  MAX_REPORT_SUBJECT,
  reportKindLabel,
  reportStatusLabel,
  sanitizeReportBody,
  sanitizeReportSubject,
  validateReportDraft,
} from '../src/lib/reports.ts'

test('a plain bug report validates', () => {
  assert.equal(validateReportDraft({ kind: 'bug', subject: 'Chests reset', body: 'They vanish.' }), null)
})

test('an empty subject, body or kind is rejected', () => {
  assert.match(validateReportDraft({ kind: 'bug', subject: '   ', body: 'b' }) ?? '', /title/)
  assert.match(validateReportDraft({ kind: 'bug', subject: 's', body: '' }) ?? '', /describe/i)
  assert.match(validateReportDraft({ kind: 'shout', subject: 's', body: 'b' }) ?? '', /what/i)
})

test('subject and body length limits mirror the server', () => {
  const longSubject = 'x'.repeat(MAX_REPORT_SUBJECT + 1)
  const longBody = 'x'.repeat(MAX_REPORT_BODY + 1)
  assert.match(validateReportDraft({ kind: 'bug', subject: longSubject, body: 'b' }) ?? '', /under/)
  assert.match(validateReportDraft({ kind: 'bug', subject: 's', body: longBody }) ?? '', /under/)
  assert.equal(validateReportDraft({ kind: 'bug', subject: 'x'.repeat(MAX_REPORT_SUBJECT), body: 'y'.repeat(MAX_REPORT_BODY) }), null)
})

test('a player report needs a real player name', () => {
  assert.match(validateReportDraft({ kind: 'player', subject: 's', body: 'b' }) ?? '', /player/i)
  assert.match(validateReportDraft({ kind: 'player', subject: 's', body: 'b', targetUsername: 'a' }) ?? '', /Minecraft name/i)
  assert.match(validateReportDraft({ kind: 'player', subject: 's', body: 'b', targetUsername: 'has space' }) ?? '', /Minecraft name/i)
  assert.equal(validateReportDraft({ kind: 'player', subject: 's', body: 'b', targetUsername: '.Kokochi7232' }), null)
  assert.equal(validateReportDraft({ kind: 'player', subject: 's', body: 'b', targetUsername: 'Steve_Player.1' }), null)
})

test('a target only belongs to a player report', () => {
  assert.match(validateReportDraft({ kind: 'bug', subject: 's', body: 'b', targetUsername: 'Steve' }) ?? '', /player report/i)
})

test('labels cover the server vocabulary and fall back to raw values', () => {
  assert.equal(reportKindLabel('player'), 'Report a player')
  assert.equal(reportStatusLabel('resolved'), 'Resolved')
  assert.equal(reportKindLabel('mystery'), 'mystery')
  assert.equal(reportStatusLabel('archived'), 'archived')
})

test('whitespace sanitization strips leading, trailing, and redundant spaces', () => {
  assert.equal(sanitizeReportSubject('   Chests   \t  reset \n  now   '), 'Chests reset now')
  assert.equal(sanitizeReportBody('  \r\n  First   line   here \t \r\n\r\n\r\n   Second   line \n  \n '), 'First line here\n\nSecond line')
  assert.equal(
    validateReportDraft({
      kind: 'bug',
      subject: `  ${'x'.repeat(MAX_REPORT_SUBJECT)}   `,
      body: `  ${'y'.repeat(MAX_REPORT_BODY)}   `,
    }),
    null,
  )
})
