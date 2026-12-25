package dev.mcpanel.linkbridge;



public final class PickaxeRules {
    public static long requiredReserve(int tier) {
        long[] reserves = ServerRules.current().pickaxeReserves();
        return reserves[Math.max(1, Math.min(reserves.length, tier)) - 1];
    }

    public static long pickaxePrice(int tier) {
        long[] prices = ServerRules.current().pickaxePrices();
        return tier >= 1 && tier <= prices.length ? prices[tier - 1] : -1L;
    }

    public static String pickaxeName(int tier) {
        return pickaxeName(tier, true);
    }

    public static String pickaxeName(int tier, boolean en) {
        if (!en) {
            return switch (tier) {
                case 1 -> "Кирка старателя 1 ур.";
                case 2 -> "Кирка старателя 2 ур.";
                case 3 -> "Кирка старателя 3 ур.";
                case 4 -> "Кирка старателя 4 ур.";
                default -> "Кирка старателя";
            };
        }
        return switch (tier) {
            case 1 -> "Apprentice Prospector Pickaxe";
            case 2 -> "Surveyor Prospector Pickaxe";
            case 3 -> "Excavator Prospector Pickaxe";
            case 4 -> "Master Core Drill";
            default -> "Prospector Pickaxe";
        };
    }

    public static boolean canMineTier(int pickaxeTier, int oreTier) {
        if (oreTier <= 0) return true;
        return pickaxeTier >= oreTier;
    }

    /** Whether an item entity removed for this reason (EntityRemoveEvent.Cause) no longer exists
     * anywhere. A pickup, a merge or an unloaded chunk keeps the item. */
    static boolean goneForGood(String removeCause) {
        return switch (removeCause) {
            case "DEATH", "DESPAWN", "EXPLODE", "OUT_OF_WORLD" -> true;
            default -> false;
        };
    }

    public static boolean canUseInWorld(int pickaxeTier, String worldName) {
        if (pickaxeTier <= 0) return true;
        return "mine_world".equals(worldName);
    }
}
