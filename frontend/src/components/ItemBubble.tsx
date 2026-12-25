import { useEffect, useId, useRef, useState } from 'react'
import { createPortal } from 'react-dom'
import {
  durabilityParts,
  enchantmentList,
  isContainerSlot,
  itemName,
  slotDescription,
} from '../lib/inventory'
import { getCustomItemIcon } from '../lib/customIconSources'
import { useI18n } from '../lib/useI18n'
import type { InventorySlot } from '../lib/api'
import sidebarIcon from '../assets/icons/vista-sidebar-1.webp'

export type ArmorSlotKind = 'helmet' | 'chestplate' | 'leggings' | 'boots' | 'offhand'

function EmptySlotVector({ kind }: { kind: ArmorSlotKind }) {
  return (
    <svg
      className="inv-empty-glyph"
      viewBox="0 0 24 24"
      fill="none"
      stroke="currentColor"
      strokeWidth="1.6"
      strokeLinecap="round"
      strokeLinejoin="round"
      aria-hidden="true"
    >
      {kind === 'helmet' && (
        <path d="M5 14v-2a7 7 0 0 1 14 0v2l-3 1.5V12H8v3.5L5 14z" />
      )}
      {kind === 'chestplate' && (
        <path d="M8 4l4 2 4-2 4 3-2 4-2-1v10H8V10l-2 1-2-4 4-3z" />
      )}
      {kind === 'leggings' && (
        <path d="M7 4h10l1 16h-4.2l-1.8-8-1.8 8H6L7 4z" />
      )}
      {kind === 'boots' && (
        <path d="M7 6v9l-3 2v3h7v-4l-1-1V6H7zm9 0v9l3 2v3h-7v-4l1-1V6h3z" />
      )}
      {kind === 'offhand' && (
        <path d="M12 3l7 3v5c0 4.5-2.9 8.2-7 10-4.1-1.8-7-5.5-7-10V6l7-3z" />
      )}
    </svg>
  )
}

