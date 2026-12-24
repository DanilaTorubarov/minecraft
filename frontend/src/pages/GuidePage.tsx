import { useState } from 'react'
import {
  GUIDE_COMMANDS,
  effectiveCompletedSteps,
  onboardingProgress,
  readOnboardingState,
  resetOnboardingState,
  toggleGuideStep,
  writeOnboardingState,
  type GuideCommandCategory,
  type GuideStepId,
  type OnboardingState,
} from '../lib/onboarding'
import { playSound } from '../lib/sounds'
import { useI18n } from '../lib/useI18n'
import guideIcon from '../assets/icons/vista-accessibility.png'

interface Props {
  linkedCount: number
  onOpenAccount: () => void
  onOpenPlayer: () => void
  onOpenMarket: () => void
  onOpenClan: () => void
  onOpenChat: () => void
  onOpenMap: () => void
  onOpenCasino: () => void
  onOpenLeaderboards: () => void
}

interface GuideStepSpec {
  id: GuideStepId
  commands: string[]
}

const STEP_SPECS: readonly GuideStepSpec[] = [
  { id: 'link', commands: ['/website link <code>', '/website email', '/lang ru'] },
  { id: 'private', commands: ['/ps buy', '/ps gui', '/ps border', '/mine', '/minershop', '/home'] },
  { id: 'market', commands: ['/ah', '/sell <price>', '/bank', '/mail'] },
  { id: 'social', commands: ['/clan create <tag> <name>', '/tell <player> <msg>', '/r <msg>', '/sb'] },
  { id: 'games', commands: ['/quests', '/casino', '/spawn', '/rtp', '/report bug <text>'] },
]

const CATEGORY_LABEL_KEYS: { id: 'all' | GuideCommandCategory; key: string }[] = [
  { id: 'all', key: 'guide.cat.all' },
  { id: 'basics', key: 'guide.cat.basics' },
  { id: 'travel', key: 'guide.cat.travel' },
  { id: 'spawn', key: 'guide.cat.spawn' },
  { id: 'privates', key: 'guide.cat.privates' },
  { id: 'economy', key: 'guide.cat.economy' },
  { id: 'clans', key: 'guide.cat.clans' },
  { id: 'chat', key: 'guide.cat.chat' },
]

interface FeatureCard {
  id: string
  ruTitle: string
  enTitle: string
  ruTag: string
  enTag: string
  ruPoints: string[]
  enPoints: string[]
}

