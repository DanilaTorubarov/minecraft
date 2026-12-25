package dev.mcpanel.linkbridge;

import java.net.http.HttpResponse;
import java.nio.file.Files;
import java.nio.file.Path;
import java.nio.file.StandardCopyOption;
import java.io.IOException;
import java.time.Duration;
import java.util.ArrayList;
import java.util.List;
import java.util.Map;
import java.util.Set;
import java.util.UUID;
import java.util.concurrent.ConcurrentHashMap;
import java.util.concurrent.atomic.AtomicLong;
import org.bukkit.Location;
import org.bukkit.Material;
import org.bukkit.World;
import org.bukkit.block.Block;
import org.bukkit.event.player.PlayerInteractEvent;
import org.bukkit.entity.Player;
import org.bukkit.event.EventHandler;
import org.bukkit.event.EventPriority;
import org.bukkit.event.Listener;
import org.bukkit.event.block.BlockBreakEvent;
import org.bukkit.event.block.BlockPlaceEvent;
import org.bukkit.event.enchantment.EnchantItemEvent;
import org.bukkit.event.entity.EntityBreedEvent;
import org.bukkit.event.entity.EntityDamageByEntityEvent;
import org.bukkit.event.entity.EntityDamageEvent;
import org.bukkit.event.entity.EntityDeathEvent;
import org.bukkit.event.entity.EntityPickupItemEvent;
import org.bukkit.event.entity.PlayerDeathEvent;
import org.bukkit.event.inventory.CraftItemEvent;
import org.bukkit.event.player.PlayerAdvancementDoneEvent;
import org.bukkit.event.player.PlayerBedEnterEvent;
import org.bukkit.event.player.PlayerBedLeaveEvent;
import org.bukkit.event.player.PlayerFishEvent;
import org.bukkit.Statistic;
import org.bukkit.block.data.Ageable;
import org.bukkit.block.data.type.Beehive;
import org.bukkit.entity.Sheep;
import org.bukkit.event.inventory.FurnaceExtractEvent;
import org.bukkit.event.player.PlayerItemBreakEvent;
import org.bukkit.event.player.PlayerItemConsumeEvent;
import org.bukkit.event.player.PlayerShearEntityEvent;
import org.bukkit.event.player.PlayerStatisticIncrementEvent;
import org.bukkit.event.player.PlayerMoveEvent;
import org.bukkit.event.player.PlayerQuitEvent;
import org.bukkit.event.player.PlayerRespawnEvent;
import org.bukkit.inventory.ItemStack;

/** Per-player statistics: measuring and reporting. */
final class Statistics implements Listener {

    private final LinkBridgePlugin plugin;

    /**
     * The panel validates every reported counter as an unsigned 32-bit value, so
     * the counters saturate here. Without the ceiling one absurd event (an
     * infinite-damage hit rounding to {@code Long.MAX_VALUE}) produced a report
     * the panel rejected with 400, which then blocked the whole outbox.
     */
    private static final long MAX_COUNTER = 4_294_967_295L;

    /**
     * No honest single hit reaches this many centi-hearts (1000 hearts); a larger
     * value is a hostile or broken damage source and must not consume the whole
     * counter budget.
     */
    private static final long MAX_EVENT_CENTI_HEARTS = 100_000L;

    /**
     * A single move event longer than this is a teleport, a portal, or a server
     * correction — not walking. Counting it as distance would invent travel.
     */
    private static final double MAX_WALK_BLOCKS = 8.0;

    /** Players who entered a bed and have not left it yet, for the sleep counter. */
    private final Set<UUID> sleeping = ConcurrentHashMap.newKeySet();

    /** Cumulative activity measured since the plugin started, per player UUID. */
    private final Map<UUID, Counters> totals = new ConcurrentHashMap<>();
    /** Deltas already accepted by the panel, per player UUID. */
    private final Map<UUID, Counters> reported = new ConcurrentHashMap<>();
    private List<Delta> pendingBatch = List.of();

    Statistics(LinkBridgePlugin plugin) {
        this.plugin = plugin;
    }


    /**
     * Adds the time since the last tick to every player who is online and
     * authenticated. The elapsed time is measured, not assumed, so a slow
     * server neither over- nor under-counts.
     */
    void tickPlayTime() {
        long now = System.currentTimeMillis();
        long seconds = (now - plugin.lastTickAt) / 1000L;
        plugin.lastTickAt = now;
        if (seconds <= 0) {
            return;
        }
        for (Player player : plugin.getServer().getOnlinePlayers()) {
            if (plugin.isAuthenticated(player) && !plugin.staffMode.isStaffCharacter(player)) {
                addCapped(countersFor(player).playSeconds, seconds);
            }
        }
    }

