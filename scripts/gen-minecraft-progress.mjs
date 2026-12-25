import { writeFileSync } from 'node:fs'
import path from 'node:path'
import { fileURLToPath } from 'node:url'

// Names of Minecraft's statistics, mobs and advancements for the player profile.
const MINECRAFT_VERSION = '26.3'
const ROOT = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '..')
const OUT_FILE = path.join(ROOT, 'frontend', 'src', 'lib', 'locales', 'minecraftProgress.ts')
const BASE = `https://raw.githubusercontent.com/InventivetalentDev/minecraft-assets/${MINECRAFT_VERSION}`
const TABS = ['story', 'nether', 'end', 'adventure', 'husbandry']

async function fetchJson(url) {
  const res = await fetch(url)
  if (!res.ok) throw new Error(`HTTP ${res.status} fetching ${url}`)
  return res.json()
}

const [en, ru, ...tabs] = await Promise.all([
  fetchJson(`${BASE}/assets/minecraft/lang/en_us.json`),
  fetchJson(`${BASE}/assets/minecraft/lang/ru_ru.json`),
  ...TABS.map((tab) => fetchJson(`${BASE}/data/minecraft/advancement/${tab}/_all.json`)),
])

function names(prefix) {
  const pick = (lang) => Object.fromEntries(
    Object.keys(en).filter((key) => key.startsWith(prefix) && !key.slice(prefix.length).includes('.')).sort()
      .map((key) => [key.slice(prefix.length), lang[key] ?? en[key]]),
  )
  return { en: pick(en), ru: pick(ru) }
}

const advancements = TABS.flatMap((tab, index) => {
  const rows = Object.entries(tabs[index]).filter(([, value]) => value?.display).map(([name, value]) => {
    const display = value.display
    const groups = value.requirements ?? Object.keys(value.criteria).map((key) => [key])
    return {
      id: `minecraft:${tab}/${name.replace(/\.json$/, '')}`,
      parent: value.parent ?? null,
      tab,
      frame: display.frame ?? 'task',
      hidden: display.hidden === true,
      // Steps are only countable when each one is needed.
      steps: groups.every((group) => group.length === 1) ? groups.length : 1,
      title: { en: en[display.title.translate], ru: ru[display.title.translate] ?? en[display.title.translate] },
      desc: { en: en[display.description.translate], ru: ru[display.description.translate] ?? en[display.description.translate] },
    }
  })
  // Parents first, as the game's tree reads from left to right.
  const depth = (row) => {
    const parent = rows.find((other) => other.id === row.parent)
    return parent ? depth(parent) + 1 : 0
  }
  return rows.sort((a, b) => depth(a) - depth(b) || a.id.localeCompare(b.id))
})
if (advancements.length < 100 || advancements.some((row) => !row.title.en || !row.desc.ru)) {
  throw new Error(`Unexpected advancement list: ${advancements.length}`)
}

writeFileSync(OUT_FILE, `// Generated from official Mojang Minecraft ${MINECRAFT_VERSION} files via minecraft-assets.
// Re-run via: node scripts/gen-minecraft-progress.mjs
import type { Locale } from './types.ts'

export type AdvancementTab = ${TABS.map((tab) => `'${tab}'`).join(' | ')}

export interface AdvancementInfo {
  id: string
  parent: string | null
  tab: AdvancementTab
  frame: 'task' | 'goal' | 'challenge'
  hidden: boolean
  steps: number
  title: Record<Locale, string>
  desc: Record<Locale, string>
}

export const MINECRAFT_STAT_NAMES: Record<Locale, Record<string, string>> = ${JSON.stringify(names('stat.minecraft.'), null, 2)}

export const MINECRAFT_MOB_NAMES: Record<Locale, Record<string, string>> = ${JSON.stringify(names('entity.minecraft.'), null, 2)}

export const MINECRAFT_ADVANCEMENTS: AdvancementInfo[] = ${JSON.stringify(advancements, null, 2)}
`)
console.log(`Generated ${OUT_FILE}: ${advancements.length} advancements`)
