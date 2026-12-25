package dev.mcpanel.linkbridge;

import java.util.ArrayList;
import java.util.HashMap;
import java.util.Comparator;
import java.util.List;
import java.util.Map;
import java.util.UUID;

public final class PrivateClusterRules {
    public static List<PlacedPrivateBlock> recomputeClusters(java.util.Collection<PlacedPrivateBlock> allBlocks) {
        Map<String, List<PlacedPrivateBlock>> byOwnerWorld = new HashMap<>();
        for (PlacedPrivateBlock pb : allBlocks) {
            if (pb == null || !pb.placed) continue;
            byOwnerWorld.computeIfAbsent(pb.ownerUuid + ":" + pb.world, k -> new ArrayList<>()).add(pb);
        }

        List<PlacedPrivateBlock> changed = new ArrayList<>();
        for (List<PlacedPrivateBlock> group : byOwnerWorld.values()) {
            group.sort(Comparator.comparingInt(c -> c.blockIndex));
            int n = group.size();
            boolean[] visited = new boolean[n];
            for (int i = 0; i < n; i++) {
                if (visited[i]) continue;
                List<PlacedPrivateBlock> comp = new ArrayList<>();
                java.util.ArrayDeque<Integer> queue = new java.util.ArrayDeque<>();
                queue.add(i);
                visited[i] = true;
                while (!queue.isEmpty()) {
                    int cur = queue.poll();
                    PlacedPrivateBlock a = group.get(cur);
                    comp.add(a);
                    int rangeA = Math.max(8, Math.max(a.radius, a.dbLoadedRadius));
                    for (int j = 0; j < n; j++) {
                        if (visited[j]) continue;
                        PlacedPrivateBlock b = group.get(j);
                        int rangeB = Math.max(8, Math.max(b.radius, b.dbLoadedRadius));
                        int chebyshev = Math.max(Math.abs(a.x - b.x), Math.abs(a.z - b.z));
                        if (chebyshev <= rangeA + rangeB) {
                            visited[j] = true;
                            queue.add(j);
                        }
                    }
                }

                comp.sort(Comparator.comparingInt(c -> c.blockIndex));
                PlacedPrivateBlock primary = comp.get(0);
                int coreCount = Math.min(3, comp.size());

                boolean primaryChanged = primary.clusterCoreCount != coreCount || !primary.isClusterPrimary;
                int prevRadius = primary.radius;

                for (int k = 1; k < comp.size(); k++) {
                    PlacedPrivateBlock sec = comp.get(k);
                    if (sec.totalFuelSeconds() > 0) {
                        if (sec.tier1Seconds > 0) primary.tier1Seconds = Math.min(FuelRules.maxStoredFuel(), primary.tier1Seconds + sec.tier1Seconds);
                        if (sec.tier2Seconds > 0) primary.tier2Seconds = Math.min(FuelRules.maxStoredFuel(), primary.tier2Seconds + sec.tier2Seconds);
                        if (sec.tier3Seconds > 0) primary.tier3Seconds = Math.min(FuelRules.maxStoredFuel(), primary.tier3Seconds + sec.tier3Seconds);
                        if (sec.tier4Seconds > 0) primary.tier4Seconds = Math.min(FuelRules.maxStoredFuel(), primary.tier4Seconds + sec.tier4Seconds);
                        sec.tier1Seconds = 0L;
                        sec.tier2Seconds = 0L;
                        sec.tier3Seconds = 0L;
                        sec.tier4Seconds = 0L;
                        primaryChanged = true;
                        changed.add(sec);
                    }
                    int secPrevRadius = sec.radius;
                    sec.isClusterPrimary = false;
                    sec.clusterCoreCount = coreCount;
                    sec.clusterPrimary = primary;
                    sec.updateComputedRadius();
                    sec.dbLoadedRadius = sec.radius;
                    if (sec.radius != secPrevRadius && !changed.contains(sec)) {
                        changed.add(sec);
                    }
                }

                primary.isClusterPrimary = true;
                primary.clusterCoreCount = coreCount;
                primary.clusterPrimary = primary;
                primary.updateComputedRadius();
                primary.dbLoadedRadius = primary.radius;
                if (primaryChanged || primary.radius != prevRadius) {
                    if (!changed.contains(primary)) changed.add(primary);
                }
            }
        }
        return changed;
    }

