import { describe, it } from 'node:test'
import assert from 'node:assert/strict'
import {
  countPendingParcels,
  countUnreadChats,
  countUnreadNotifications,
  dismissUrgentNotifications,
  formatBadgeCount,
  notificationTargetWindow,
  shouldPlayNotificationSound,
  toTerritoryAlert,
  visibleNotifications,
} from '../src/lib/notifications.ts'
import type { NotificationItem } from '../src/lib/api.ts'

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

describe('notification center feed helpers', () => {
  const now = 1_700_000_000_000
  const sampleItems: NotificationItem[] = [
    {
      id: 'fuel-core-1',
      kind: 'fuel_low',
      title: 'Core #1 Low Fuel Warning',
      message: 'Fuel low',
      target_window: 'player',
      uuid: '12345678-1234-4123-8123-1234567890ab',
      block_index: 1,
      world: 'world',
      x: 10,
      y: 64,
      z: -20,
      fuel_seconds: 1200,
      read: false,
      urgent: true,
      created_at: 'now',
    },
    {
      id: 'notif-1',
      kind: 'mail',
      title: 'Новая посылка',
      message: 'Игрок прислал монеты',
      target_window: 'player',
      read: false,
      urgent: false,
      created_at: '2026-12-10T10:00:00Z',
    },
    {
      id: 'notif-2',
      kind: 'market',
      title: 'Лот продан',
      message: 'Выручка 50 монет',
      target_window: 'market',
      read: true,
      urgent: false,
      created_at: '2026-12-10T09:00:00Z',
    },
  ]

  it('filters locally dismissed urgent items and counts remaining unread notifications', () => {
    assert.equal(visibleNotifications(sampleItems, {}, now).length, 3)
    assert.equal(countUnreadNotifications(sampleItems, {}, now), 2)

    const dismissed = dismissUrgentNotifications({}, sampleItems, now)
    assert.equal(visibleNotifications(sampleItems, dismissed, now).length, 2)
    assert.equal(countUnreadNotifications(sampleItems, dismissed, now), 1)
  })

  it('validates target windows safely', () => {
    assert.equal(notificationTargetWindow('market'), 'market')
    assert.equal(notificationTargetWindow('reports'), 'reports')
    assert.equal(notificationTargetWindow('unknown_window'), null)
    assert.equal(notificationTargetWindow(null), null)
  })

  it('converts urgent territory notifications back to TerritoryAlert shape', () => {
    const alert = toTerritoryAlert(sampleItems[0])
    assert.ok(alert)
    assert.equal(alert.kind, 'fuel_low')
    assert.equal(alert.x, 10)
    assert.equal(toTerritoryAlert(sampleItems[1]), null)
  })
})