/** One inventory slot rendered as a tactile Frutiger Aero glossy glass tile. */
export default function ItemBubble({
  slot,
  label,
  onSelect,
  selected = false,
  dimmed = false,
  badgeIndex,
  slotKind,
}: {
  slot: InventorySlot
  label?: string
  onSelect: () => void
  selected?: boolean
  dimmed?: boolean
  badgeIndex?: number
  slotKind?: ArmorSlotKind
}) {
  const { locale, t } = useI18n()
  const [failedIcon, setFailedIcon] = useState<string | null>(null)
  const [tooltip, setTooltip] = useState<{ left: number; top: number; below: boolean } | null>(null)
  const tooltipId = useId()
  const bubbleRef = useRef<HTMLButtonElement>(null)
  const closeTimer = useRef<ReturnType<typeof setTimeout> | undefined>(undefined)
  const keepTooltip = () => clearTimeout(closeTimer.current)
  const hideTooltip = () => {
    keepTooltip()
    closeTimer.current = setTimeout(() => setTooltip(null), 120)
  }
  const showTooltip = () => {
    keepTooltip()
    const rect = bubbleRef.current?.getBoundingClientRect()
    if (rect) {
      setTooltip({
        left: Math.max(12, Math.min(window.innerWidth - 276, rect.left + rect.width / 2 - 132)),
        top: rect.top < 185 ? rect.bottom + 10 : rect.top - 12,
        below: rect.top < 185,
      })
    }
  }

  useEffect(() => {
    if (!tooltip) return
    const dismiss = () => setTooltip(null)
    const escape = (event: KeyboardEvent) => {
      if (event.key === 'Escape') dismiss()
    }
    window.addEventListener('scroll', dismiss, true)
    window.addEventListener('resize', dismiss)
    window.addEventListener('keydown', escape)
    return () => {
      window.removeEventListener('scroll', dismiss, true)
      window.removeEventListener('resize', dismiss)
      window.removeEventListener('keydown', escape)
    }
  }, [tooltip])

  useEffect(() => () => clearTimeout(closeTimer.current), [])

  if (slot === null) {
    return (
      <div className="inv-cell" data-dimmed={dimmed || undefined}>
        <div
          className="inv-bubble inv-empty"
          role="img"
          aria-label={label ? t('inv.emptySlotLabel', { label }) : t('inv.emptySlot')}
        >
          {badgeIndex !== undefined && <span className="inv-hotbar-num">{badgeIndex}</span>}
          {slotKind && <EmptySlotVector kind={slotKind} />}
        </div>
        {label && <span className="inv-label">{label}</span>}
      </div>
    )
  }

  const description = slotDescription(slot, locale)
  const enchants = enchantmentList(slot, locale)
  const enchanted = enchants.length > 0
  const isContainer = isContainerSlot(slot)
  const containerItems = Array.isArray(slot.contents) ? slot.contents : null
  const wear = durabilityParts(slot)
  const worn = wear !== null && slot.damage !== null && slot.damage > 0
  const durabilityLeft = wear === null ? 0 : Math.min(1, wear.remaining / wear.max)
  const durabilityLevel = durabilityLeft > 0.5 ? 'ok' : durabilityLeft > 0.25 ? 'warn' : 'low'
  const customIcon = getCustomItemIcon(slot)
  const hasServerIcon = slot.icon !== null && failedIcon !== slot.icon
  const iconSrc = hasServerIcon ? slot.icon! : (customIcon ?? sidebarIcon)
  const missingTexture = !hasServerIcon && customIcon === null

  return (
    <div className="inv-cell" data-dimmed={dimmed || undefined}>
      <button
        type="button"
        onClick={() => {
          setTooltip(null)
          onSelect()
        }}
        className={`inv-bubble${enchanted ? ' inv-enchanted' : ''}`}
        data-selected={selected || undefined}
        aria-pressed={selected}
        aria-label={t('inv.inspect', { item: description })}
        ref={bubbleRef}
        tabIndex={0}
        aria-describedby={tooltip ? tooltipId : undefined}
        onMouseEnter={showTooltip}
        onMouseLeave={hideTooltip}
        onFocus={showTooltip}
        onBlur={hideTooltip}
        onTouchStart={showTooltip}
      >
        {badgeIndex !== undefined && <span className="inv-hotbar-num">{badgeIndex}</span>}
        <img
          className="inv-icon"
          src={iconSrc}
          alt=""
          loading="lazy"
          draggable={false}
          style={!hasServerIcon && customIcon !== null ? { imageRendering: 'pixelated' } : undefined}
          onError={() => {
            if (hasServerIcon) {
              setFailedIcon(slot.icon)
            }
          }}
        />
        {slot.amount > 1 && <span className="inv-amount">{slot.amount}</span>}
        {worn && wear && (
          <>
            <span className="inv-durability" data-level={durabilityLevel}>
              {wear.remaining}
              <span className="inv-durability-max">/{wear.max}</span>
            </span>
            <span className="inv-durability-track" aria-hidden="true">
              <span
                className="inv-durability-fill"
                data-level={durabilityLevel}
                style={{ width: `${Math.max(4, Math.round(durabilityLeft * 100))}%`, display: 'block' }}
              />
            </span>
          </>
        )}
      </button>
      {label && <span className="inv-label">{label}</span>}
      {tooltip &&
        createPortal(
          <div
            id={tooltipId}
            role="tooltip"
            className="inv-tooltip"
            data-below={tooltip.below}
            style={{ left: tooltip.left, top: tooltip.top }}
            onMouseEnter={keepTooltip}
            onMouseLeave={hideTooltip}
          >
            <strong>{itemName(slot, locale)}</strong>
            {slot.amount > 1 && <span>×{slot.amount}</span>}
            {wear && (
              <span>
                {wear.remaining} / {wear.max}
              </span>
            )}
            {enchants.length > 0 && (
              <div className="inv-ench-chips" style={{ marginTop: 4 }}>
                {enchants.map((ench) => (
                  <span key={ench.name} className="inv-ench-chip">
                    {ench.name} {ench.level}
                  </span>
                ))}
              </div>
            )}
            {isContainer && containerItems !== null && (
              <div className="inv-tooltip-contents">
                {containerItems.length === 0 ? (
                  <span className="inv-tooltip-contents-empty">{t('inv.containerEmpty')}</span>
                ) : (
                  <>
                    <span className="inv-tooltip-contents-head">
                      {t('inv.containerItems', { count: containerItems.length })}
                    </span>
                    <ul className="inv-tooltip-contents-list">
                      {containerItems.slice(0, 5).map((child, idx) => {
                        const childEnchants = enchantmentList(child, locale)
                        return (
                          <li key={`${child.key}-${child.slot ?? idx}`}>
                            {itemName(child, locale)}
                            {child.amount > 1 ? ` ×${child.amount}` : ''}
                            {childEnchants.length > 0
                              ? ` (${childEnchants.map((e) => `${e.name} ${e.level}`).join(', ')})`
                              : ''}
                          </li>
                        )
                      })}
                    </ul>
                    {containerItems.length > 5 && (
                      <span>{t('inv.containerMore', { count: containerItems.length - 5 })}</span>
                    )}
                  </>
                )}
              </div>
            )}
            {missingTexture && <span>{t('inv.noTexture')}</span>}
          </div>,
          document.body,
        )}
    </div>
  )
}
