package dev.mcpanel.linkbridge;

import java.util.concurrent.atomic.AtomicLong;

/**
 * Per-player activity measured since plugin start. The tick task (an async
 * scheduler thread), the block handlers (the main thread), and the flush
 * (another async thread or the main thread on shutdown) all touch it, so
 * every counter is atomic.
 *
 * <p>Distance is centi-blocks and damage is centi-hearts so fractional
 * activity never rounds to zero between flushes; the panel stores exactly
 * what is reported and the website converts for display.
 */
final class Counters {
    final AtomicLong playSeconds = new AtomicLong();
    final AtomicLong blocksPlaced = new AtomicLong();
    final AtomicLong blocksBroken = new AtomicLong();
    final AtomicLong mobsKilled = new AtomicLong();
    final AtomicLong deaths = new AtomicLong();
    final AtomicLong distanceCm = new AtomicLong();
    final AtomicLong itemsCrafted = new AtomicLong();
    final AtomicLong fishCaught = new AtomicLong();
    final AtomicLong damageDealt = new AtomicLong();
    final AtomicLong damageTaken = new AtomicLong();
    final AtomicLong logins = new AtomicLong();
    final AtomicLong itemsPickedUp = new AtomicLong();
    final AtomicLong itemsEnchanted = new AtomicLong();
    final AtomicLong toolsBroken = new AtomicLong();
    final AtomicLong animalsBred = new AtomicLong();
    final AtomicLong timesSlept = new AtomicLong();
    final AtomicLong advancements = new AtomicLong();
    final AtomicLong oresMined = new AtomicLong();
    final AtomicLong logsChopped = new AtomicLong();
    final AtomicLong foragedItems = new AtomicLong();
    final AtomicLong cropsHarvested = new AtomicLong();
    final AtomicLong cropsPlanted = new AtomicLong();
    final AtomicLong sheepSheared = new AtomicLong();
    final AtomicLong honeyCollected = new AtomicLong();
    final AtomicLong composterUsed = new AtomicLong();
    final AtomicLong fishingTreasures = new AtomicLong();
    final AtomicLong fishingJunk = new AtomicLong();
    final AtomicLong jumps = new AtomicLong();
    final AtomicLong foodEaten = new AtomicLong();
    final AtomicLong itemsSmelted = new AtomicLong();
    final AtomicLong villagerTrades = new AtomicLong();
    final AtomicLong raidsWon = new AtomicLong();
}
