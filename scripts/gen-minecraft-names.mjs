import { writeFileSync } from 'node:fs'
import path from 'node:path'
import { fileURLToPath } from 'node:url'

const MINECRAFT_VERSION = '26.3'
const __dirname = path.dirname(fileURLToPath(import.meta.url))
const ROOT = path.resolve(__dirname, '..')
const OUT_FILE = path.join(ROOT, 'frontend', 'src', 'lib', 'locales', 'minecraftNames.ts')
const ASSETS_BASE = `https://raw.githubusercontent.com/InventivetalentDev/minecraft-assets/${MINECRAFT_VERSION}/assets/minecraft/lang`

async function fetchJson(url) {
  const res = await fetch(url)
  if (!res.ok) {
    throw new Error(`HTTP ${res.status} fetching ${url}`)
  }
  return res.json()
}

function sortObject(obj) {
  return Object.fromEntries(
    Object.keys(obj)
      .sort()
      .map((k) => [k, obj[k]]),
  )
}

function extractMaps(langJson) {
  const blocks = {}
  const items = {}
  const enchantments = {}

  for (const [key, value] of Object.entries(langJson)) {
    if (typeof value !== 'string') continue
    if (key.startsWith('block.minecraft.')) {
      const id = key.slice('block.minecraft.'.length)
      if (!id.includes('.')) blocks[id] = value
    } else if (key.startsWith('item.minecraft.')) {
      const id = key.slice('item.minecraft.'.length)
      if (!id.includes('.')) items[id] = value
    } else if (key.startsWith('enchantment.minecraft.')) {
      const id = key.slice('enchantment.minecraft.'.length)
      if (!id.includes('.')) enchantments[id] = value
    }
  }

  return {
    items: sortObject({ ...blocks, ...items }),
    enchantments: sortObject(enchantments),
  }
}

async function main() {
  const [enJson, ruJson] = await Promise.all([
    fetchJson(`${ASSETS_BASE}/en_us.json`),
    fetchJson(`${ASSETS_BASE}/ru_ru.json`),
  ])

  const enMaps = extractMaps(enJson)
  const ruMaps = extractMaps(ruJson)

  const header = `// Generated from official Mojang Minecraft ${MINECRAFT_VERSION} language files via minecraft-assets.\n` +
    `// Re-run via: node scripts/gen-minecraft-names.mjs\n` +
    `import type { Locale } from './types.ts'\n\n`

  const content =
    header +
    `export const MINECRAFT_ITEM_NAMES: Record<Locale, Record<string, string>> = {\n` +
    `  en: ${JSON.stringify(enMaps.items, null, 2)},\n` +
    `  ru: ${JSON.stringify(ruMaps.items, null, 2)},\n` +
    `}\n\n` +
    `export const MINECRAFT_ENCHANTMENT_NAMES: Record<Locale, Record<string, string>> = {\n` +
    `  en: ${JSON.stringify(enMaps.enchantments, null, 2)},\n` +
    `  ru: ${JSON.stringify(ruMaps.enchantments, null, 2)},\n` +
    `}\n`

  writeFileSync(OUT_FILE, content, 'utf8')
  console.log(
    `Generated ${OUT_FILE}: EN(${Object.keys(enMaps.items).length} items, ${Object.keys(enMaps.enchantments).length} enchants), ` +
    `RU(${Object.keys(ruMaps.items).length} items, ${Object.keys(ruMaps.enchantments).length} enchants)`,
  )
}

main().catch((err) => {
  console.error(err)
  process.exit(1)
})
