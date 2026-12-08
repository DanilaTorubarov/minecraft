import type { PrivateBlockView } from './api'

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
      let maxRadius = primary.radius
      let maxSize = primary.size
      for (const c of comp) {
        totalFuel += Math.max(0, c.fuel_seconds)
        if (c.radius > maxRadius) maxRadius = c.radius
        if (c.size > maxSize) maxSize = c.size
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

export function clusterExpansionHint(coreCount: number): string {
  if (coreCount <= 1) {
    return 'Place Core #2 adjacent to expand this cluster up to 24×24 chunks with shared fuel.'
  }
  if (coreCount === 2) {
    return 'Place Core #3 adjacent to unlock the maximum 30×30 chunks cluster footprint.'
  }
  return 'Maximum 3-core cluster active — fuel is shared seamlessly across up to 30×30 chunks.'
}
