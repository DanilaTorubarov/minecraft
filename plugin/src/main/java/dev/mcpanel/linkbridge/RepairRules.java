package dev.mcpanel.linkbridge;



public final class RepairRules {
    public static boolean isIronEquipment(String materialName) {
        if (materialName == null) return false;
        return materialName.startsWith("IRON_");
    }

    public static boolean isGoldenArmor(String materialName) {
        if (materialName == null) return false;
        return materialName.equals("GOLDEN_HELMET") || materialName.equals("GOLDEN_CHESTPLATE")
            || materialName.equals("GOLDEN_LEGGINGS") || materialName.equals("GOLDEN_BOOTS");
    }

    public static boolean isDiamondArmor(String materialName) {
        if (materialName == null) return false;
        return materialName.equals("DIAMOND_HELMET") || materialName.equals("DIAMOND_CHESTPLATE")
            || materialName.equals("DIAMOND_LEGGINGS") || materialName.equals("DIAMOND_BOOTS");
    }

    public static boolean isNetheriteArmor(String materialName) {
        if (materialName == null) return false;
        return materialName.equals("NETHERITE_HELMET") || materialName.equals("NETHERITE_CHESTPLATE")
            || materialName.equals("NETHERITE_LEGGINGS") || materialName.equals("NETHERITE_BOOTS");
    }

    public static boolean isRepairableMaterial(String materialName) {
        return isIronEquipment(materialName) || isGoldenArmor(materialName)
            || isDiamondArmor(materialName) || isNetheriteArmor(materialName);
    }

    public static Long unitPrice(String materialName) {
        if (isIronEquipment(materialName)) return ServerRules.current().repairIron();
        if (isGoldenArmor(materialName)) return ServerRules.current().repairGold();
        if (isDiamondArmor(materialName)) return ServerRules.current().repairDiamond();
        if (isNetheriteArmor(materialName)) return ServerRules.current().repairNetherite();
        return null;
    }
}