    @EventHandler(priority = EventPriority.MONITOR)
    public void onBlockPlaced(BlockPlaceEvent event) {
        Player player = event.getPlayer();
        if (!plugin.isAuthenticated(player) || event.isCancelled()) {
            return;
        }
        plugin.lastActive.put(player.getUniqueId(),System.currentTimeMillis());
        Counters c = countersFor(player);
        addCapped(c.blocksPlaced, 1);
        if (isPlantableCropMaterial(event.getBlockPlaced().getType())) {
            addCapped(c.cropsPlanted, 1);
        }
    }

    @EventHandler(priority = EventPriority.MONITOR)
    public void onBlockBroken(BlockBreakEvent event) {
        Player player = event.getPlayer();
        // MONITOR is the last word on the event, so the cancellation decision is final.
        if (!plugin.isAuthenticated(player) || event.isCancelled()) {
            return;
        }
        plugin.lastActive.put(player.getUniqueId(),System.currentTimeMillis());
        Counters c = countersFor(player);
        addCapped(c.blocksBroken, 1);
        Block broken = event.getBlock();
        Material mat = broken.getType();
        if (isOreMaterial(mat)) {
            addCapped(c.oresMined, 1);
        } else if (isLogMaterial(mat)) {
            addCapped(c.logsChopped, 1);
        } else if (isHarvestedCrop(broken)) {
            addCapped(c.cropsHarvested, 1);
        } else if (isForagedMaterial(mat)) {
            addCapped(c.foragedItems, 1);
        }
    }

    /**
     * Walking, flying, swimming and sprinting all move the player between block
     * positions. Look-around moves fire the same event with an unchanged block
     * position, so those add nothing. A jump over the 8-block cap is a teleport
     * or portal, not travel, so it is skipped rather than counted as a detour.
     */
    @EventHandler(priority = EventPriority.MONITOR)
    public void onMove(PlayerMoveEvent event) {
        Location from = event.getFrom();
        Location to = event.getTo();
        if (to == null) {
            return;
        }
        if (
            from.getBlockX() == to.getBlockX()
                && from.getBlockY() == to.getBlockY()
                && from.getBlockZ() == to.getBlockZ()
        ) {
            return;
        }
        if (plugin.activeTeleportWarmups.containsKey(event.getPlayer().getUniqueId())) {
            plugin.teleports.cancelTeleportWarmup(event.getPlayer(), "Fast travel cancelled because you moved!");
        }
        double blocks = from.distance(to);
        if (blocks <= 0.0 || blocks > MAX_WALK_BLOCKS) {
            return;
        }
        Player player = event.getPlayer();
        if (!plugin.isAuthenticated(player)) {
            return;
        }
        // Centi-blocks: a walk of a fraction of a block must still count, and an
        // integer counter survives the flush retries without losing the fraction.
        plugin.lastActive.put(player.getUniqueId(),System.currentTimeMillis());
        addCapped(countersFor(player).distanceCm, Math.round(blocks * 100.0));
    }

    @EventHandler(priority = EventPriority.MONITOR)
    public void onEntityDeath(EntityDeathEvent event) {
        Player killer = event.getEntity().getKiller();
        if (killer != null && plugin.isAuthenticated(killer)) {
            addCapped(countersFor(killer).mobsKilled, 1);
            plugin.economy.economyKill(event,killer);
        }
    }

    @EventHandler(priority = EventPriority.HIGHEST)
    public void onPlayerDeath(PlayerDeathEvent event) {
        Player player = event.getEntity();
        UUID deadUuid = player.getUniqueId();
        PvpCombatTag deadTag = plugin.pvpCombatTags.remove(deadUuid);
        plugin.pvpCombat.hidePvpBossBar(player);
        if (deadTag != null) {
            plugin.pvpCombat.clearOpponentPvpIfSoleTarget(deadTag.opponentUuid(), deadUuid,
                "§a⚔ Противник повержен — PvP режим снят!",
                "§a⚔ Opponent defeated — PvP combat ended!");
        }
        if (plugin.isAuthenticated(player)) {
            addCapped(countersFor(player).deaths, 1);
        }
        event.getDrops().removeIf(plugin.customItems::isProtectionCoreItem);

        if (player.getWorld().getName().equals("mine_world")) {
            UUID u = player.getUniqueId();
            // Retain mineReturnLocations so onPlayerRespawn can return the player to where they were before the expedition
            plugin.activeMineExpeditions.remove(u);
            plugin.mining.forgetTrip(player);
            var bar = plugin.expeditionBossBars.remove(u);
            if (bar != null) {
                player.hideBossBar(bar);
            }
            boolean pickaxeWaits = plugin.mining.keepPickaxesForReclaim(player);
            event.getDrops().clear();
            event.setDroppedExp(0);
            player.getInventory().clear();
            player.sendMessage(plugin.languages.tr(player,
                "§c[Шахта] Вы погибли в шахте! Все предметы утеряны.",
                "§c[Mine] You perished in the Mining Caverns! All items were lost."));
            if (pickaxeWaits) {
                player.sendMessage(plugin.languages.tr(player,
                    "§b[Шахтёры] Кирку старателя можно бесплатно забрать в /minershop.",
                    "§b[Miners] Get your Prospector Pickaxe back for free in /minershop."));
            }
        }
    }

