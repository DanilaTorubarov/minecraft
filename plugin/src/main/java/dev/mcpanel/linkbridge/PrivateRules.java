package dev.mcpanel.linkbridge;

import java.util.List;
import java.util.UUID;

public final class PrivateRules {
    public static long requiredReserve(int blockIndex) {
        long[] reserves = ServerRules.current().privateReserves();
        return reserves[Math.max(1, Math.min(reserves.length, blockIndex)) - 1];
    }

    public static long nextBlockPrice(int currentCount) {
        long[] prices = ServerRules.current().privatePrices();
        if (currentCount < 0 || currentCount >= prices.length) return -1L;
        return prices[currentCount];
    }

    public static int radiusToSize(int radius) {
        return Math.max(16, radius * 2);
    }

    public static int radiusToChunks(int radius) {
        return Math.max(1, (radius * 2) / 16);
    }

    public static int sizeToRadius(int size) {
        return Math.max(8, size / 2);
    }

    public static int minCoord(int center, int radius) {
        int r = Math.max(1, radius);
        return center - r + 1;
    }

    public static int maxCoord(int center, int radius) {
        int r = Math.max(1, radius);
        return center + r;
    }

    public static boolean isInside(int x, int z, int coreX, int coreZ, int radius) {
        if (radius <= 0) return x == coreX && z == coreZ;
        return x >= minCoord(coreX, radius) && x <= maxCoord(coreX, radius)
            && z >= minCoord(coreZ, radius) && z <= maxCoord(coreZ, radius);
    }

    /** Rough time left for the web map, for example "1 d 3 h" or "12 min". */
    static String timeLeft(long seconds, boolean english) {
        long minutes = Math.max(1, seconds / 60);
        long days = minutes / 1440, hours = minutes / 60 % 24;
        String d = english ? " d" : " д", h = english ? " h" : " ч", m = english ? " min" : " мин";
        if (days > 0) return days + d + (hours > 0 ? " " + hours + h : "");
        if (hours > 0) return hours + h + (minutes % 60 > 0 ? " " + minutes % 60 + m : "");
        return minutes + m;
    }

    /** The spawn is the square from -SPAWN_RADIUS to SPAWN_RADIUS around 0, 0. */
    static final int SPAWN_RADIUS = 120;

    /** A core whose basic zone reaches the spawn cannot be placed. A zone that fuel makes
     * larger later just stops at the spawn: see {@code PrivateBlocks.getProtectingBlock}. */
    static boolean zoneTouchesSpawn(int coreX, int coreZ, int radius) {
        return minCoord(coreX, radius) <= SPAWN_RADIUS && maxCoord(coreX, radius) >= -SPAWN_RADIUS
            && minCoord(coreZ, radius) <= SPAWN_RADIUS && maxCoord(coreZ, radius) >= -SPAWN_RADIUS;
    }

    public static boolean isInsideDormantCoreBuffer(int x, int z, int coreX, int coreZ) {
        return Math.abs(x - coreX) <= 1 && Math.abs(z - coreZ) <= 1;
    }

    public static boolean zonesOverlap(int ax, int az, int radiusA, int bx, int bz, int radiusB) {
        int aMinX = minCoord(ax, radiusA);
        int aMaxX = maxCoord(ax, radiusA);
        int aMinZ = minCoord(az, radiusA);
        int aMaxZ = maxCoord(az, radiusA);
        int bMinX = minCoord(bx, radiusB);
        int bMaxX = maxCoord(bx, radiusB);
        int bMinZ = minCoord(bz, radiusB);
        int bMaxZ = maxCoord(bz, radiusB);
        return aMinX <= bMaxX && aMaxX >= bMinX && aMinZ <= bMaxZ && aMaxZ >= bMinZ;
    }

    public static boolean canAccess(UUID player, UUID owner, List<UUID> members) {
        if (player == null || owner == null) return false;
        if (player.equals(owner)) return true;
        return members != null && members.contains(player);
    }

    public static boolean canExplosionDamageZone(UUID triggerPlayer, UUID owner, List<UUID> members) {
        return canAccess(triggerPlayer, owner, members);
    }

    public static boolean canOpenInRaid(String materialName) {
        if (materialName == null) return false;
        return materialName.contains("CHEST")
            || materialName.contains("BARREL")
            || materialName.contains("SHULKER_BOX");
    }

    public static boolean isDoorOrSwitch(String materialName) {
        if (materialName == null) return false;
        return materialName.contains("DOOR")
            || materialName.contains("TRAPDOOR")
            || materialName.contains("GATE")
            || materialName.contains("BUTTON")
            || materialName.contains("LEVER");
    }

