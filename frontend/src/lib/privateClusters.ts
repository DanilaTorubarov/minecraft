import type { PrivateBlockView } from './api.ts'
import type { Locale } from './i18n.ts'
import { zoneChunks, type GameRules } from './rules.ts'

export interface PrivateClusterSummary {
  primaryIndex: number
  coreIndices: number[]
  world: string
  totalFuelSeconds: number
  maxRadius: number
  maxSize: number
}

export function groupPrivateClusters(blocks: readonly PrivateBlockView[]): PrivateClusterSummary[] {
  const placed = blocks
    .filter((b) => b.placed)
    .slice()
    .sort((a, b) => a.block_index - b.block_index)

  const byWorld = new Map<string, PrivateBlockView[]>()
  for (const b of placed) {
    const list = byWorld.get(b.world) ?? []
    list.push(b)
    byWorld.set(b.world, list)
  }

  const clusters: PrivateClusterSummary[] = []
  for (const [world, group] of byWorld.entries()) {
    const visited = new Array<boolean>(group.length).fill(false)
    for (let i = 0; i < group.length; i++) {
      if (visited[i]) continue
      const comp: PrivateBlockView[] = []
      const queue = [i]
      visited[i] = true
      while (queue.length > 0) {
        const cur = queue.shift()!
        const a = group[cur]
        comp.push(a)
        const rangeA = Math.max(8, a.radius)
        for (let j = 0; j < group.length; j++) {
          if (visited[j]) continue
          const b = group[j]
          const rangeB = Math.max(8, b.radius)
          const chebyshev = Math.max(Math.abs(a.x - b.x), Math.abs(a.z - b.z))
          if (chebyshev <= rangeA + rangeB) {
            visited[j] = true
            queue.push(j)
          }
        }
      }
      comp.sort((a, b) => a.block_index - b.block_index)
      const primary = comp[0]
      let totalFuel = 0
      let maxRadius = primary.effective_radius ?? primary.radius
      let maxSize = primary.effective_size ?? primary.size
      for (const c of comp) {
        totalFuel += Math.max(0, c.fuel_seconds)
        const rad = c.effective_radius ?? c.radius
        const sz = c.effective_size ?? c.size
        if (rad > maxRadius) maxRadius = rad
        if (sz > maxSize) maxSize = sz
      }
      clusters.push({
        primaryIndex: primary.block_index,
        coreIndices: comp.map((c) => c.block_index),
        world,
        totalFuelSeconds: totalFuel,
        maxRadius,
        maxSize,
      })
    }
  }

  return clusters.sort((a, b) => a.primaryIndex - b.primaryIndex)
}

export function findClusterForBlock(
  clusters: readonly PrivateClusterSummary[],
  blockIndex: number,
): PrivateClusterSummary | undefined {
  return clusters.find((c) => c.coreIndices.includes(blockIndex))
}

export function clusterExpansionHint(rules: GameRules | null, coreCount: number, locale: Locale = 'en'): string {
  const next = zoneChunks(rules, Math.min(3, coreCount + 1), 4)
  if (coreCount <= 1) {
    return locale === 'en'
      ? `Place Core #2 adjacent to expand this cluster up to ${next} chunks with shared fuel.`
      : `Поставьте ядро №2 рядом, чтобы расширить этот кластер до ${next} чанков с общим топливом.`
  }
  if (coreCount === 2) {
    return locale === 'en'
      ? `Place Core #3 adjacent to unlock the maximum ${next} chunks cluster footprint.`
      : `Поставьте ядро №3 рядом, чтобы открыть максимальную территорию кластера ${next} чанков.`
  }
  return locale === 'en'
    ? `Maximum 3-core cluster active — fuel is shared seamlessly across up to ${next} chunks.`
    : `Максимальный кластер из 3 ядер активен — топливо общее на всю зону до ${next} чанков.`
}