    @EventHandler(priority = EventPriority.HIGHEST)
    public void onPlayerRespawn(org.bukkit.event.player.PlayerRespawnEvent event) {
        Player player = event.getPlayer();
        UUID u = player.getUniqueId();
        Location returnLoc = plugin.mineReturnLocations.remove(u);
        if (returnLoc != null && returnLoc.getWorld() != null && !returnLoc.getWorld().getName().equals("mine_world")) {
            event.setRespawnLocation(returnLoc);
            final Location target = returnLoc.clone();
            plugin.getServer().getScheduler().runTask(plugin, () -> {
                if (player.isOnline()) {
                    player.teleport(target);
                    plugin.hud.notice(player, plugin.languages.tr(player,
                        "§e[Шахта] Вы возвращены на прежнее место.",
                        "§e[Mine] Returned to your previous location."));
                }
            });
        } else if (event.getRespawnLocation().getWorld().getName().equals("mine_world")
            || player.getWorld().getName().equals("mine_world")) {
            Location bedLoc = player.getRespawnLocation();
            if (bedLoc != null && bedLoc.getWorld() != null && !bedLoc.getWorld().getName().equals("mine_world")) {
                event.setRespawnLocation(bedLoc);
            } else {
                World overworld = plugin.getServer().getWorlds().getFirst();
                event.setRespawnLocation(overworld.getSpawnLocation());
            }
        }
    }

    /** Damage the player lands on something: melee, projectile, mobs they punch. */
    @EventHandler(priority = EventPriority.MONITOR)
    public void onDamageDealt(EntityDamageByEntityEvent event) {
        if (!(event.getDamager() instanceof Player player) || !plugin.isAuthenticated(player)) {
            return;
        }
        if (event.isCancelled() || event.getFinalDamage() <= 0.0) {
            return;
        }
        plugin.lastCombatMillis.put(player.getUniqueId(), System.currentTimeMillis());
        addCapped(countersFor(player).damageDealt, centiHearts(event.getFinalDamage()));
    }

    /** Damage that lands on the player, whatever the cause. */
    @EventHandler(priority = EventPriority.MONITOR)
    public void onDamageTaken(EntityDamageEvent event) {
        if (!(event.getEntity() instanceof Player player) || !plugin.isAuthenticated(player)) {
            return;
        }
        if (event.isCancelled() || event.getFinalDamage() <= 0.0) {
            return;
        }
        plugin.lastCombatMillis.put(player.getUniqueId(), System.currentTimeMillis());
        if (plugin.activeTeleportWarmups.containsKey(player.getUniqueId())) {
            plugin.teleports.cancelTeleportWarmup(player, plugin.languages.tr(player,
                "Телепортация отменена — вы получили урон!",
                "Fast travel cancelled because you took damage!"));
        }
        addCapped(countersFor(player).damageTaken, centiHearts(event.getFinalDamage()));
    }

    /** The damage the game finally applied, in hundredths of a heart. */
    private long centiHearts(double damagePoints) {
        // One damage point is half a heart, so 100 centi-hearts per 2 points.
        // An infinite or absurd damage source (some plugins kill with
        // Double.MAX_VALUE) would otherwise round to Long.MAX_VALUE and poison
        // the report the panel accepts.
        if (!Double.isFinite(damagePoints) || damagePoints <= 0.0) {
            return 0L;
        }
        return Math.min(MAX_EVENT_CENTI_HEARTS, Math.max(0L, Math.round(damagePoints * 50.0)));
    }

    @EventHandler(priority = EventPriority.MONITOR)
    public void onCraft(CraftItemEvent event) {
        Player player = event.getWhoClicked() instanceof Player who ? who : null;
        if (player == null || !plugin.isAuthenticated(player)) {
            return;
        }
        ItemStack result = event.getRecipe().getResult();
        if (result != null) {
            addCapped(countersFor(player).itemsCrafted, result.getAmount());
        }
    }

