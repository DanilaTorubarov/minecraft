package dev.mcpanel.linkbridge;

import dev.mcpanel.linkbridge.LinkBridgePlugin.BreachRestoreRules;
import dev.mcpanel.linkbridge.LinkBridgePlugin.PrivateRules;
import java.util.List;

/** Pure-Java checks for raid TNT container protection and anvil/gravity restore rules. */
public final class RaidRestoreTest {
    private static void check(boolean value, String message) {
        if (!value) throw new AssertionError(message);
    }

    public static void runChecks() {
        List<String> protectedContainers = List.of(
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
            "SHULKER_BOX",
            "LODESTONE",
            "BEDROCK"
        );
        for (String mat : protectedContainers) {
            check(
                PrivateRules.isProtectedContainerOrCore(mat),
                mat + " must be classified as protected container/core"
            );
            check(
                !PrivateRules.canTntDamageBlock(mat, false, true, true),
                "Raid TNT must NOT damage protected block " + mat
            );
        }

        for (String normal : List.of("STONE", "OAK_PLANKS", "ANVIL")) {
            check(
                PrivateRules.canTntDamageBlock(normal, false, true, true),
                "Raid TNT must damage regular block " + normal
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