const FEATURE_CARDS: readonly FeatureCard[] = [
  {
    id: 'spawn',
    ruTitle: 'Спавн 200x200 и NPC',
    enTitle: 'Spawn 200x200 & NPCs',
    ruTag: 'Безопасная зона',
    enTag: 'Safe Zone',
    ruPoints: [
      'Защита от ломания/строек, нет урона от падения и постоянный снег.',
      'Внутри спавна работает keepInventory. За пределами спавна сундуки смерти (GravesSystem) могут лутать другие игроки!',
      'Естественный спавн мобов выключен. Точка возрождения всегда ровно (0, 194, 0).',
      '5 двуязычных NPC: Аукцион, Кирки, Почта, Квесты, Шахта + Стартовый домик и 12 голограмм RU/EN.',
    ],
    enPoints: [
      'Protected from griefing, zero fall damage, and constant snowfall.',
      'keepInventory is active on spawn. Outside spawn, death graves (GravesSystem) can be looted by other players!',
      'Natural mob spawning is disabled. Spawn point is fixed at (0, 194, 0).',
      '5 bilingual NPCs: Auction, Pickaxes, Mail, Quests, Mine + Starter House and 12 RU/EN holograms.',
    ],
  },
  {
    id: 'pvp',
    ruTitle: 'PvP-режим и арена',
    enTitle: 'PvP Mode & Arena',
    ruTag: '30с бой',
    enTag: '30s Combat',
    ruPoints: [
      'Удар/стрела по игроку запускает 30-секундный таймер боя (BossBar у обоих).',
      'В бою заблокированы /spawn, /bed, /rtp и /rtp far; движение сбивает 5с ожидание.',
      'Во время боя нельзя забежать на спавн — барьер отталкивает назад.',
      'На спавне есть PvP-арена (-62, 150, -46) -> (-14, 170, -14) с уведомлениями и keepInventory.',
    ],
    enPoints: [
      'Melee or projectile hits start a 30s combat timer (BossBar for both players).',
      '/spawn, /bed, /rtp, and /rtp far are blocked in combat; moving cancels the 5s warmup.',
      'Players in combat are knocked back by the spawn barrier.',
      'Spawn PvP Arena (-62, 150, -46) -> (-14, 170, -14) features chat alerts and keepInventory.',
    ],
  },
  {
    id: 'travel',
    ruTitle: 'Телепорты и портал Шрека',
    enTitle: 'Teleports & Shrek Portal',
    ruTag: 'Навигация',
    enTag: 'Travel',
    ruPoints: [
      '/rtp (200-950 блоков) и /rtp far (1100-4800 блоков) — общий кулдаун 1 час.',
      '/spawn и /bed — общий кулдаун 1 минута. Перед любым ТП нужно стоять 5 секунд.',
      'RTP автоматически обходит приваты и постройки в первых 5 попытках.',
      'Портал в рту Шрека на спавне (-24, 157, -3) -> (-19, 158, 3) отправляет в /rtp far.',
    ],
    enPoints: [
      '/rtp (200-950 blocks) and /rtp far (1100-4800 blocks) share a 1-hour cooldown.',
      '/spawn and /bed share a 1-minute cooldown. All teleports require a 5s stand-still warmup.',
      'RTP avoids privates and player structures during the first 5 attempts.',
      'Shrek Mouth Portal at spawn (-24, 157, -3) -> (-19, 158, 3) triggers /rtp far.',
    ],
  },
  {
    id: 'privates',
    ruTitle: 'Приваты, шахта и рейды',
    enTitle: 'Privates, Mine & Raids',
    ruTag: 'Цены 2026-12',
    enTag: 'Updated Prices',
    ruPoints: [
      'До 3 ядер с бесконечной высотой Y: 1-е — 400, 2-е — 12 000, 3-е — 30 000 монет. На карте приваты полные, вне карты — компактные (от 1×1 на 1 ур./1 ядре до 5×5 на 4 ур./1 ядре и 10×10 на 4 ур./3 ядрах).',
      'Топливо хранится до 72ч (кристаллы тира 1–4: +2/3/4/6ч). Подсветка: /ps border. Все кастомные предметы (ядра, топливо, кирки, заряды, TNT) отмечены эффектом зачарованности.',
      'Шахта /mine (GUI подтверждения, 5 мин, КД 4ч) возвращает на точку входа. Кирки: 200 / 1 800 / 9 500 / 24 000 — если кирка уничтожена (лава/деспавн/бездна/поломка), её можно забрать бесплатно в /minershop (не при краже/хранении в сундуке).',
      'Обычный TNT не ломает приваты. Пробивной заряд (10 000) и Рейд-TNT (4 000) пробивают обсидиан, блоки под водой и контейнеры — после рейда всё автовосстанавливается, уведомления приходят на сайт.',
    ],
    enPoints: [
      'Up to 3 infinite-Y cores: 1st — 400, 2nd — 12,000, 3rd — 30,000 coins. Full sizes on the rendered map; compact off-map (1×1 at T1/1 core, 5×5 at T4/1 core, 10×10 at T4/3 cores).',
      'Fuel stores up to 72h (Tier 1–4 crystals: +2/3/4/6h). Borders: /ps border. All custom items (cores, fuel, pickaxes, breach charges, TNT) have an enchantment glint.',
      'Fuel Mine /mine (confirmation GUI, 5 min, 4h CD) returns you to your entry spot. Pickaxes: 200 / 1,800 / 9,500 / 24,000 — destroyed pickaxes (lava/despawn/void/break) can be reclaimed free in /minershop (not if stolen or stored).',
      'Normal TNT cannot break privates. Breach Charge (10,000) & Raid TNT (4,000) blast obsidian, underwater blocks, and containers with full auto-regeneration and website breach alerts.',
    ],
  },
  {
    id: 'casino',
    ruTitle: 'Казино и мини-игры',
    enTitle: 'Casino & Minigames',
    ruTag: 'Общий баланс',
    enTag: 'Shared Coins',
    ruPoints: [
      'На спавне в зоне казино: /casino [roulette|mines] (Сундук удачи и Сапёр).',
      'ПКМ по автоматам открывает «Сундук удачи», ПКМ по столу рулетки — «Сапёр».',
      'На сайте доступны те же игры + эксклюзив «Падающая кирка» (Minefall) и бесплатный демо-режим.',
      'Единый Web Bank, ставки от 10 до 100 000 монет — все исходы считает сервер.',
    ],
    enPoints: [
      'In the spawn casino area: /casino [roulette|mines] (Lucky Chest & Minesweeper).',
      'Right-click slot machines for Lucky Chest, or the roulette table for Minesweeper.',
      'The website offers those games plus exclusive Minefall (Falling Pickaxe) and free demo mode.',
      'Shared Web Bank, bets from 10 to 100,000 coins — all outcomes are decided server-side.',
    ],
  },
  {
    id: 'sync',
    ruTitle: 'Сайт, Discord и Telegram',
    enTitle: 'Web, Discord & Telegram',
    ruTag: 'Синхронизация',
    enTag: 'Live Sync',
    ruPoints: [
      'Вход с Java 1.13–26.4.1 (ViaVersion/ViaBackwards) и Bedrock (Geyser/Floodgate). Единая привязка, 3D-карта BlueMap, статистика и инвентарь.',
      'Мост общего чата (Игра <-> Сайт <-> Discord <-> Telegram) + антиспам (1 сообщ./2с, 5/12с → автомут). ЛС приватны.',
      'Защита GrimAC + Orebfuscator + MinerTrack с единым журналом античита на сайте и отдельной веткой в Discord.',
      'Единые репорты с двусторонними ответами (/report reply <текст>) и автопубликация новостей в Discord и Telegram.',
    ],
    enPoints: [
      'Supports Java 1.13–26.4.1 (ViaVersion/ViaBackwards) and Bedrock (Geyser/Floodgate). Unified linking, BlueMap 3D map, stats, and inventory.',
      'Public realm chat bridge (Game <-> Web <-> Discord <-> Telegram) with anti-spam (1 msg/2s, 5/12s → auto-mute). DMs stay private.',
      'Protected by GrimAC + Orebfuscator + MinerTrack synced to the website Anticheat Logs and a dedicated Discord thread.',
      'Unified reports with two-way replies (/report reply <text>) and news syndicated to Discord and Telegram.',
    ],
  },
]