    @EventHandler(priority = EventPriority.MONITOR)
    public void onPickup(EntityPickupItemEvent event) {
        if (!(event.getEntity() instanceof Player player) || !plugin.isAuthenticated(player)) {
            return;
        }
        addCapped(countersFor(player).itemsPickedUp, event.getItem().getItemStack().getAmount());
    }

    @EventHandler(priority = EventPriority.MONITOR)
    public void onCatch(PlayerFishEvent event) {
        if (event.getState() != PlayerFishEvent.State.CAUGHT_FISH) {
            return;
        }
        Player player = event.getPlayer();
        if (plugin.isAuthenticated(player)) {
            Counters c = countersFor(player);
            addCapped(c.fishCaught, 1);
            if (event.getCaught() instanceof org.bukkit.entity.Item caughtItem) {
                Material caughtMat = caughtItem.getItemStack().getType();
                if (isFishingTreasure(caughtMat)) {
                    addCapped(c.fishingTreasures, 1);
                } else if (isFishingJunk(caughtMat)) {
                    addCapped(c.fishingJunk, 1);
                }
            }
        }
    }

    @EventHandler(priority = EventPriority.MONITOR, ignoreCancelled = true)
    public void onShearEntity(PlayerShearEntityEvent event) {
        Player player = event.getPlayer();
        if (plugin.isAuthenticated(player) && event.getEntity() instanceof Sheep) {
            addCapped(countersFor(player).sheepSheared, 1);
        }
    }

    @EventHandler(priority = EventPriority.MONITOR, ignoreCancelled = true)
    public void onFarmingInteract(PlayerInteractEvent event) {
        if (event.getAction() != org.bukkit.event.block.Action.RIGHT_CLICK_BLOCK) return;
        Block clicked = event.getClickedBlock();
        if (clicked == null) return;
        Player player = event.getPlayer();
        if (!plugin.isAuthenticated(player)) return;
        Material blockType = clicked.getType();
        ItemStack hand = event.getItem();
        if ((blockType == Material.BEEHIVE || blockType == Material.BEE_NEST)
            && clicked.getBlockData() instanceof Beehive beehive
            && beehive.getHoneyLevel() >= beehive.getMaximumHoneyLevel()
            && hand != null
            && (hand.getType() == Material.SHEARS || hand.getType() == Material.GLASS_BOTTLE)) {
            addCapped(countersFor(player).honeyCollected, 1);
        } else if (blockType == Material.COMPOSTER && hand != null && !hand.getType().isAir()) {
            addCapped(countersFor(player).composterUsed, 1);
        }
    }

    @EventHandler(priority = EventPriority.MONITOR, ignoreCancelled = true)
    public void onFoodConsume(PlayerItemConsumeEvent event) {
        Player player = event.getPlayer();
        if (plugin.isAuthenticated(player) && event.getItem().getType().isEdible()) {
            addCapped(countersFor(player).foodEaten, 1);
        }
    }

    @EventHandler(priority = EventPriority.MONITOR)
    public void onFurnaceExtract(FurnaceExtractEvent event) {
        Player player = event.getPlayer();
        if (plugin.isAuthenticated(player) && event.getItemAmount() > 0) {
            addCapped(countersFor(player).itemsSmelted, event.getItemAmount());
        }
    }

    @EventHandler(priority = EventPriority.MONITOR, ignoreCancelled = true)
    public void onPlayerStatIncrement(PlayerStatisticIncrementEvent event) {
        Player player = event.getPlayer();
        if (!plugin.isAuthenticated(player)) return;
        int delta = Math.max(0, event.getNewValue() - event.getPreviousValue());
        if (delta <= 0) return;
        Statistic stat = event.getStatistic();
        if (stat == Statistic.JUMP) {
            addCapped(countersFor(player).jumps, delta);
        } else if (stat == Statistic.TRADED_WITH_VILLAGER) {
            addCapped(countersFor(player).villagerTrades, delta);
        } else if (stat == Statistic.RAID_WIN) {
            addCapped(countersFor(player).raidsWon, delta);
        }
    }

    private static boolean isOreMaterial(Material m) {
        String name = m.name();
        return name.endsWith("_ORE") || m == Material.ANCIENT_DEBRIS;
    }

    private static boolean isLogMaterial(Material m) {
        String name = m.name();
        return name.endsWith("_LOG") || name.endsWith("_STEM") || name.endsWith("_HYPHAE");
    }