    public static PlacedPrivateBlock preparePrimaryDismantle(PlacedPrivateBlock core, java.util.Collection<PlacedPrivateBlock> allBlocks) {
        if (core == null || !core.isClusterPrimary) return null;
        PlacedPrivateBlock nextPrimary = allBlocks.stream()
            .filter(pb -> pb != null && pb != core && pb.placed && pb.clusterPrimary == core)
            .min(Comparator.comparingInt(pb -> pb.blockIndex))
            .orElse(null);
        if (nextPrimary != null) {
            nextPrimary.isClusterPrimary = true;
            nextPrimary.dbLoadedRadius = Math.max(nextPrimary.dbLoadedRadius, core.radius);
            if (core.totalFuelSeconds() > 0) {
                nextPrimary.tier1Seconds = core.tier1Seconds;
                nextPrimary.tier2Seconds = core.tier2Seconds;
                nextPrimary.tier3Seconds = core.tier3Seconds;
                nextPrimary.tier4Seconds = core.tier4Seconds;
                core.tier1Seconds = 0L;
                core.tier2Seconds = 0L;
                core.tier3Seconds = 0L;
                core.tier4Seconds = 0L;
            }
            nextPrimary.updateComputedRadius();
        }
        return nextPrimary;
    }

    public static PlacedPrivateBlock resolveProtectingBlock(
            java.util.Collection<PlacedPrivateBlock> allBlocks,
            String world,
            int x,
            int z,
            java.util.function.BiPredicate<UUID, UUID> clanChecker) {
        if (allBlocks == null || world == null) return null;

        PlacedPrivateBlock dormantBufferMatch = null;
        int dormantBufferDist = Integer.MAX_VALUE;
        for (PlacedPrivateBlock pb : allBlocks) {
            if (pb == null || !pb.placed || !world.equals(pb.world)) continue;
            if (PrivateRules.isInsideDormantCoreBuffer(x, z, pb.x, pb.z)) {
                int dist = Math.max(Math.abs(x - pb.x), Math.abs(z - pb.z));
                if (dormantBufferMatch == null
                        || dist < dormantBufferDist
                        || (dist == dormantBufferDist && pb.blockIndex < dormantBufferMatch.blockIndex)) {
                    dormantBufferMatch = pb;
                    dormantBufferDist = dist;
                }
            }
        }
        if (dormantBufferMatch != null) {
            return dormantBufferMatch.effectivePrimary();
        }

        PlacedPrivateBlock bestCandidate = null;
        int bestDist = Integer.MAX_VALUE;
        for (PlacedPrivateBlock pb : allBlocks) {
            if (pb == null || !pb.placed || !world.equals(pb.world)) continue;
            PlacedPrivateBlock primary = pb.effectivePrimary();
            if (primary.fuelSeconds <= 0) continue;
            int effRadius = Math.max(8, primary.radius);
            if (!PrivateRules.isInside(x, z, pb.x, pb.z, effRadius)) continue;
            int dist = Math.max(Math.abs(x - pb.x), Math.abs(z - pb.z));

            boolean blockedByDormantHome = false;
            for (PlacedPrivateBlock dormant : allBlocks) {
                if (dormant == null || !dormant.placed || !world.equals(dormant.world)) continue;
                PlacedPrivateBlock dormantPrimary = dormant.effectivePrimary();
                if (dormantPrimary.fuelSeconds > 0) continue;
                if (dormant.ownerUuid.equals(pb.ownerUuid)
                        || (clanChecker != null && clanChecker.test(dormant.ownerUuid, pb.ownerUuid))) {
                    continue;
                }
                if (PrivateRules.isInside(x, z, dormant.x, dormant.z, 8)) {
                    int dDist = Math.max(Math.abs(x - dormant.x), Math.abs(z - dormant.z));
                    if (dDist < dist) {
                        blockedByDormantHome = true;
                        break;
                    }
                }
            }
            if (blockedByDormantHome) continue;

            if (bestCandidate == null
                    || dist < bestDist
                    || (dist == bestDist && pb.blockIndex < bestCandidate.blockIndex)
                    || (dist == bestDist && pb.blockIndex == bestCandidate.blockIndex
                        && String.valueOf(pb.id).compareTo(String.valueOf(bestCandidate.id)) < 0)) {
                bestCandidate = pb;
                bestDist = dist;
            }
        }
        return bestCandidate != null ? bestCandidate.effectivePrimary() : null;
    }
}
