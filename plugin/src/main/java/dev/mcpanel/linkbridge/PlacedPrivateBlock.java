package dev.mcpanel.linkbridge;

import java.util.List;
import java.util.UUID;
import java.util.concurrent.CopyOnWriteArrayList;
import java.util.concurrent.atomic.AtomicLong;

public final class PlacedPrivateBlock {
    public String id;
    public UUID ownerUuid;
    public String ownerName;
    public int blockIndex;
    public String world;
    public int x;
    public int y;
    public int z;
    public boolean placed;
    public int radius;
    public long fuelSeconds;
    public int fuelTier;
    public long tier1Seconds;
    public long tier2Seconds;
    public long tier3Seconds;
    public long tier4Seconds;
    public volatile int dbLoadedRadius;
    public volatile int clusterCoreCount = 1;
    public volatile boolean isClusterPrimary = true;
    public volatile PlacedPrivateBlock clusterPrimary = this;
    public volatile long lastSyncedDbFuel;
    public final AtomicLong mutationGen = new AtomicLong(0L);
    public volatile long pendingBurnT1 = 0L;
    public volatile long pendingBurnT2 = 0L;
    public volatile long pendingBurnT3 = 0L;
    public volatile long pendingBurnT4 = 0L;
    public volatile boolean clanCanBuild = false;
    public volatile boolean clanCanContainers = false;
    public List<UUID> members = new CopyOnWriteArrayList<>();

    public PlacedPrivateBlock(String id, UUID ownerUuid, String ownerName, int blockIndex,
                              String world, int x, int y, int z, boolean placed,
                              int radius, long fuelSeconds, int fuelTier,
                              long tier1Seconds, long tier2Seconds, long tier3Seconds, long tier4Seconds,
                              List<UUID> members) {
        this.id = id;
        this.ownerUuid = ownerUuid;
        this.ownerName = ownerName;
        this.blockIndex = blockIndex;
        this.world = world;
        this.x = x;
        this.y = y;
        this.z = z;
        this.placed = placed;
        this.dbLoadedRadius = Math.max(8, radius);
        this.tier1Seconds = Math.max(0L, tier1Seconds);
        this.tier2Seconds = Math.max(0L, tier2Seconds);
        this.tier3Seconds = Math.max(0L, tier3Seconds);
        this.tier4Seconds = Math.max(0L, tier4Seconds);
        if (this.tier1Seconds == 0 && this.tier2Seconds == 0 && this.tier3Seconds == 0 && this.tier4Seconds == 0 && fuelSeconds > 0) {
            switch (fuelTier) {
                case 1 -> this.tier1Seconds = fuelSeconds;
                case 2 -> this.tier2Seconds = fuelSeconds;
                case 3 -> this.tier3Seconds = fuelSeconds;
                case 4 -> this.tier4Seconds = fuelSeconds;
                default -> this.tier1Seconds = fuelSeconds;
            }
        }
        updateComputedRadius();
        this.lastSyncedDbFuel = this.fuelSeconds;
        if (members != null) this.members.addAll(members);
    }

    public PlacedPrivateBlock(String id, UUID ownerUuid, String ownerName, int blockIndex,
                              String world, int x, int y, int z, boolean placed,
                              int radius, long fuelSeconds, int fuelTier, List<UUID> members) {
        this(id, ownerUuid, ownerName, blockIndex, world, x, y, z, placed, radius,
             fuelSeconds, fuelTier,
             fuelTier == 1 ? fuelSeconds : 0L,
             fuelTier == 2 ? fuelSeconds : 0L,
             fuelTier == 3 ? fuelSeconds : 0L,
             fuelTier == 4 ? fuelSeconds : 0L,
             members);
    }

    public long totalFuelSeconds() {
        return tier1Seconds + tier2Seconds + tier3Seconds + tier4Seconds;
    }

    public int activeTier() {
        if (tier4Seconds > 0) return 4;
        if (tier3Seconds > 0) return 3;
        if (tier2Seconds > 0) return 2;
        if (tier1Seconds > 0) return 1;
        return 1;
    }

    public long getTierSeconds(int tier) {
        return switch (tier) {
            case 1 -> tier1Seconds;
            case 2 -> tier2Seconds;
            case 3 -> tier3Seconds;
            case 4 -> tier4Seconds;
            default -> 0L;
        };
    }

    public PlacedPrivateBlock effectivePrimary() {
        return clusterPrimary != null ? clusterPrimary : this;
    }

    public long effectiveFuelSeconds() {
        return effectivePrimary().fuelSeconds;
    }

    public int effectiveRadius() {
        return effectivePrimary().radius;
    }

    public boolean canDepositCrystal(int tier) {
        return FuelRules.fuelDuration(tier) > 0 && getTierSeconds(tier) < FuelRules.maxStoredFuel();
    }

    public void updateComputedRadius() {
        this.fuelTier = activeTier();
        this.fuelSeconds = totalFuelSeconds();
        boolean inMap = FuelRules.isInsideRenderedMap(this.world, this.x, this.z);
        this.radius = this.isClusterPrimary
            ? FuelRules.fuelRadius(this.clusterCoreCount, this.fuelTier, inMap)
            : FuelRules.fuelRadius(1, this.fuelTier, inMap);
    }

    public void tickSecond() {
        if (tier4Seconds > 0) {
            tier4Seconds--;
            pendingBurnT4++;
        } else if (tier3Seconds > 0) {
            tier3Seconds--;
            pendingBurnT3++;
        } else if (tier2Seconds > 0) {
            tier2Seconds--;
            pendingBurnT2++;
        } else if (tier1Seconds > 0) {
            tier1Seconds--;
            pendingBurnT1++;
        }
        updateComputedRadius();
    }

    public void addFuel(int tier, long seconds) {
        switch (tier) {
            case 1 -> tier1Seconds = Math.min(FuelRules.maxStoredFuel(), Math.max(0L, tier1Seconds + seconds));
            case 2 -> tier2Seconds = Math.min(FuelRules.maxStoredFuel(), Math.max(0L, tier2Seconds + seconds));
            case 3 -> tier3Seconds = Math.min(FuelRules.maxStoredFuel(), Math.max(0L, tier3Seconds + seconds));
            case 4 -> tier4Seconds = Math.min(FuelRules.maxStoredFuel(), Math.max(0L, tier4Seconds + seconds));
        }
        updateComputedRadius();
    }

    public boolean withdrawFuel(int tier, int crystalCount) {
        long duration = FuelRules.fuelDuration(tier);
        long needed = duration * crystalCount;
        long current = getTierSeconds(tier);
        if (current < needed || needed <= 0) return false;
        switch (tier) {
            case 1 -> tier1Seconds -= needed;
            case 2 -> tier2Seconds -= needed;
            case 3 -> tier3Seconds -= needed;
            case 4 -> tier4Seconds -= needed;
        }
        updateComputedRadius();
        return true;
    }
}