    private static boolean isPlantableCropMaterial(Material m) {
        return switch (m) {
            case WHEAT, CARROTS, POTATOES, BEETROOTS, NETHER_WART, COCOA,
                MELON_STEM, PUMPKIN_STEM, TORCHFLOWER_CROP, PITCHER_CROP,
                SWEET_BERRY_BUSH, BAMBOO_SAPLING, SUGAR_CANE -> true;
            default -> m.name().endsWith("_SAPLING");
        };
    }

    private static boolean isHarvestedCrop(Block b) {
        Material m = b.getType();
        if (m == Material.MELON || m == Material.PUMPKIN || m == Material.SUGAR_CANE || m == Material.CACTUS || m == Material.BAMBOO) {
            return true;
        }
        if (b.getBlockData() instanceof Ageable ageable) {
            return switch (m) {
                case WHEAT, CARROTS, POTATOES, BEETROOTS, NETHER_WART, COCOA, SWEET_BERRY_BUSH ->
                    ageable.getAge() >= ageable.getMaximumAge();
                default -> false;
            };
        }
        return false;
    }

    private static boolean isForagedMaterial(Material m) {
        return switch (m) {
            case DANDELION, POPPY, BLUE_ORCHID, ALLIUM, AZURE_BLUET, RED_TULIP, ORANGE_TULIP,
                WHITE_TULIP, PINK_TULIP, OXEYE_DAISY, CORNFLOWER, LILY_OF_THE_VALLEY,
                WITHER_ROSE, TORCHFLOWER, PITCHER_PLANT, SUNFLOWER, LILAC, ROSE_BUSH, PEONY,
                RED_MUSHROOM, BROWN_MUSHROOM, CRIMSON_FUNGUS, WARPED_FUNGUS,
                KELP, KELP_PLANT, SEA_PICKLE, GLOW_BERRIES, CAVE_VINES, CAVE_VINES_PLANT -> true;
            default -> false;
        };
    }

    private static boolean isFishingTreasure(Material m) {
        return switch (m) {
            case BOW, ENCHANTED_BOOK, FISHING_ROD, NAME_TAG, NAUTILUS_SHELL, SADDLE -> true;
            default -> false;
        };
    }

    private static boolean isFishingJunk(Material m) {
        return switch (m) {
            case LILY_PAD, BOWL, LEATHER, LEATHER_BOOTS, ROTTEN_FLESH, STICK, STRING,
                POTION, BONE, INK_SAC, TRIPWIRE_HOOK, BAMBOO -> true;
            default -> false;
        };
    }

    @EventHandler(priority = EventPriority.MONITOR)
    public void onEnchant(EnchantItemEvent event) {
        Player player = event.getEnchanter();
        if (plugin.isAuthenticated(player)) {
            addCapped(countersFor(player).itemsEnchanted, 1);
        }
    }

    @EventHandler(priority = EventPriority.MONITOR)
    public void onToolBreak(PlayerItemBreakEvent event) {
        Player player = event.getPlayer();
        if (plugin.isAuthenticated(player)) {
            addCapped(countersFor(player).toolsBroken, 1);
        }
    }

    @EventHandler(priority = EventPriority.MONITOR)
    public void onBreed(EntityBreedEvent event) {
        if (!(event.getBreeder() instanceof Player player) || !plugin.isAuthenticated(player)) {
            return;
        }
        addCapped(countersFor(player).animalsBred, 1);
    }

    /**
     * A sleep is an entry into a bed the game accepted (right-click at night or
     * with a sunrise to follow) and a later exit. Entering a bed during the day
     * is answered with a refusal, and that is not sleeping, so it is not counted.
     */
    @EventHandler(priority = EventPriority.MONITOR)
    public void onBedEnter(PlayerBedEnterEvent event) {
        Player player = event.getPlayer();
        if (event.getBedEnterResult() != PlayerBedEnterEvent.BedEnterResult.OK) {
            return;
        }
        if (plugin.isAuthenticated(player)) {
            sleeping.add(player.getUniqueId());
        }
    }

    @EventHandler(priority = EventPriority.MONITOR)
    public void onBedLeave(PlayerBedLeaveEvent event) {
        Player player = event.getPlayer();
        if (plugin.isAuthenticated(player) && sleeping.remove(player.getUniqueId())) {
            addCapped(countersFor(player).timesSlept, 1);
        }
    }

    /** Only player-visible advances count; recipe unlocks are hidden advancements. */
    @EventHandler(priority = EventPriority.MONITOR)
    public void onAdvancement(PlayerAdvancementDoneEvent event) {
        Player player = event.getPlayer();
        if (event.getAdvancement().getDisplay() == null) {
            return;
        }
        if (plugin.isAuthenticated(player)) {
            addCapped(countersFor(player).advancements, 1);
        }
    }

