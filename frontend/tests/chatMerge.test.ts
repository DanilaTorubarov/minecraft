import assert from 'node:assert/strict'
import test from 'node:test'
import { mergeMessages } from '../src/lib/chatMerge.ts'

const ids = (list: { id: number }[]) => list.map((m) => m.id)

test('a message from someone else that arrives after my own is kept, in order', () => {
  const afterSend = mergeMessages([{ id: 1 }], [{ id: 5 }])
  assert.deepEqual(ids(mergeMessages(afterSend, [{ id: 3 }, { id: 4 }, { id: 5 }])), [1, 3, 4, 5])
})

test('nothing new keeps the same list', () => {
  const list = [{ id: 1 }, { id: 2 }]
  assert.equal(mergeMessages(list, [{ id: 2 }]), list)
})
