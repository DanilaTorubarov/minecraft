import { describe, it } from 'node:test'
import assert from 'node:assert/strict'
import {
  clusterExpansionHint,
  clusterTierChunks,
  findClusterForBlock,
  groupPrivateClusters,
} from '../src/lib/privateClusters.ts'
import type { PrivateBlockView } from '../src/lib/api.ts'

function makeBlock(
  index: number,
  world: string,
  x: number,
  z: number,
  radius: number,
  fuelSeconds: number,
  placed = true,
): PrivateBlockView {
  return {
    id: `core-${index}`,
    block_index: index,
    world,
    x,
    y: 64,
    z,
    placed,
    radius,
    size: radius * 2,
    fuel_seconds: fuelSeconds,
    fuel_tier: 1,
    members: [],
    updated_at: '2026-12-08T00:00:00Z',
  }
}

describe('private cluster grouping helpers', () => {
  it('groups overlapping cores in the same world and sums shared fuel', () => {
    const b1 = makeBlock(1, 'world', 0, 0, 16, 3600)
    const b2 = makeBlock(2, 'world', 20, 10, 8, 7200)
    const clusters = groupPrivateClusters([b2, b1])
    assert.equal(clusters.length, 1)
    assert.deepEqual(clusters[0].coreIndices, [1, 2])
    assert.equal(clusters[0].primaryIndex, 1)
    assert.equal(clusters[0].totalFuelSeconds, 10800)
    assert.equal(clusters[0].maxSize, 32)
  })

  it('never merges cores in different worlds or outside cluster range', () => {
    const b1 = makeBlock(1, 'world', 0, 0, 16, 3600)
    const b2 = makeBlock(2, 'world_nether', 0, 0, 16, 1800)
    const b3 = makeBlock(3, 'world', 500, 500, 8, 900)
    const clusters = groupPrivateClusters([b1, b2, b3])
    assert.equal(clusters.length, 3)
  })

  it('returns helpful expansion hints per cluster core count', () => {
    assert.match(clusterExpansionHint(1), /Core #2/)
    assert.match(clusterExpansionHint(2), /Core #3/)
    assert.match(clusterExpansionHint(3), /30×30 chunks/)
  })

  it('merges touching adjacent 16x16 cores and finds cluster metadata by block index', () => {
    const b1 = makeBlock(1, 'world', 0, 0, 8, 7200)
    const b2 = makeBlock(2, 'world', 16, 0, 8, 0)
    const clusters = groupPrivateClusters([b1, b2])
    assert.equal(clusters.length, 1)
    assert.deepEqual(clusters[0].coreIndices, [1, 2])
    const found = findClusterForBlock(clusters, 2)
    assert.ok(found)
    assert.equal(found.primaryIndex, 1)
    assert.equal(found.totalFuelSeconds, 7200)
  })

  it('maps tier chunk labels per cluster core count', () => {
    assert.equal(clusterTierChunks(1, 1), '1×1')
    assert.equal(clusterTierChunks(1, 4), '6×6')
    assert.equal(clusterTierChunks(2, 2), '8×8')
    assert.equal(clusterTierChunks(3, 4), '30×30')
  })
})