    @EventHandler(priority = EventPriority.MONITOR)
    public void onPlayerQuit(PlayerQuitEvent event) {
        Player player = event.getPlayer();
        UUID uuid = player.getUniqueId();
        if (plugin.staffMode.isStaffCharacter(player)) {
            event.quitMessage(null);
            plugin.staffMode.clearStaffAttachment(uuid);
            plugin.vanishedStaff.remove(uuid);
            return;
        }
        plugin.repairQuotes.remove(uuid);
        plugin.contracts.remove(uuid);
        plugin.autoQuestInFlight.remove(uuid);
        org.bukkit.scheduler.BukkitTask warmup = plugin.activeTeleportWarmups.remove(uuid);
        if (warmup != null) {
            warmup.cancel();
        }
        // A quit is a good moment to hand in the pending activity, so "last active"
        // in the panel tracks the disconnect. The panel may be unreachable; the
        // periodic flush still owns the data.
        plugin.getServer().getScheduler().runTaskAsynchronously(plugin, () -> flush(uuid, plugin.requestTimeout));
    }

    Counters countersFor(Player player) {
        plugin.names.put(player.getUniqueId(), player.getName());
        return totals.computeIfAbsent(player.getUniqueId(), id -> new Counters());
    }

    /** Adds to a counter, saturating at the panel's unsigned 32-bit ceiling. */
    static void addCapped(AtomicLong counter, long delta) {
        if (delta <= 0L) {
            return;
        }
        counter.updateAndGet(current -> current > MAX_COUNTER - delta ? MAX_COUNTER : current + delta);
    }

    /**
     * Reports, for one player (or every player when {@code only} is null), the
     * activity measured since the panel last accepted a report for that player.
     *
     * <p>Compute, send, and mark-as-reported happen under one lock, so the timer
     * flush and a quit flush can never hand the panel the same activity twice.
     * A transport failure or a 5xx keeps the delta for the next flush; a 4xx
     * means the body can never be accepted, so it is dropped and logged rather
     * than retried forever. A hard shutdown loses at most the activity measured
     * since the last accepted report.
     */
    boolean flush(UUID only, Duration timeout) {
        if (plugin.statsUrl.isBlank()) return false;
        synchronized (plugin.flushLock) {
            // On restart this body is recovered from disk, with no in-memory
            // counters to mark. Retries always reuse the exact body and ID.
            if (plugin.pendingBody != null && !sendPending(timeout)) return false;
            List<Delta> batch = pendingDeltas(only);
            for (int start = 0; start < batch.size(); start += 1000) {
                pendingBatch = new ArrayList<>(batch.subList(start, Math.min(start + 1000, batch.size())));
                String body = reportBody(pendingBatch);
                try {
                    Path temporary = plugin.outbox.resolveSibling("pending-report.tmp");
                    Files.writeString(temporary, body);
                    Files.move(temporary, plugin.outbox, StandardCopyOption.ATOMIC_MOVE, StandardCopyOption.REPLACE_EXISTING);
                    plugin.pendingBody = body;
                } catch (IOException error) {
                    plugin.getLogger().warning("Cannot save coin report; activity remains pending: " + error);
                    pendingBatch = List.of();
                    return false;
                }
                if (!sendPending(timeout)) return false;
            }
            return true;
        }
    }

    private boolean sendPending(Duration timeout) {
        HttpResponse<String> response = plugin.post(plugin.statsUrl, plugin.pendingBody, timeout);
        if (response == null) {
            return false;
        }
        int code = response.statusCode();
        if (code >= 500) {
            return false;
        }
        if (code != 200) {
            // The panel refuses this body on its merits — a counter outside its
            // unsigned 32-bit range, a name it will not accept. Retrying it
            // forever would starve every later report for every player, which is
            // exactly how statistics once stopped for a whole server after one
            // bad damage value. Drop it, count the delta as reported (so the
            // same poison is never rebuilt from the counters), and carry on.
            plugin.getLogger().warning(
                "Dropping a statistics report the panel rejected (" + code + ")"
                    + (pendingBatch.isEmpty()
                        ? ": recovered from disk, nothing to re-count."
                        : ": " + pendingBatch.size() + " player(s) of activity lost."));
            markReported(pendingBatch);
            pendingBatch = List.of();
            plugin.pendingBody = null;
            try {
                Files.deleteIfExists(plugin.outbox);
            } catch (IOException error) {
                plugin.getLogger().warning("Cannot clear rejected statistics report: " + error);
            }
            return true;
        }
        try {
            Files.deleteIfExists(plugin.outbox);
        } catch (IOException error) {
            plugin.getLogger().warning("Cannot clear accepted statistics report; will safely retry: " + error);
            return false;
        }
        markReported(pendingBatch);
        pendingBatch = List.of();
        plugin.pendingBody = null;
        return true;
    }