export default function GuidePage({
  linkedCount,
  onOpenAccount,
  onOpenPlayer,
  onOpenMarket,
  onOpenClan,
  onOpenChat,
  onOpenMap,
  onOpenCasino,
  onOpenLeaderboards,
}: Props) {
  const { locale, t } = useI18n()
  const ru = locale === 'ru'
  const [state, setState] = useState<OnboardingState>(() => readOnboardingState())
  const [category, setCategory] = useState<'all' | GuideCommandCategory>('all')
  const [query, setQuery] = useState('')
  const [copiedCmd, setCopiedCmd] = useState<string | null>(null)

  const completed = effectiveCompletedSteps(state, linkedCount)
  const progress = onboardingProgress(state, linkedCount)
  const q = query.trim().toLowerCase()
  const visibleCommands = GUIDE_COMMANDS.filter((entry) => {
    if (category !== 'all' && entry.category !== category) return false
    if (!q) return true
    return (
      entry.command.toLowerCase().includes(q) ||
      t(`guide.cmd.${entry.id}`).toLowerCase().includes(q)
    )
  })

  function updateState(next: OnboardingState) {
    setState(next)
    writeOnboardingState(next)
  }

  function handleToggle(id: GuideStepId) {
    playSound('click')
    updateState(toggleGuideStep(state, id))
  }

  function handleReset() {
    playSound('click')
    updateState(resetOnboardingState())
  }

  async function handleCopyCommand(cmd: string) {
    playSound('click')
    try {
      await navigator.clipboard.writeText(cmd)
      setCopiedCmd(cmd)
      window.setTimeout(() => {
        setCopiedCmd((cur) => (cur === cmd ? null : cur))
      }, 1800)
    } catch {
      // clipboard unsupported in this context
    }
  }

  function renderStepActions(id: GuideStepId) {
    switch (id) {
      case 'link':
        return (
          <button type="button" className="btn btn-primary" onClick={onOpenAccount}>
            {linkedCount > 0 ? t('guide.step.link.btnLinked') : t('guide.step.link.btnUnlinked')}
          </button>
        )
      case 'private':
        return (
          <button type="button" className="btn btn-secondary" onClick={onOpenPlayer}>
            {t('guide.step.private.btn')}
          </button>
        )
      case 'market':
        return (
          <>
            <button type="button" className="btn btn-secondary" onClick={onOpenMarket}>
              {t('guide.step.market.btnMarket')}
            </button>
            <button type="button" className="btn btn-quiet" onClick={onOpenPlayer}>
              {t('guide.step.market.btnPlayer')}
            </button>
          </>
        )
      case 'social':
        return (
          <>
            <button type="button" className="btn btn-secondary" onClick={onOpenClan}>
              {t('guide.step.social.btnClan')}
            </button>
            <button type="button" className="btn btn-quiet" onClick={onOpenChat}>
              {t('guide.step.social.btnChat')}
            </button>
            <button type="button" className="btn btn-quiet" onClick={onOpenMap}>
              {t('guide.step.social.btnMap')}
            </button>
          </>
        )
      case 'games':
        return (
          <>
            <button type="button" className="btn btn-secondary" onClick={onOpenCasino}>
              {t('guide.step.games.btnGames')}
            </button>
            <button type="button" className="btn btn-quiet" onClick={onOpenLeaderboards}>
              {t('guide.step.games.btnLeaderboards')}
            </button>
          </>
        )
    }
  }

  return (
    <div className="workspace stats-workspace">
      <main className="main" style={{ display: 'grid', gap: 18 }}>
        <header
          className="aero-card"
          style={{
            display: 'flex',
            flexWrap: 'wrap',
            alignItems: 'center',
            justifyContent: 'space-between',
            gap: 14,
            padding: '16px 18px',
          }}
        >
          <div style={{ display: 'flex', alignItems: 'center', gap: 14, minWidth: 0 }}>
            <img
              src={guideIcon}
              alt=""
              style={{ width: 42, height: 42, objectFit: 'contain', flexShrink: 0 }}
            />
            <div>
              <h1 style={{ margin: 0, fontSize: 18, fontWeight: 700 }}>
                {t('guide.title')}
              </h1>
              <p className="muted" style={{ margin: '4px 0 0', fontSize: 13 }}>
                {t('guide.subtitle')}
              </p>
            </div>
          </div>

          <div style={{ display: 'flex', alignItems: 'center', gap: 10 }}>
            <span className="aero-badge" data-tone={progress.done === progress.total ? 'ok' : undefined}>
              {t('guide.progress', { done: progress.done, total: progress.total, percent: progress.percent })}
            </span>
            {(state.completedSteps.length > 0 || state.bannerDismissed) && (
              <button type="button" className="btn btn-quiet" onClick={handleReset}>
                {t('guide.reset')}
              </button>
            )}
          </div>
        </header>

        <div
          aria-label={t('guide.progressAria')}
          style={{
            height: 8,
            borderRadius: 999,
            background: 'var(--surface-soft)',
            border: '1px solid var(--line)',
            overflow: 'hidden',
          }}
        >
          <div
            style={{
              width: `${progress.percent}%`,
              height: '100%',
              background: 'linear-gradient(90deg, #0ea5e9, #22c55e)',
              transition: 'width 200ms ease',
            }}
          />
        </div>

        {/* Complete Server Features Overview */}
        <section aria-label={ru ? 'Все функции сервера' : 'Server features'} style={{ display: 'grid', gap: 12 }}>
          <div>
            <h2 style={{ margin: 0, fontSize: 16, fontWeight: 700 }}>
              {ru ? 'Все возможности Oasis Aero' : 'All Oasis Aero Features'}
            </h2>
            <p className="muted" style={{ margin: '2px 0 0', fontSize: 12 }}>
              {ru
                ? 'Актуальный обзор спавна, PvP, телепортов, приватов, казино и кроссплатформенной синхронизации.'
                : 'Up-to-date overview of spawn, PvP, teleports, privates, casino, and cross-platform sync.'}
            </p>
          </div>
          <div
            style={{
              display: 'grid',
              gridTemplateColumns: 'repeat(auto-fit, minmax(270px, 1fr))',
              gap: 12,
            }}
          >
            {FEATURE_CARDS.map((card) => (
              <article
                key={card.id}
                className="aero-card"
                style={{ padding: '14px 16px', display: 'grid', gap: 8, alignContent: 'start' }}
              >
                <div style={{ display: 'flex', justifyContent: 'space-between', alignItems: 'center', gap: 8 }}>
                  <h3 style={{ margin: 0, fontSize: 14, fontWeight: 700 }}>
                    {ru ? card.ruTitle : card.enTitle}
                  </h3>
                  <span className="aero-badge" style={{ fontSize: 10, whiteSpace: 'nowrap' }}>
                    {ru ? card.ruTag : card.enTag}
                  </span>
                </div>
                <ul style={{ margin: 0, paddingLeft: 18, display: 'grid', gap: 5, fontSize: 12.5, lineHeight: 1.45, color: 'var(--muted)' }}>
                  {(ru ? card.ruPoints : card.enPoints).map((point) => (
                    <li key={point}>{point}</li>
                  ))}
                </ul>
              </article>
            ))}
          </div>
        </section>

        {/* 5 Onboarding Steps */}
        <section aria-label={t('guide.checklistAria')} style={{ display: 'grid', gap: 12 }}>
          <h2 style={{ margin: 0, fontSize: 16, fontWeight: 700 }}>
            {ru ? 'Чек-лист новичка (5 шагов)' : 'Newcomer Checklist (5 Steps)'}
          </h2>
          {STEP_SPECS.map((step) => {
            const isAutoLinked = step.id === 'link' && linkedCount > 0
            const checked = completed.includes(step.id)
            return (
              <article
                key={step.id}
                className="aero-card"
                style={{
                  padding: '14px 16px',
                  display: 'grid',
                  gap: 10,
                  opacity: checked ? 0.92 : 1,
                }}
              >
                <div style={{ display: 'flex', justifyContent: 'space-between', alignItems: 'flex-start', gap: 12 }}>
                  <div>
                    <h3 style={{ margin: 0, fontSize: 15, fontWeight: 700 }}>
                      {t(`guide.step.${step.id}.title`)}
                    </h3>
                    <div className="muted" style={{ fontSize: 12, marginTop: 2 }}>
                      {t(`guide.step.${step.id}.subtitle`)}
                    </div>
                  </div>
                  <label
                    style={{
                      display: 'inline-flex',
                      alignItems: 'center',
                      gap: 6,
                      fontSize: 12,
                      fontWeight: 600,
                      cursor: isAutoLinked ? 'default' : 'pointer',
                      whiteSpace: 'nowrap',
                    }}
                  >
                    <input
                      type="checkbox"
                      checked={checked}
                      disabled={isAutoLinked}
                      onChange={() => handleToggle(step.id)}
                    />
                    <span>{isAutoLinked ? t('guide.status.linked') : checked ? t('guide.status.done') : t('guide.status.markDone')}</span>
                  </label>
                </div>

                <p style={{ margin: 0, fontSize: 13, lineHeight: 1.5 }}>{t(`guide.step.${step.id}.desc`)}</p>

                <div style={{ display: 'flex', flexWrap: 'wrap', gap: 6 }}>
                  {step.commands.map((cmd) => (
                    <button
                      key={cmd}
                      type="button"
                      className="btn btn-quiet"
                      onClick={() => { void handleCopyCommand(cmd) }}
                      title={t('guide.copyCmdTitle')}
                      style={{ fontFamily: 'monospace', fontSize: 12, padding: '3px 8px' }}
                    >
                      {copiedCmd === cmd ? t('guide.copiedCmd', { cmd }) : cmd}
                    </button>
                  ))}
                </div>

                <div style={{ display: 'flex', flexWrap: 'wrap', gap: 8 }}>
                  {renderStepActions(step.id)}
                </div>
              </article>
            )
          })}
        </section>

        {/* Full Searchable Command Reference */}
        <section
          aria-labelledby="guide-commands-heading"
          className="aero-card"
          style={{ padding: '16px', display: 'grid', gap: 12 }}
        >
          <div style={{ display: 'flex', flexWrap: 'wrap', justifyContent: 'space-between', alignItems: 'center', gap: 10 }}>
            <div>
              <h2 id="guide-commands-heading" style={{ margin: 0, fontSize: 15, fontWeight: 700 }}>
                {t('guide.commandsTitle', { count: CATEGORY_LABEL_KEYS.length - 1 })}
              </h2>
              <p className="muted" style={{ margin: '2px 0 0', fontSize: 12 }}>
                {t('guide.commandsSubtitle')}
              </p>
            </div>
            <input
              type="search"
              value={query}
              onChange={(e) => setQuery(e.target.value)}
              placeholder={ru ? 'Поиск команды…' : 'Search command…'}
              aria-label={ru ? 'Поиск команды' : 'Search command'}
              style={{
                flex: '0 1 230px',
                minHeight: 32,
                padding: '4px 10px',
                borderRadius: 7,
                border: '1px solid var(--frame)',
                background: 'var(--field)',
                color: 'var(--text)',
                fontSize: 12.5,
              }}
            />
          </div>

          <div style={{ display: 'flex', flexWrap: 'wrap', gap: 6 }}>
            {CATEGORY_LABEL_KEYS.map((item) => (
              <button
                key={item.id}
                type="button"
                className={category === item.id ? 'btn btn-primary' : 'btn btn-quiet'}
                aria-pressed={category === item.id}
                onClick={() => {
                  playSound('click')
                  setCategory(item.id)
                }}
                style={{ fontSize: 12, padding: '4px 10px' }}
              >
                {t(item.key)}
              </button>
            ))}
          </div>

          <div style={{ display: 'grid', gap: 8 }}>
            {visibleCommands.length === 0 ? (
              <p className="muted" style={{ margin: 0, fontSize: 13 }}>
                {ru ? 'Ничего не найдено. Попробуйте другой запрос.' : 'No commands match your filter.'}
              </p>
            ) : (
              visibleCommands.map((entry) => (
                <div
                  key={entry.command}
                  style={{
                    display: 'flex',
                    flexWrap: 'wrap',
                    alignItems: 'center',
                    justifyContent: 'space-between',
                    gap: 10,
                    padding: '8px 10px',
                    borderRadius: 8,
                    background: 'var(--surface-soft)',
                    border: '1px solid var(--line)',
                  }}
                >
                  <div style={{ minWidth: 0, flex: '1 1 260px' }}>
                    <code style={{ fontWeight: 700, fontSize: 13 }}>{entry.command}</code>
                    <div className="muted" style={{ fontSize: 12, marginTop: 2 }}>
                      {t(`guide.cmd.${entry.id}`)}
                    </div>
                  </div>
                  <button
                    type="button"
                    className="btn btn-quiet"
                    onClick={() => { void handleCopyCommand(entry.command) }}
                    style={{ fontSize: 12, padding: '4px 10px', flexShrink: 0 }}
                  >
                    {copiedCmd === entry.command ? t('guide.copied') : t('guide.copy')}
                  </button>
                </div>
              ))
            )}
          </div>
        </section>
      </main>
    </div>
  )
}
