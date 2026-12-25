package dev.mcpanel.linkbridge;

import java.util.UUID;

/**
 * The growth for one player since the last accepted report. The username is
 * filled in before the batch is sent, because a player measured before they
 * are named must wait for the name rather than ship a report the panel would
 * reject; the accessors the flush uses do not require the name yet.
 */
record Delta(
    UUID uuid,
    String username,
    long playSeconds,
    long blocksPlaced,
    long blocksBroken,
    long mobsKilled,
    long deaths,
    long distanceCm,
    long itemsCrafted,
    long fishCaught,
    long damageDealt,
    long damageTaken,
    long logins,
    long itemsPickedUp,
    long itemsEnchanted,
    long toolsBroken,
    long animalsBred,
    long timesSlept,
    long advancements,
    long oresMined,
    long logsChopped,
    long foragedItems,
    long cropsHarvested,
    long cropsPlanted,
    long sheepSheared,
    long honeyCollected,
    long composterUsed,
    long fishingTreasures,
    long fishingJunk,
    long jumps,
    long foodEaten,
    long itemsSmelted,
    long villagerTrades,
    long raidsWon
) {
    boolean isEmpty() {
        return playSeconds <= 0 && blocksPlaced <= 0 && blocksBroken <= 0
            && mobsKilled <= 0 && deaths <= 0 && distanceCm <= 0
            && itemsCrafted <= 0 && fishCaught <= 0 && damageDealt <= 0
            && damageTaken <= 0 && logins <= 0 && itemsPickedUp <= 0
            && itemsEnchanted <= 0 && toolsBroken <= 0 && animalsBred <= 0
            && timesSlept <= 0 && advancements <= 0
            && oresMined <= 0 && logsChopped <= 0 && foragedItems <= 0
            && cropsHarvested <= 0 && cropsPlanted <= 0 && sheepSheared <= 0
            && honeyCollected <= 0 && composterUsed <= 0 && fishingTreasures <= 0
            && fishingJunk <= 0 && jumps <= 0 && foodEaten <= 0
            && itemsSmelted <= 0 && villagerTrades <= 0 && raidsWon <= 0;
    }

    Delta withUsername(String name) {
        return new Delta(uuid, name, playSeconds, blocksPlaced, blocksBroken,
            mobsKilled, deaths, distanceCm, itemsCrafted, fishCaught,
            damageDealt, damageTaken, logins, itemsPickedUp, itemsEnchanted,
            toolsBroken, animalsBred, timesSlept, advancements,
            oresMined, logsChopped, foragedItems, cropsHarvested, cropsPlanted,
            sheepSheared, honeyCollected, composterUsed, fishingTreasures,
            fishingJunk, jumps, foodEaten, itemsSmelted, villagerTrades, raidsWon);
    }
}
