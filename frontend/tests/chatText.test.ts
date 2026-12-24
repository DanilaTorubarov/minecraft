import { strict as assert } from 'node:assert'
import { test } from 'node:test'
import { bridgedSenderName, nameInitials, readableChatText } from '../src/lib/chatText.ts'

test('bridged senders lose the source prefix that the badge already shows', () => {
  assert.equal(bridgedSenderName('[Discord] danila_mutant'), 'danila_mutant')
  assert.equal(bridgedSenderName('[TG] @Danila'), '@Danila')
  assert.equal(bridgedSenderName('prqqt'), 'prqqt')
  assert.equal(bridgedSenderName('[Discord]'), '[Discord]')
})

test('initials come from letters, never from brackets', () => {
  assert.equal(nameInitials('[Discord] danila_mutant'), 'D')
  assert.equal(nameInitials('[TG] @Danila Two'), 'DT')
  assert.equal(nameInitials('Очень длинное название'), 'ОД')
  assert.equal(nameInitials('...'), '?')
})

test('raw Discord ids become readable text', () => {
  assert.equal(readableChatText('hi <@123456> and <@!42>', 'user'), 'hi @user and @user')
  assert.equal(readableChatText('<:pog:123> <a:dance:9>', 'user'), ':pog: :dance:')
  assert.equal(readableChatText('1 < 2 > 0', 'user'), '1 < 2 > 0')
})
