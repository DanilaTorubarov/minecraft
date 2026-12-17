import { formatNumber, plural, type Locale } from './i18n.ts'

export type ParcelItem = {
  key: string
  amount: number
  display_name?: string | null
  items?: ParcelItem[]
}

export type ParcelSummaryData = {
  coins: number
  quantity: number
  item?: ParcelItem | null
}

export type TerritoryAlertSummary = {
  kind: 'breach' | 'fuel_low'
}

export function isFuelCriticallyLow(fuelSeconds: number): boolean {
  return fuelSeconds > 0 && fuelSeconds <= 7200
}

export function formatFuelRemaining(fuelSeconds: number, locale: Locale = 'en'): string {
  if (fuelSeconds <= 0) return locale === 'en' ? 'Depleted' : 'Разряжено'
  const hours = Math.floor(fuelSeconds / 3600)
  const minutes = Math.floor((fuelSeconds % 3600) / 60)
  if (hours > 0) {
    return locale === 'en' ? `${hours}h ${minutes}m` : `${hours} ч ${minutes} мин`
  }
  return locale === 'en' ? `${minutes}m` : `${minutes} мин`
}

export function parcelSummary(parcel: ParcelSummaryData, locale: Locale = 'en'): string {
  const parts: string[] = []
  if (parcel.coins > 0) {
    const unit = plural(locale, parcel.coins, {
      one: locale === 'en' ? 'coin' : 'монета',
      few: 'монеты',
      many: 'монет',
      other: locale === 'en' ? 'coins' : 'монет',
    })
    parts.push(`${formatNumber(locale, parcel.coins)} ${unit}`)
  }
  if (parcel.item?.items && parcel.item.items.length > 0) {
    const formatted = parcel.item.items.map((entry) => {
      const name = entry.display_name || entry.key.replace(/^minecraft:/, '').replace(/_/g, ' ')
      const count = entry.amount || 1
      return locale === 'en' ? `${count}x ${name}` : `${count}× ${name}`
    })
    parts.push(formatted.join(', '))
  } else if (parcel.quantity > 0 && parcel.item) {
    const name = parcel.item.display_name || parcel.item.key.replace(/^minecraft:/, '').replace(/_/g, ' ')
    parts.push(locale === 'en' ? `${parcel.quantity}x ${name}` : `${parcel.quantity}× ${name}`)
  } else if (parcel.quantity > 0) {
    const unit = plural(locale, parcel.quantity, {
      one: locale === 'en' ? 'item' : 'предмет',
      few: 'предмета',
      many: 'предметов',
      other: locale === 'en' ? 'items' : 'предметов',
    })
    parts.push(`${formatNumber(locale, parcel.quantity)} ${unit}`)
  }
  return parts.join(' + ') || (locale === 'en' ? 'Empty parcel' : 'Пустая посылка')
}

export function isBreachAlert(alert: TerritoryAlertSummary): boolean {
  return alert.kind === 'breach'
}

export function isLowFuelAlert(alert: TerritoryAlertSummary): boolean {
  return alert.kind === 'fuel_low'
}
