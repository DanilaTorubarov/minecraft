import { describe, it } from 'node:test'
import assert from 'node:assert/strict'
import {
  countPendingParcels,
  countUnreadChats,
  formatBadgeCount,
  shouldPlayNotificationSound,
} from '../src/lib/notifications.ts'

describe('notification badge helpers', () => {
  it('counts unread chats and pending mail parcels accurately', () => {
    assert.equal(countUnreadChats([{ unread_count: 2 }, { unread_count: 0 }, { unread_count: 3 }]), 5)
    assert.equal(countPendingParcels([{ status: 'pending' }, { status: 'claimed' }, { status: 'pending' }]), 2)
  })

  it('formats badge counts up to 99+', () => {
    assert.equal(formatBadgeCount(0), '')
    assert.equal(formatBadgeCount(-2), '')
    assert.equal(formatBadgeCount(4), '4')
    assert.equal(formatBadgeCount(99), '99')
    assert.equal(formatBadgeCount(120), '99+')
  })

  it('plays notification sound only on count increase when target window is closed', () => {
    assert.equal(shouldPlayNotificationSound(null, 3, false), false)
    assert.equal(shouldPlayNotificationSound(1, 2, false), true)
    assert.equal(shouldPlayNotificationSound(1, 2, true), false)
    assert.equal(shouldPlayNotificationSound(3, 3, false), false)
    assert.equal(shouldPlayNotificationSound(3, 1, false), false)
  })
})
