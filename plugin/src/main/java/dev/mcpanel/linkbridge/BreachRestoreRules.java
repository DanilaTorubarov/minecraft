package dev.mcpanel.linkbridge;



public final class BreachRestoreRules {
    public static boolean isTwoBlockTall(String materialName) {
        if (materialName == null) return false;
        return materialName.endsWith("_DOOR")
            || materialName.equals("TALL_GRASS")
            || materialName.equals("LARGE_FERN")
            || materialName.equals("TALL_SEAGRASS")
            || materialName.equals("SUNFLOWER")
            || materialName.equals("LILAC")
            || materialName.equals("ROSE_BUSH")
            || materialName.equals("PEONY")
            || materialName.equals("PITCHER_PLANT");
    }

    public static boolean leavesWaterWhenBroken(String materialName, boolean waterlogged) {
        return waterlogged || "ICE".equals(materialName) || "FROSTED_ICE".equals(materialName);
    }

    public static boolean isWallAttachable(String materialName) {
        if (materialName == null) return false;
        return materialName.contains("WALL_TORCH")
            || materialName.contains("WALL_SIGN")
            || materialName.contains("WALL_BANNER")
            || materialName.equals("LADDER")
            || materialName.equals("LEVER")
            || materialName.endsWith("_BUTTON")
            || materialName.equals("TRIPWIRE_HOOK")
            || materialName.equals("VINE")
            || materialName.equals("COCOA");
    }

    public static boolean isGravityBlock(String materialName) {
        if (materialName == null) return false;
        return materialName.contains("ANVIL")
            || materialName.equals("SAND")
            || materialName.equals("RED_SAND")
            || materialName.equals("GRAVEL")
            || materialName.equals("SUSPICIOUS_SAND")
            || materialName.equals("SUSPICIOUS_GRAVEL")
            || materialName.endsWith("_CONCRETE_POWDER")
            || materialName.equals("DRAGON_EGG")
            || materialName.equals("SCAFFOLDING")
            || materialName.equals("POINTED_DRIPSTONE");
    }

    public static boolean isSupportedAboveCandidate(String materialName, boolean isSolid) {
        if (materialName == null) return false;
        if (!isSolid) return true;
        return isGravityBlock(materialName)
            || materialName.endsWith("_DOOR")
            || materialName.endsWith("_BED")
            || materialName.endsWith("_CARPET")
            || materialName.contains("TORCH")
            || materialName.contains("LANTERN")
            || materialName.contains("RAIL")
            || materialName.contains("SIGN")
            || materialName.endsWith("_PLATE")
            || materialName.endsWith("_BUTTON")
            || materialName.contains("REDSTONE")
            || materialName.contains("FLOWER")
            || materialName.contains("SAPLING")
            || materialName.contains("POT")
            || materialName.equals("BELL")
            || materialName.equals("GRINDSTONE")
            || materialName.contains("CAMPFIRE")
            || materialName.equals("CAKE")
            || materialName.contains("CANDLE")
            || materialName.equals("CACTUS")
            || materialName.equals("SUGAR_CANE")
            || materialName.equals("BAMBOO")
            || materialName.contains("BANNER")
            || isTwoBlockTall(materialName);
    }

    public static int restorePassPriority(String materialName, boolean isSolid) {
        if (materialName == null) return 0;
        if (isGravityBlock(materialName)
            || materialName.endsWith("_DOOR")
            || materialName.endsWith("_BED")
            || isTwoBlockTall(materialName)
            || isWallAttachable(materialName)
            || !isSolid) {
            return 1;
        }
        return 0;
    }

    public static int[] partnerOffset(String partName, String facingName) {
        if (partName == null) return new int[] { 0, 0, 0 };
        if (partName.equals("TOP")) return new int[] { 0, -1, 0 };
        if (partName.equals("BOTTOM")) return new int[] { 0, 1, 0 };
        int dx = 0;
        int dz = 0;
        if ("NORTH".equals(facingName)) dz = -1;
        else if ("SOUTH".equals(facingName)) dz = 1;
        else if ("WEST".equals(facingName)) dx = -1;
        else if ("EAST".equals(facingName)) dx = 1;
        if (partName.equals("FOOT")) return new int[] { dx, 0, dz };
        if (partName.equals("HEAD")) return new int[] { -dx, 0, -dz };
        return new int[] { 0, 0, 0 };
    }
}
