import assert from 'node:assert/strict'
import { afterEach, beforeEach, mock, test } from 'node:test'
import { SAFETY_POLL_MS, pollLive, startLive } from '../src/lib/live.ts'

class FakeSource extends EventTarget {
  static CLOSED = 2
  static opened: FakeSource[] = []
  readyState = 1
  onmessage: ((event: { data: string }) => void) | null = null
  onerror: (() => void) | null = null
  constructor() { super(); FakeSource.opened.push(this) }
  close() { this.readyState = 2 }
  ready() { this.dispatchEvent(new Event('ready')) }
  say(data: string) { this.onmessage?.({ data }) }
}
const page = Object.assign(new EventTarget(), { visibilityState: 'visible' })
function look(state: 'visible' | 'hidden') { page.visibilityState = state; page.dispatchEvent(new Event('visibilitychange')) }

let cleanups: (() => void)[] = []
beforeEach(() => {
  FakeSource.opened = []
  page.visibilityState = 'visible'
  Object.assign(globalThis, { EventSource: FakeSource, document: page })
  mock.timers.enable({ apis: ['setTimeout', 'Date'], now: 1_000_000 })
})
afterEach(() => { cleanups.forEach((stop) => stop()); cleanups = []; mock.timers.reset() })
function counter(topics: Parameters<typeof pollLive>[0], every: number) {
  const seen = { calls: 0 }
  cleanups.push(pollLive(topics, () => { seen.calls += 1 }, every))
  return seen
}

test('without a connection windows poll at their own pace', () => {
  const mail = counter(['mail'], 5000)
  for (let i = 0; i < 4; i += 1) mock.timers.tick(5000)
  assert.equal(mail.calls, 4)
})

test('while connected only the named topic is asked for, at once, and never faster than before', () => {
  cleanups.push(startLive())
  const live = FakeSource.opened[0]
  live.ready()
  const mail = counter(['mail'], 5000)
  const market = counter(['market'], 5000)
  mock.timers.tick(10_000)
  assert.equal(mail.calls, 0)
  live.say('chat mail')
  mock.timers.tick(250)
  assert.equal(mail.calls, 1)
  for (let i = 0; i < 40; i += 1) { live.say('mail'); mock.timers.tick(100) }
  assert.equal(mail.calls, 1)
  mock.timers.tick(1500)
  assert.equal(mail.calls, 2)
  assert.equal(market.calls, 0)
  mock.timers.tick(SAFETY_POLL_MS)
  assert.equal(market.calls, 1)
})

test('a lost connection brings polling back and a new one catches up', () => {
  cleanups.push(startLive())
  const live = FakeSource.opened[0]
  live.ready()
  const mail = counter(['mail'], 5000)
  mock.timers.tick(20_000)
  assert.equal(mail.calls, 0)
  live.onerror?.()
  mock.timers.tick(1)
  assert.equal(mail.calls, 1)
  mock.timers.tick(5000)
  assert.equal(mail.calls, 2)
  live.ready()
  mock.timers.tick(5000)
  assert.equal(mail.calls, 3)
  mock.timers.tick(20_000)
  assert.equal(mail.calls, 3)
})

test('a refused connection is tried again later, a hidden page holds none', () => {
  cleanups.push(startLive())
  const live = FakeSource.opened[0]
  live.readyState = 2
  live.onerror?.()
  mock.timers.tick(60_000)
  assert.equal(FakeSource.opened.length, 2)
  look('hidden')
  assert.equal(FakeSource.opened[1].readyState, 2)
  const mail = counter(['mail'], 5000)
  mock.timers.tick(50_000)
  assert.equal(mail.calls, 0)
  look('visible')
  assert.equal(FakeSource.opened.length, 3)
  FakeSource.opened[2].ready()
  mock.timers.tick(250)
  assert.equal(mail.calls, 1)
})