    private List<Delta> pendingDeltas(UUID only) {
        List<Delta> batch = new ArrayList<>();
        for (Map.Entry<UUID, Counters> entry : totals.entrySet()) {
            if (only != null && !entry.getKey().equals(only)) {
                continue;
            }
            Counters total = entry.getValue();
            Counters sent = reported.getOrDefault(entry.getKey(), new Counters());
            Delta delta = new Delta(entry.getKey(), null,
                Math.max(0, total.playSeconds.get() - sent.playSeconds.get()),
                Math.max(0, total.blocksPlaced.get() - sent.blocksPlaced.get()),
                Math.max(0, total.blocksBroken.get() - sent.blocksBroken.get()),
                Math.max(0, total.mobsKilled.get() - sent.mobsKilled.get()),
                Math.max(0, total.deaths.get() - sent.deaths.get()),
                Math.max(0, total.distanceCm.get() - sent.distanceCm.get()),
                Math.max(0, total.itemsCrafted.get() - sent.itemsCrafted.get()),
                Math.max(0, total.fishCaught.get() - sent.fishCaught.get()),
                Math.max(0, total.damageDealt.get() - sent.damageDealt.get()),
                Math.max(0, total.damageTaken.get() - sent.damageTaken.get()),
                Math.max(0, total.logins.get() - sent.logins.get()),
                Math.max(0, total.itemsPickedUp.get() - sent.itemsPickedUp.get()),
                Math.max(0, total.itemsEnchanted.get() - sent.itemsEnchanted.get()),
                Math.max(0, total.toolsBroken.get() - sent.toolsBroken.get()),
                Math.max(0, total.animalsBred.get() - sent.animalsBred.get()),
                Math.max(0, total.timesSlept.get() - sent.timesSlept.get()),
                Math.max(0, total.advancements.get() - sent.advancements.get()),
                Math.max(0, total.oresMined.get() - sent.oresMined.get()),
                Math.max(0, total.logsChopped.get() - sent.logsChopped.get()),
                Math.max(0, total.foragedItems.get() - sent.foragedItems.get()),
                Math.max(0, total.cropsHarvested.get() - sent.cropsHarvested.get()),
                Math.max(0, total.cropsPlanted.get() - sent.cropsPlanted.get()),
                Math.max(0, total.sheepSheared.get() - sent.sheepSheared.get()),
                Math.max(0, total.honeyCollected.get() - sent.honeyCollected.get()),
                Math.max(0, total.composterUsed.get() - sent.composterUsed.get()),
                Math.max(0, total.fishingTreasures.get() - sent.fishingTreasures.get()),
                Math.max(0, total.fishingJunk.get() - sent.fishingJunk.get()),
                Math.max(0, total.jumps.get() - sent.jumps.get()),
                Math.max(0, total.foodEaten.get() - sent.foodEaten.get()),
                Math.max(0, total.itemsSmelted.get() - sent.itemsSmelted.get()),
                Math.max(0, total.villagerTrades.get() - sent.villagerTrades.get()),
                Math.max(0, total.raidsWon.get() - sent.raidsWon.get()));
            if (delta.isEmpty()) {
                continue;
            }
            String username = plugin.names.get(entry.getKey());
            if (username == null || username.isBlank()) {
                // No name, no report: a blank username would fail the panel's
                // validation for the whole batch. Retried on the next flush.
                continue;
            }
            batch.add(delta.withUsername(username));
        }
        return batch;
    }

