import assert from 'node:assert/strict'
import { test } from 'node:test'
import {
  activeWindowInStack,
  closeAllWindows,
  closeWindowInStack,
  focusWindowInStack,
  isWindowOpen,
  openWindowInStack,
  type DesktopWindowId,
} from '../src/lib/windowStack.ts'

test('closing other windows never forces the account window back open', () => {
  let stack: DesktopWindowId[] = ['account']
  stack = openWindowInStack(stack, 'stats')
  stack = openWindowInStack(stack, 'market')
  stack = closeWindowInStack(stack, 'account')

  assert.equal(isWindowOpen(stack, 'account'), false)
  assert.deepEqual(stack, ['stats', 'market'])
  assert.equal(activeWindowInStack(stack), 'market')

  stack = closeWindowInStack(stack, 'market')
  assert.equal(isWindowOpen(stack, 'account'), false)
  assert.deepEqual(stack, ['stats'])
  assert.equal(activeWindowInStack(stack), 'stats')

  stack = closeWindowInStack(stack, 'stats')
  assert.equal(isWindowOpen(stack, 'account'), false)
  assert.deepEqual(stack, [])
  assert.equal(activeWindowInStack(stack), null)
})

test('closeAllWindows clears every open window and leaves no active window', () => {
  const initial: DesktopWindowId[] = ['account', 'settings', 'player', 'chat']
  assert.equal(initial.length, 4)

  const cleared = closeAllWindows()
  assert.deepEqual(cleared, [])
  assert.equal(activeWindowInStack(cleared), null)
  for (const id of initial) {
    assert.equal(isWindowOpen(cleared, id), false)
  }
})

test('openWindowInStack brings an open window to front without duplicates', () => {
  let stack: DesktopWindowId[] = ['account', 'stats', 'market']
  stack = openWindowInStack(stack, 'stats')
  assert.deepEqual(stack, ['account', 'market', 'stats'])
  assert.equal(activeWindowInStack(stack), 'stats')
})

test('focusWindowInStack promotes open windows and ignores closed ones', () => {
  const stack: DesktopWindowId[] = ['stats', 'chat']
  assert.deepEqual(focusWindowInStack(stack, 'stats'), ['chat', 'stats'])
  assert.deepEqual(focusWindowInStack(stack, 'account'), ['stats', 'chat'])
})