    public static boolean isIndestructibleCoreMaterial(String materialName) {
        if (materialName == null) return false;
        return materialName.equals("BEDROCK")
            || materialName.equals("LODESTONE")
            || materialName.equals("BARRIER")
            || materialName.equals("COMMAND_BLOCK")
            || materialName.equals("CHAIN_COMMAND_BLOCK")
            || materialName.equals("REPEATING_COMMAND_BLOCK")
            || materialName.equals("END_PORTAL_FRAME")
            || materialName.equals("STRUCTURE_BLOCK")
            || materialName.equals("STRUCTURE_VOID")
            || materialName.equals("JIGSAW")
            || materialName.equals("LIGHT")
            || materialName.equals("REINFORCED_DEEPSLATE");
    }

    public static boolean isRaidLootContainer(String materialName) {
        if (materialName == null) return false;
        if (materialName.equals("ENDER_CHEST")) return false;
        return materialName.contains("CHEST")
            || materialName.contains("BARREL")
            || materialName.contains("SHULKER_BOX")
            || materialName.contains("HOPPER")
            || materialName.contains("FURNACE")
            || materialName.contains("SMOKER")
            || materialName.contains("DROPPER")
            || materialName.contains("DISPENSER")
            || materialName.equals("BREWING_STAND")
            || materialName.equals("CRAFTER")
            || materialName.equals("CHISELED_BOOKSHELF")
            || materialName.equals("JUKEBOX")
            || materialName.equals("LECTERN")
            || materialName.equals("DECORATED_POT");
    }

    public static boolean isHighBlastRaidBreakable(String materialName) {
        if (materialName == null) return false;
        return materialName.equals("OBSIDIAN")
            || materialName.equals("CRYING_OBSIDIAN")
            || materialName.equals("ANCIENT_DEBRIS")
            || materialName.equals("RESPAWN_ANCHOR")
            || materialName.equals("ENCHANTING_TABLE")
            || materialName.equals("ENDER_CHEST")
            || materialName.equals("NETHERITE_BLOCK")
            || materialName.endsWith("ANVIL");
    }

    public static boolean isProtectedContainerOrCore(String materialName) {
        if (materialName == null) return false;
        return isIndestructibleCoreMaterial(materialName) || isRaidLootContainer(materialName);
    }

    public static boolean isProtectedInteractable(String materialName) {
        if (materialName == null) return false;
        return canOpenInRaid(materialName)
            || isDoorOrSwitch(materialName)
            || materialName.contains("FURNACE")
            || materialName.contains("SMOKER")
            || materialName.contains("HOPPER");
    }

    public static boolean canTntDamageBlock(String materialName, boolean isMember, boolean isRaidTnt, boolean isZoneUnderRaid) {
        if (!isRaidTnt || !isZoneUnderRaid) {
            return false;
        }
        return !isIndestructibleCoreMaterial(materialName);
    }

    public static boolean canStrangerInteract(String materialName, boolean isZoneUnderRaid) {
        if (isDoorOrSwitch(materialName)) return true;
        if (isZoneUnderRaid && canOpenInRaid(materialName)) return true;
        return !isProtectedInteractable(materialName);
    }

    public static boolean canPlaceRaidTnt(boolean inPrivateZone, boolean isZoneMember, boolean isZoneUnderRaid) {
        return inPrivateZone && !isZoneMember && isZoneUnderRaid;
    }

    public static boolean canStrangerPlaceRaidBlock(String materialName) {
        if (materialName == null || materialName.isBlank()) return false;
        return !materialName.equals("TNT") && !isIndestructibleCoreMaterial(materialName);
    }

    public static int[] nearestOutsidePoint(int px, int pz, int coreX, int coreZ, int radius, int margin) {
        int safeMargin = Math.max(1, margin);
        int minX = minCoord(coreX, radius);
        int maxX = maxCoord(coreX, radius);
        int minZ = minCoord(coreZ, radius);
        int maxZ = maxCoord(coreZ, radius);

        int clampedX = Math.max(minX, Math.min(maxX, px));
        int clampedZ = Math.max(minZ, Math.min(maxZ, pz));

        int dWest = Math.abs(px - minX);
        int dEast = Math.abs(maxX - px);
        int dNorth = Math.abs(pz - minZ);
        int dSouth = Math.abs(maxZ - pz);

        int minDist = Math.min(Math.min(dWest, dEast), Math.min(dNorth, dSouth));
        if (minDist == dWest) {
            return new int[]{minX - safeMargin, clampedZ};
        } else if (minDist == dEast) {
            return new int[]{maxX + safeMargin, clampedZ};
        } else if (minDist == dNorth) {
            return new int[]{clampedX, minZ - safeMargin};
        } else {
            return new int[]{clampedX, maxZ + safeMargin};
        }
    }
}