    private void markReported(List<Delta> batch) {
        for (Delta delta : batch) {
            Counters sent = reported.computeIfAbsent(delta.uuid(), id -> new Counters());
            sent.playSeconds.addAndGet(delta.playSeconds());
            sent.blocksPlaced.addAndGet(delta.blocksPlaced());
            sent.blocksBroken.addAndGet(delta.blocksBroken());
            sent.mobsKilled.addAndGet(delta.mobsKilled());
            sent.deaths.addAndGet(delta.deaths());
            sent.distanceCm.addAndGet(delta.distanceCm());
            sent.itemsCrafted.addAndGet(delta.itemsCrafted());
            sent.fishCaught.addAndGet(delta.fishCaught());
            sent.damageDealt.addAndGet(delta.damageDealt());
            sent.damageTaken.addAndGet(delta.damageTaken());
            sent.logins.addAndGet(delta.logins());
            sent.itemsPickedUp.addAndGet(delta.itemsPickedUp());
            sent.itemsEnchanted.addAndGet(delta.itemsEnchanted());
            sent.toolsBroken.addAndGet(delta.toolsBroken());
            sent.animalsBred.addAndGet(delta.animalsBred());
            sent.timesSlept.addAndGet(delta.timesSlept());
            sent.advancements.addAndGet(delta.advancements());
            sent.oresMined.addAndGet(delta.oresMined());
            sent.logsChopped.addAndGet(delta.logsChopped());
            sent.foragedItems.addAndGet(delta.foragedItems());
            sent.cropsHarvested.addAndGet(delta.cropsHarvested());
            sent.cropsPlanted.addAndGet(delta.cropsPlanted());
            sent.sheepSheared.addAndGet(delta.sheepSheared());
            sent.honeyCollected.addAndGet(delta.honeyCollected());
            sent.composterUsed.addAndGet(delta.composterUsed());
            sent.fishingTreasures.addAndGet(delta.fishingTreasures());
            sent.fishingJunk.addAndGet(delta.fishingJunk());
            sent.jumps.addAndGet(delta.jumps());
            sent.foodEaten.addAndGet(delta.foodEaten());
            sent.itemsSmelted.addAndGet(delta.itemsSmelted());
            sent.villagerTrades.addAndGet(delta.villagerTrades());
            sent.raidsWon.addAndGet(delta.raidsWon());
        }
    }

    /**
     * Serializes one immutable batch, including the ID used for safe retries.
     * The three counters the panel has known since migration 0005 are always
     * written; the wider 0008 fields follow, so an older panel still parses the
     * report, and a newer panel tolerates a report from an older plugin.
     */
    private String reportBody(List<Delta> batch) {
        StringBuilder body = new StringBuilder("{\"report_id\":\"" + UUID.randomUUID() + "\",\"players\":[");
        for (int i = 0; i < batch.size(); i++) {
            Delta delta = batch.get(i);
            if (i > 0) {
                body.append(',');
            }
            body.append("{\"uuid\":\"").append(LinkBridgePlugin.jsonEscape(delta.uuid().toString()))
                .append("\",\"username\":\"").append(LinkBridgePlugin.jsonEscape(delta.username()))
                .append("\",\"play_seconds\":").append(delta.playSeconds())
                .append(",\"blocks_placed\":").append(delta.blocksPlaced())
                .append(",\"blocks_broken\":").append(delta.blocksBroken())
                .append(",\"mobs_killed\":").append(delta.mobsKilled())
                .append(",\"deaths\":").append(delta.deaths())
                .append(",\"distance_cm\":").append(delta.distanceCm())
                .append(",\"items_crafted\":").append(delta.itemsCrafted())
                .append(",\"fish_caught\":").append(delta.fishCaught())
                .append(",\"damage_dealt\":").append(delta.damageDealt())
                .append(",\"damage_taken\":").append(delta.damageTaken())
                .append(",\"logins\":").append(delta.logins())
                .append(",\"items_picked_up\":").append(delta.itemsPickedUp())
                .append(",\"items_enchanted\":").append(delta.itemsEnchanted())
                .append(",\"tools_broken\":").append(delta.toolsBroken())
                .append(",\"animals_bred\":").append(delta.animalsBred())
                .append(",\"times_slept\":").append(delta.timesSlept())
                .append(",\"advancements\":").append(delta.advancements())
                .append(",\"ores_mined\":").append(delta.oresMined())
                .append(",\"logs_chopped\":").append(delta.logsChopped())
                .append(",\"foraged_items\":").append(delta.foragedItems())
                .append(",\"crops_harvested\":").append(delta.cropsHarvested())
                .append(",\"crops_planted\":").append(delta.cropsPlanted())
                .append(",\"sheep_sheared\":").append(delta.sheepSheared())
                .append(",\"honey_collected\":").append(delta.honeyCollected())
                .append(",\"composter_used\":").append(delta.composterUsed())
                .append(",\"fishing_treasures\":").append(delta.fishingTreasures())
                .append(",\"fishing_junk\":").append(delta.fishingJunk())
                .append(",\"jumps\":").append(delta.jumps())
                .append(",\"food_eaten\":").append(delta.foodEaten())
                .append(",\"items_smelted\":").append(delta.itemsSmelted())
                .append(",\"villager_trades\":").append(delta.villagerTrades())
                .append(",\"raids_won\":").append(delta.raidsWon()).append('}');
        }
        body.append("]}");
        return body.toString();
    }
}
