package dev.mcpanel.linkbridge;

import java.util.List;

/** Pure-Java checks for raid TNT container protection and anvil/gravity restore rules. */
public final class RaidRestoreTest {
    private static void check(boolean value, String message) {
        if (!value) throw new AssertionError(message);
    }

    public static void runChecks() {
        ActiveBreach raid = new ActiveBreach("zone", 0L);
        BreachedBlock any = new BreachedBlock(null, null);
        check(raid.recordIfAbsent("world:1:2:3", any), "A block of the base is remembered");
        raid.raiderPlacedBlocks.put("world:4:5:6", new org.bukkit.Location(null, 4, 5, 6));
        check(!raid.recordIfAbsent("world:4:5:6", any), "Raider water is never restored as part of the base");
        check(BreachRestoreRules.leavesWaterWhenBroken("OAK_SLAB", true), "A waterlogged block leaves water");
        check(BreachRestoreRules.leavesWaterWhenBroken("ICE", false), "Ice leaves water");
        check(!BreachRestoreRules.leavesWaterWhenBroken("COBBLESTONE", false), "Cobblestone leaves nothing");
        List<String> protectedCores = List.of(
            "LODESTONE",
            "BEDROCK",
            "BARRIER",
            "COMMAND_BLOCK",
            "END_PORTAL_FRAME"
        );
        for (String mat : protectedCores) {
            check(
                PrivateRules.isIndestructibleCoreMaterial(mat),
                mat + " must be classified as indestructible core/admin material"
            );
            check(
                !PrivateRules.canTntDamageBlock(mat, false, true, true),
                "Raid TNT must NOT damage indestructible block " + mat
            );
            check(
                !PrivateRules.canStrangerPlaceRaidBlock(mat),
                "Stranger must NOT place indestructible block " + mat
            );
        }

        List<String> raidLootContainers = List.of(
            "FURNACE",
            "BLAST_FURNACE",
            "SMOKER",
            "HOPPER",
            "DISPENSER",
            "DROPPER",
            "BREWING_STAND",
            "CRAFTER",
            "CHISELED_BOOKSHELF",
            "JUKEBOX",
            "LECTERN",
            "DECORATED_POT",
            "CHEST",
            "BARREL",
            "SHULKER_BOX"
        );
        for (String mat : raidLootContainers) {
            check(
                PrivateRules.isRaidLootContainer(mat),
                mat + " must be classified as a lootable raid container"
            );
            check(
                PrivateRules.canTntDamageBlock(mat, false, true, true),
                "Raid TNT MUST explode lootable container " + mat + " during an active raid"
            );
            check(
                !PrivateRules.canTntDamageBlock(mat, false, false, true),
                "Plain TNT must NOT damage container " + mat + " even during a raid"
            );
        }

        check(
            !PrivateRules.isRaidLootContainer("ENDER_CHEST"),
            "ENDER_CHEST has no per-block loot inventory and must not be treated as a loot container"
        );

        for (String highBlast : List.of("OBSIDIAN", "CRYING_OBSIDIAN", "ANCIENT_DEBRIS", "RESPAWN_ANCHOR", "ENCHANTING_TABLE", "ENDER_CHEST", "ANVIL")) {
            check(
                PrivateRules.isHighBlastRaidBreakable(highBlast),
                highBlast + " must be recognized as high-blast raid breakable"
            );
            check(
                PrivateRules.canTntDamageBlock(highBlast, false, true, true),
                "Raid TNT MUST destroy " + highBlast + " during an active raid"
            );
            check(
                !PrivateRules.canTntDamageBlock(highBlast, true, false, false),
                "Plain TNT must NOT destroy " + highBlast + " inside a private zone"
            );
        }

        for (String normal : List.of("STONE", "OAK_PLANKS", "ANVIL")) {
            check(
                PrivateRules.canTntDamageBlock(normal, false, true, true),
                "Raid TNT must damage regular block " + normal
            );
            check(
                !PrivateRules.canTntDamageBlock(normal, true, false, true),
                "Plain TNT must NEVER damage private zone block " + normal
            );
        }

        List<String> gravityBlocks = List.of(
            "ANVIL",
            "CHIPPED_ANVIL",
            "DAMAGED_ANVIL",
            "SAND",
            "RED_SAND",
            "GRAVEL",
            "SUSPICIOUS_SAND",
            "SUSPICIOUS_GRAVEL",
            "WHITE_CONCRETE_POWDER",
            "DRAGON_EGG",
            "SCAFFOLDING",
            "POINTED_DRIPSTONE"
        );
        for (String mat : gravityBlocks) {
            check(
                BreachRestoreRules.isGravityBlock(mat),
                mat + " must be recognized as a gravity-affected block"
            );
            check(
                BreachRestoreRules.isSupportedAboveCandidate(mat, true),
                mat + " standing above destroyed block must be captured before explosion"
            );
            check(
                BreachRestoreRules.restorePassPriority(mat, true) == 1,
                mat + " must restore in pass 1 after supporting floor blocks"
            );
        }

        List<String> extraSupported = List.of(
            "BELL",
            "GRINDSTONE",
            "CAMPFIRE",
            "SOUL_CAMPFIRE",
            "CAKE",
            "CANDLE",
            "CACTUS",
            "SUGAR_CANE",
            "BAMBOO",
            "WHITE_BANNER"
        );
        for (String mat : extraSupported) {
            check(
                BreachRestoreRules.isSupportedAboveCandidate(mat, true),
                mat + " standing on blown-up block must be captured"
            );
        }
    }
}
