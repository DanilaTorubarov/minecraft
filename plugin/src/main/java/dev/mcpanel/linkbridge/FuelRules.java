package dev.mcpanel.linkbridge;

import java.util.Locale;

public final class FuelRules {
    public static long maxStoredFuel() { return ServerRules.current().maxStoredFuel(); }

    public static long fuelDuration(int tier) {
        long[] seconds = ServerRules.current().crystalSeconds();
        return tier >= 1 && tier <= seconds.length ? seconds[tier - 1] : 0L;
    }

    public static long fuelHours(int tier) { return fuelDuration(tier) / 3600L; }

    public static boolean isInsideRenderedMap(String world, int x, int z) {
        return "world".equals(world) && Math.abs(x) <= 1000 && Math.abs(z) <= 1000;
    }

    public static int fuelRadius(int coreCount, int tier) {
        return fuelRadius(coreCount, tier, true);
    }

    public static int fuelRadius(int coreCount, int tier, boolean insideRenderedMap) {
        ServerRules rules = ServerRules.current();
        long[][] radii = insideRenderedMap ? rules.radiusOnMap() : rules.radiusOffMap();
        long[] row = radii[Math.max(1, Math.min(radii.length, coreCount)) - 1];
        return (int) row[tier >= 1 && tier <= row.length ? tier - 1 : 0];
    }

    public static int fuelRadius(int tier) {
        return fuelRadius(1, tier);
    }

    public static int calculateNewTier(int currentTier, int crystalTier) {
        return Math.max(1, Math.max(currentTier, crystalTier));
    }

    public static long calculateNewFuel(long currentFuelSeconds, int crystalTier) {
        return Math.min(maxStoredFuel(), Math.max(0L, currentFuelSeconds) + fuelDuration(crystalTier));
    }

    public static int oreTier(String materialName) {
        if (materialName == null) return 0;
        if (materialName.contains("COPPER")) return 1;
        if (materialName.contains("LAPIS")) return 2;
        if (materialName.contains("REDSTONE")) return 3;
        if (materialName.contains("AMETHYST") || materialName.contains("EMERALD") || materialName.contains("ECHO")) return 4;
        return 0;
    }

    public static boolean isNonFuelOre(String materialName) {
        if (materialName == null) return false;
        String name = materialName.toUpperCase(Locale.ROOT);
        if (name.contains("COPPER") || name.contains("LAPIS") || name.contains("REDSTONE")
            || name.contains("EMERALD") || name.contains("AMETHYST") || name.contains("ECHO")) {
            return false;
        }
        return name.contains("COAL")
            || name.contains("IRON")
            || name.contains("GOLD")
            || name.contains("DIAMOND")
            || name.contains("NETHERITE")
            || name.contains("QUARTZ")
            || name.contains("DEBRIS");
    }
}
