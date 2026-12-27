package dev.mcpanel.linkbridge;

import java.io.IOException;
import java.util.Locale;
import java.util.Map;
import java.util.Set;
import java.util.UUID;
import java.util.concurrent.ConcurrentHashMap;
import net.kyori.adventure.text.Component;
import org.bukkit.Color;
import org.bukkit.Sound;
import org.bukkit.Location;
import org.bukkit.Material;
import org.bukkit.Particle;
import org.bukkit.World;
import org.bukkit.block.Block;
import org.bukkit.event.player.PlayerInteractEvent;
import org.bukkit.entity.Player;
import org.bukkit.entity.Projectile;
import org.bukkit.event.EventHandler;
import org.bukkit.event.EventPriority;
import org.bukkit.event.Listener;
import org.bukkit.event.block.Action;
import org.bukkit.event.block.BlockBreakEvent;
import org.bukkit.event.block.BlockBurnEvent;
import org.bukkit.event.block.BlockExplodeEvent;
import org.bukkit.event.block.BlockFromToEvent;
import org.bukkit.event.block.BlockIgniteEvent;
import org.bukkit.event.block.BlockPlaceEvent;
import org.bukkit.event.block.SignChangeEvent;
import org.bukkit.event.entity.EntityDamageByEntityEvent;
import org.bukkit.event.entity.EntityDamageEvent;
import org.bukkit.event.entity.EntityExplodeEvent;
import org.bukkit.event.entity.PlayerDeathEvent;
import org.bukkit.event.hanging.HangingBreakByEntityEvent;
import org.bukkit.event.player.PlayerBucketEmptyEvent;
import org.bukkit.event.player.PlayerBucketFillEvent;
import org.bukkit.event.player.PlayerInteractAtEntityEvent;
import org.bukkit.event.player.PlayerInteractEntityEvent;
import org.bukkit.event.player.PlayerMoveEvent;
import org.bukkit.event.player.PlayerQuitEvent;
import org.bukkit.entity.EntityType;
import org.bukkit.event.world.WorldLoadEvent;

/** Rules of the spawn: protection, weather, arena and world borders. */
final class SpawnArea implements Listener {

    private final LinkBridgePlugin plugin;

    private final java.util.Map<java.util.UUID, Long> spawnPvpBarrierMsgCooldown =
            new java.util.concurrent.ConcurrentHashMap<>();
    private final java.util.Set<java.util.UUID> insideSpawnArenaPlayers =
            java.util.concurrent.ConcurrentHashMap.newKeySet();

    private static final int SPAWN_PROTECT_RADIUS = PrivateRules.SPAWN_RADIUS;

    private final java.util.Set<java.util.UUID> spawnSnowPlayers =
            java.util.concurrent.ConcurrentHashMap.newKeySet();

    private static final double SHREK_MIN_X = -24.0;
    private static final double SHREK_MAX_X = -18.0;
    private static final double SHREK_MIN_Y = 156.5;
    private static final double SHREK_MAX_Y = 159.5;
    private static final double SHREK_MIN_Z = -3.0;
    private static final double SHREK_MAX_Z = 4.0;
    private final Map<UUID, String> lastPrivateZoneByPlayer = new ConcurrentHashMap<>();
    private final Set<UUID> insideSpawnZonePlayers = ConcurrentHashMap.newKeySet();

    SpawnArea(LinkBridgePlugin plugin) {
        this.plugin = plugin;
    }


    boolean isInSpawnZone(org.bukkit.World world, int x, int z) {
        if (!plugin.spawnProtectionEnabled) return false;
        return world != null
                && world.getEnvironment() == org.bukkit.World.Environment.NORMAL
                && !world.getName().contains("mine")
                && Math.abs(x) <= SPAWN_PROTECT_RADIUS
                && Math.abs(z) <= SPAWN_PROTECT_RADIUS;
    }

    /** Whether a private zone of this size around the block would reach the protected spawn. */
    boolean zoneTouchesSpawn(org.bukkit.World world, int x, int z, int radius) {
        return isInSpawnZone(world, 0, 0) && PrivateRules.zoneTouchesSpawn(x, z, radius);
    }

    private boolean canBypassSpawnProtection(Player player) {
        return player != null && player.hasPermission("linkbridge.spawn.bypass");
    }

    /** After access changed: someone standing in the zone sees the new text at the next step. */
    void announceZoneAgain(UUID player) {
        lastPrivateZoneByPlayer.remove(player);
    }

    @EventHandler(priority = EventPriority.HIGHEST, ignoreCancelled = true)
    public void onSpawnBlockBreak(BlockBreakEvent event) {
        if (canBypassSpawnProtection(event.getPlayer())) {
            return;
        }
        Block block = event.getBlock();
        if (isInSpawnZone(block.getWorld(), block.getX(), block.getZ())) {
            event.setCancelled(true);
            plugin.hud.notice(event.getPlayer(), plugin.languages.tr(event.getPlayer(),
                "§b[Спавн] §cНельзя ломать блоки на спавне",
                "§b[Spawn] §cYou cannot break blocks at spawn"));
        }
    }

    @EventHandler(priority = EventPriority.HIGHEST, ignoreCancelled = true)
    public void onSpawnBlockPlace(BlockPlaceEvent event) {
        if (canBypassSpawnProtection(event.getPlayer())) {
            return;
        }
        Block block = event.getBlock();
        if (isInSpawnZone(block.getWorld(), block.getX(), block.getZ())) {
            event.setCancelled(true);
            plugin.hud.notice(event.getPlayer(), plugin.languages.tr(event.getPlayer(),
                "§b[Спавн] §cНельзя строить на спавне",
                "§b[Spawn] §cYou cannot build at spawn"));
        }
    }

    @EventHandler(priority = EventPriority.HIGHEST, ignoreCancelled = true)
    public void onSpawnBucketEmpty(PlayerBucketEmptyEvent event) {
        if (canBypassSpawnProtection(event.getPlayer())) {
            return;
        }
        Block block = event.getBlock();
        if (isInSpawnZone(block.getWorld(), block.getX(), block.getZ())) {
            event.setCancelled(true);
        }
    }

    @EventHandler(priority = EventPriority.HIGHEST, ignoreCancelled = true)
    public void onSpawnBucketFill(PlayerBucketFillEvent event) {
        if (canBypassSpawnProtection(event.getPlayer())) {
            return;
        }
        Block block = event.getBlock();
        if (isInSpawnZone(block.getWorld(), block.getX(), block.getZ())) {
            event.setCancelled(true);
        }
    }

    @EventHandler(priority = EventPriority.HIGHEST, ignoreCancelled = true)
    public void onSpawnBlockIgnite(BlockIgniteEvent event) {
        if (canBypassSpawnProtection(event.getPlayer())) {
            return;
        }
        Block block = event.getBlock();
        if (isInSpawnZone(block.getWorld(), block.getX(), block.getZ())) {
            event.setCancelled(true);
        }
    }

    @EventHandler(priority = EventPriority.HIGHEST, ignoreCancelled = true)
    public void onSpawnFallDamage(org.bukkit.event.entity.EntityDamageEvent event) {
        if (event.getCause() != org.bukkit.event.entity.EntityDamageEvent.DamageCause.FALL) {
            return;
        }
        if (!(event.getEntity() instanceof Player player)) {
            return;
        }
        org.bukkit.Location loc = player.getLocation();
        if (isInSpawnZone(loc.getWorld(), loc.getBlockX(), loc.getBlockZ())) {
            event.setCancelled(true);
        }
    }

    private boolean isInSpawnArea(org.bukkit.World world, int x, int z) {
        return world != null
                && world.getEnvironment() == org.bukkit.World.Environment.NORMAL
                && !world.getName().contains("mine")
                && Math.abs(x) <= SPAWN_PROTECT_RADIUS
                && Math.abs(z) <= SPAWN_PROTECT_RADIUS;
    }

    private void updateSpawnWeather(Player player) {
        if (player == null || !player.isOnline()) {
            return;
        }
        org.bukkit.Location loc = player.getLocation();
        java.util.UUID id = player.getUniqueId();
        if (isInSpawnArea(loc.getWorld(), loc.getBlockX(), loc.getBlockZ())) {
            if (spawnSnowPlayers.add(id) || player.getPlayerWeather() != org.bukkit.WeatherType.DOWNFALL) {
                player.setPlayerWeather(org.bukkit.WeatherType.DOWNFALL);
            }
        } else if (spawnSnowPlayers.remove(id)) {
            player.resetPlayerWeather();
        }
    }

    void startSpawnWeatherTask() {
        plugin.getServer().getScheduler().runTaskTimer(plugin, () -> {
            for (Player player : plugin.getServer().getOnlinePlayers()) {
                updateSpawnWeather(player);
            }
        }, 20L, 20L);
    }

    boolean isInShrekMouth(org.bukkit.Location loc) {
        if (loc == null || loc.getWorld() == null) {
            return false;
        }
        org.bukkit.World w = loc.getWorld();
        if (w.getEnvironment() != org.bukkit.World.Environment.NORMAL || w.getName().contains("mine")) {
            return false;
        }
        double x = loc.getX();
        double y = loc.getY();
        double z = loc.getZ();
        return x >= SHREK_MIN_X && x <= SHREK_MAX_X
                && y >= SHREK_MIN_Y && y <= SHREK_MAX_Y
                && z >= SHREK_MIN_Z && z <= SHREK_MAX_Z;
    }

    static boolean isNaturalSurfaceBlock(org.bukkit.Material mat) {
        return switch (mat) {
            case GRASS_BLOCK, DIRT, COARSE_DIRT, PODZOL, ROOTED_DIRT, MYCELIUM,
                 SAND, RED_SAND, GRAVEL, SNOW, SNOW_BLOCK, POWDER_SNOW,
                 STONE, DEEPSLATE, GRANITE, DIORITE, ANDESITE, TUFF, CALCITE,
                 CLAY, MUD, TERRACOTTA, WHITE_TERRACOTTA, ORANGE_TERRACOTTA,
                 YELLOW_TERRACOTTA, BROWN_TERRACOTTA, RED_TERRACOTTA,
                 LIGHT_GRAY_TERRACOTTA, MOSS_BLOCK, ICE, PACKED_ICE, BLUE_ICE -> true;
            default -> mat.name().endsWith("_LEAVES");
        };
    }

    @EventHandler
    public void onSpawnWeatherQuit(PlayerQuitEvent event) {
        java.util.UUID id = event.getPlayer().getUniqueId();
        spawnSnowPlayers.remove(id);
        plugin.shrekPortalCooldowns.remove(id);
        spawnPvpBarrierMsgCooldown.remove(id);
        insideSpawnArenaPlayers.remove(id);
        plugin.spawnBackLocations.remove(id);
        plugin.activeActionBars.remove(id);
        plugin.hud.forgetNotices(id);
        lastPrivateZoneByPlayer.remove(id);
        insideSpawnZonePlayers.remove(id);
        plugin.actionBarDisabled.remove(id);
        plugin.lastXpBottleThrowAt.remove(id);
        plugin.xpBottleThrowWindow.remove(id);
        plugin.xpBottleViolations.remove(id);
        plugin.airHoverState.remove(id);
        plugin.lastPvpHitAt.remove(id);
        plugin.pvpHitIntervals.remove(id);
        plugin.triggerBotFlags.remove(id);
        org.bukkit.scheduler.BukkitTask t = plugin.activeWarmups.remove(id);
        if (t != null) t.cancel();
    }

    void setSpawnToHighestPointIfNeeded() {
        plugin.getServer().getScheduler().runTaskLater(plugin, () -> {
            java.io.File marker = new java.io.File(plugin.getDataFolder(), ".spawn_highest_v1");
            if (marker.exists()) {
                return;
            }
            org.bukkit.World world = null;
            for (org.bukkit.World w : plugin.getServer().getWorlds()) {
                if (w.getEnvironment() == org.bukkit.World.Environment.NORMAL && !w.getName().contains("mine")) {
                    world = w;
                    break;
                }
            }
            if (world == null) {
                return;
            }
            int bestX = 0;
            int bestZ = 0;
            int bestY = Integer.MIN_VALUE;
            for (int x = -SPAWN_PROTECT_RADIUS; x <= SPAWN_PROTECT_RADIUS; x++) {
                for (int z = -SPAWN_PROTECT_RADIUS; z <= SPAWN_PROTECT_RADIUS; z++) {
                    int y = world.getHighestBlockYAt(x, z);
                    if (y > bestY) {
                        bestY = y;
                        bestX = x;
                        bestZ = z;
                    }
                }
            }
            if (bestY > world.getMinHeight()) {
                world.setSpawnLocation(bestX, bestY + 1, bestZ);
                plugin.getLogger().info("[Spawn] World spawn set to highest point (" + bestX + ", " + (bestY + 1) + ", " + bestZ + ")");
                try {
                    plugin.getDataFolder().mkdirs();
                    marker.createNewFile();
                } catch (java.io.IOException ignored) {
                }
            }
        }, 40L);
    }

    @EventHandler(priority = EventPriority.HIGHEST, ignoreCancelled = true)
    public void onSpawnBlockBurn(BlockBurnEvent event) {
        Block block = event.getBlock();
        if (isInSpawnZone(block.getWorld(), block.getX(), block.getZ())) {
            event.setCancelled(true);
        }
    }

    @EventHandler(priority = EventPriority.HIGHEST, ignoreCancelled = true)
    public void onSpawnEntityExplode(EntityExplodeEvent event) {
        event.blockList().removeIf(b -> isInSpawnZone(b.getWorld(), b.getX(), b.getZ()));
    }

    @EventHandler(priority = EventPriority.HIGHEST, ignoreCancelled = true)
    public void onSpawnBlockExplode(BlockExplodeEvent event) {
        event.blockList().removeIf(b -> isInSpawnZone(b.getWorld(), b.getX(), b.getZ()));
    }

    @EventHandler(priority = EventPriority.HIGHEST, ignoreCancelled = true)
    public void onSpawnFluidFlow(BlockFromToEvent event) {
        Block to = event.getToBlock();
        Block from = event.getBlock();
        if (isInSpawnZone(to.getWorld(), to.getX(), to.getZ())
                && !isInSpawnZone(from.getWorld(), from.getX(), from.getZ())) {
            event.setCancelled(true);
        }
    }

    @EventHandler(priority = EventPriority.HIGHEST, ignoreCancelled = true)
    public void onSpawnPistonExtend(org.bukkit.event.block.BlockPistonExtendEvent event) {
        if (isInSpawnZone(event.getBlock().getWorld(), event.getBlock().getX(), event.getBlock().getZ())) {
            return;
        }
        for (Block b : event.getBlocks()) {
            Block next = b.getRelative(event.getDirection());
            if (isInSpawnZone(next.getWorld(), next.getX(), next.getZ())) {
                event.setCancelled(true);
                return;
            }
        }
    }

    @EventHandler(priority = EventPriority.HIGHEST, ignoreCancelled = true)
    public void onSpawnPistonRetract(org.bukkit.event.block.BlockPistonRetractEvent event) {
        if (isInSpawnZone(event.getBlock().getWorld(), event.getBlock().getX(), event.getBlock().getZ())) {
            return;
        }
        for (Block b : event.getBlocks()) {
            if (isInSpawnZone(b.getWorld(), b.getX(), b.getZ())) {
                event.setCancelled(true);
                return;
            }
        }
    }

    private boolean isInSpawnPvpArena(org.bukkit.Location loc) {
        if (!plugin.spawnPvpArenaEnabled || loc == null || loc.getWorld() == null) {
            return false;
        }
        org.bukkit.World w = loc.getWorld();
        if (w.getEnvironment() != org.bukkit.World.Environment.NORMAL || w.getName().contains("mine")) {
            return false;
        }
        int x = loc.getBlockX();
        int y = loc.getBlockY();
        int z = loc.getBlockZ();
        return x >= plugin.spawnArenaMinX && x <= plugin.spawnArenaMaxX
                && y >= plugin.spawnArenaMinY && y <= plugin.spawnArenaMaxY
                && z >= plugin.spawnArenaMinZ && z <= plugin.spawnArenaMaxZ;
    }

    @EventHandler(priority = EventPriority.HIGHEST, ignoreCancelled = true)
    public void onSpawnPvp(EntityDamageByEntityEvent event) {
        if (!(event.getEntity() instanceof Player victim)) {
            return;
        }
        Player attacker = null;
        if (event.getDamager() instanceof Player p) {
            attacker = p;
        } else if (event.getDamager() instanceof org.bukkit.entity.Projectile proj
                && proj.getShooter() instanceof Player p) {
            attacker = p;
        }
        if (attacker == null) {
            return;
        }
        if (isInSpawnPvpArena(victim.getLocation()) && isInSpawnPvpArena(attacker.getLocation())) {
            // PvP is explicitly allowed inside the configured spawn PvP arena (with keepInventory).
            return;
        }
        if (isInSpawnZone(victim.getWorld(), victim.getLocation().getBlockX(), victim.getLocation().getBlockZ())
                || isInSpawnZone(attacker.getWorld(), attacker.getLocation().getBlockX(), attacker.getLocation().getBlockZ())) {
            event.setCancelled(true);
        }
    }

    @EventHandler(priority = EventPriority.HIGH, ignoreCancelled = false)
    public void onCasinoBlockInteract(org.bukkit.event.player.PlayerInteractEvent event) {
        if (event.getAction() != org.bukkit.event.block.Action.RIGHT_CLICK_BLOCK
                || event.getHand() != org.bukkit.inventory.EquipmentSlot.HAND
                || event.getClickedBlock() == null) {
            return;
        }
        Player player = event.getPlayer();
        if (player.isSneaking() && canBypassSpawnProtection(player)) {
            return;
        }
        org.bukkit.block.Block b = event.getClickedBlock();
        org.bukkit.World w = b.getWorld();
        if (w.getEnvironment() != org.bukkit.World.Environment.NORMAL || w.getName().contains("mine")) {
            return;
        }
        int x = b.getX();
        int y = b.getY();
        int z = b.getZ();
        if (x == 7 && y >= 157 && y <= 159 && (z == -38 || z == -36)) {
            event.setCancelled(true);
            player.performCommand("casino roulette");
        } else if (x >= 3 && x <= 4 && y >= 157 && y <= 158 && z >= -43 && z <= -40) {
            event.setCancelled(true);
            player.performCommand("casino mines");
        }
    }

    private static boolean isProtectedSpawnDecorEntity(EntityType type) {
        return type == EntityType.ITEM_FRAME
                || type == EntityType.GLOW_ITEM_FRAME
                || type == EntityType.ARMOR_STAND
                || type == EntityType.PAINTING;
    }

    private static boolean isSpawnReadOnlyBlock(Material mat) {
        String name = mat.name();
        if (mat == Material.ENDER_CHEST) return false;
        return name.endsWith("_SIGN")
                || name.endsWith("_TRAPDOOR")
                || name.endsWith("_FENCE_GATE")
                || name.endsWith("_DOOR")
                || name.endsWith("_BUTTON")
                || name.endsWith("SHULKER_BOX")
                || name.endsWith("CANDLE")
                || name.endsWith("CANDLE_CAKE")
                || name.startsWith("POTTED_")
                || switch (mat) {
                    case CHISELED_BOOKSHELF, LECTERN, DECORATED_POT, FLOWER_POT,
                         LEVER, REPEATER, COMPARATOR, DAYLIGHT_DETECTOR,
                         NOTE_BLOCK, JUKEBOX, CAMPFIRE, SOUL_CAMPFIRE, CAKE,
                         BELL, RESPAWN_ANCHOR, DRAGON_EGG, BEEHIVE, BEE_NEST,
                         CHEST, TRAPPED_CHEST, BARREL, HOPPER, DROPPER,
                         DISPENSER, FURNACE, BLAST_FURNACE, SMOKER,
                         BREWING_STAND, CRAFTER, SWEET_BERRY_BUSH, CAVE_VINES,
                         CAVE_VINES_PLANT, COMPOSTER -> true;
                    default -> false;
                };
    }

    @EventHandler(priority = EventPriority.HIGHEST, ignoreCancelled = true)
    public void onSpawnBlockInteract(PlayerInteractEvent event) {
        Block block = event.getClickedBlock();
        if (block == null) return;
        Player player = event.getPlayer();
        if (canBypassSpawnProtection(player)) return;
        World w = block.getWorld();
        if (!isInSpawnZone(w, block.getX(), block.getZ())) return;

        if (event.getAction() == Action.PHYSICAL) {
            Material m = block.getType();
            if (m == Material.FARMLAND || m == Material.TURTLE_EGG) {
                event.setCancelled(true);
            }
            return;
        }
        if (event.getAction() != Action.RIGHT_CLICK_BLOCK) return;

        Material mat = block.getType();
        if (mat.name().endsWith("_TRAPDOOR")
                && CasinoRules.isInsideCasinoZone(w.getName(), block.getX(), block.getY(), block.getZ())) {
            event.setCancelled(true);
            plugin.hud.notice(player, plugin.languages.tr(player,
                "§b[Казино] §cНельзя открывать люки в казино",
                "§b[Casino] §cYou cannot open trapdoors in the casino"));
            return;
        }
        if (isSpawnReadOnlyBlock(mat)) {
            event.setCancelled(true);
            plugin.hud.notice(player, plugin.languages.tr(player,
                "§b[Спавн] §cНельзя изменять объекты на спавне",
                "§b[Spawn] §cYou cannot edit objects at spawn"));
        }
    }

    @EventHandler(priority = EventPriority.HIGHEST, ignoreCancelled = true)
    public void onSpawnSignChange(SignChangeEvent event) {
        if (canBypassSpawnProtection(event.getPlayer())) return;
        Block block = event.getBlock();
        if (isInSpawnZone(block.getWorld(), block.getX(), block.getZ())) {
            event.setCancelled(true);
            plugin.hud.notice(event.getPlayer(), plugin.languages.tr(event.getPlayer(),
                "§b[Спавн] §cНельзя редактировать таблички на спавне",
                "§b[Spawn] §cYou cannot edit signs at spawn"));
        }
    }

    @EventHandler(priority = EventPriority.HIGHEST, ignoreCancelled = true)
    public void onSpawnEntityInteract(PlayerInteractEntityEvent event) {
        if (canBypassSpawnProtection(event.getPlayer())) return;
        if (!isProtectedSpawnDecorEntity(event.getRightClicked().getType())) return;
        Location loc = event.getRightClicked().getLocation();
        if (isInSpawnZone(loc.getWorld(), loc.getBlockX(), loc.getBlockZ())) {
            event.setCancelled(true);
        }
    }

    @EventHandler(priority = EventPriority.HIGHEST, ignoreCancelled = true)
    public void onSpawnEntityAtInteract(PlayerInteractAtEntityEvent event) {
        if (canBypassSpawnProtection(event.getPlayer())) return;
        if (!isProtectedSpawnDecorEntity(event.getRightClicked().getType())) return;
        Location loc = event.getRightClicked().getLocation();
        if (isInSpawnZone(loc.getWorld(), loc.getBlockX(), loc.getBlockZ())) {
            event.setCancelled(true);
        }
    }

    @EventHandler(priority = EventPriority.HIGHEST, ignoreCancelled = true)
    public void onSpawnDecorBreak(HangingBreakByEntityEvent event) {
        if (event.getRemover() instanceof Player player && canBypassSpawnProtection(player)) return;
        Location loc = event.getEntity().getLocation();
        if (isInSpawnZone(loc.getWorld(), loc.getBlockX(), loc.getBlockZ())) {
            event.setCancelled(true);
        }
    }

    @EventHandler(priority = EventPriority.HIGHEST, ignoreCancelled = true)
    public void onSpawnDecorDamage(EntityDamageByEntityEvent event) {
        if (!isProtectedSpawnDecorEntity(event.getEntity().getType())) return;
        if (event.getDamager() instanceof Player player && canBypassSpawnProtection(player)) return;
        Location loc = event.getEntity().getLocation();
        if (isInSpawnZone(loc.getWorld(), loc.getBlockX(), loc.getBlockZ())) {
            event.setCancelled(true);
        }
    }
    @EventHandler(priority = EventPriority.HIGHEST, ignoreCancelled = true)
    public void onSpawnMobSpawn(org.bukkit.event.entity.CreatureSpawnEvent event) {
        org.bukkit.Location loc = event.getLocation();
        if (!isInSpawnArea(loc.getWorld(), loc.getBlockX(), loc.getBlockZ())) {
            return;
        }
        if (event.getEntityType() == org.bukkit.entity.EntityType.ARMOR_STAND) {
            return;
        }
        org.bukkit.event.entity.CreatureSpawnEvent.SpawnReason reason = event.getSpawnReason();
        if (reason == org.bukkit.event.entity.CreatureSpawnEvent.SpawnReason.CUSTOM
                || reason == org.bukkit.event.entity.CreatureSpawnEvent.SpawnReason.COMMAND
                || reason == org.bukkit.event.entity.CreatureSpawnEvent.SpawnReason.SPAWNER_EGG
                || reason == org.bukkit.event.entity.CreatureSpawnEvent.SpawnReason.BUCKET) {
            return;
        }
        event.setCancelled(true);
    }

    @EventHandler(priority = EventPriority.LOWEST)
    public void onSpawnKeepInventory(org.bukkit.event.entity.PlayerDeathEvent event) {
        Player player = event.getEntity();
        org.bukkit.Location loc = player.getLocation();
        if (isInSpawnArea(loc.getWorld(), loc.getBlockX(), loc.getBlockZ())) {
            event.setKeepInventory(true);
            event.setKeepLevel(true);
            event.getDrops().clear();
            event.setDroppedExp(0);
        }
    }

    @EventHandler(priority = EventPriority.MONITOR, ignoreCancelled = true)
    public void onBackTeleportMonitor(org.bukkit.event.player.PlayerTeleportEvent event) {
        org.bukkit.Location to = event.getTo();
        if (to == null || to.getWorld() == null) {
            return;
        }
        if (!isInSpawnZone(to.getWorld(), to.getBlockX(), to.getBlockZ())) {
            plugin.spawnBackLocations.remove(event.getPlayer().getUniqueId());
        }
    }

    @EventHandler(priority = EventPriority.HIGH, ignoreCancelled = true)
    public void onSpawnPvpBorderMove(org.bukkit.event.player.PlayerMoveEvent event) {
        org.bukkit.Location from = event.getFrom();
        org.bukkit.Location to = event.getTo();
        if (to == null || (from.getBlockX() == to.getBlockX() && from.getBlockY() == to.getBlockY() && from.getBlockZ() == to.getBlockZ())) {
            return;
        }
        Player player = event.getPlayer();
        boolean wasInArena = isInSpawnPvpArena(from);
        boolean nowInArena = isInSpawnPvpArena(to);
        boolean en = plugin.languages.isEnglish(player);
        if (nowInArena && !wasInArena) {
            if (insideSpawnArenaPlayers.add(player.getUniqueId())) {
                plugin.hud.sendHudActionBar(player, LinkBridgePlugin.AB_PRIO_ZONE, 3000L, en
                    ? "§c[PvP Arena] §fEntered PvP arena §7— items kept on death"
                    : "§c[PvP Арена] §fВход на PvP-арену §7— вещи сохраняются");
                player.playSound(to, org.bukkit.Sound.ITEM_ARMOR_EQUIP_IRON, 0.8f, 1.0f);
            }
        } else if (!nowInArena && wasInArena) {
            if (insideSpawnArenaPlayers.remove(player.getUniqueId())) {
                plugin.hud.sendHudActionBar(player, LinkBridgePlugin.AB_PRIO_ZONE, 2500L, en
                    ? "§a[PvP Arena] §fLeft PvP arena"
                    : "§a[PvP Арена] §fВыход с PvP-арены");
            }
        }
        if (from.getBlockX() == to.getBlockX() && from.getBlockZ() == to.getBlockZ()) {
            return;
        }
        boolean wasInSpawn = isInSpawnZone(from.getWorld(), from.getBlockX(), from.getBlockZ());
        boolean nowInSpawn = isInSpawnZone(to.getWorld(), to.getBlockX(), to.getBlockZ());
        if (nowInSpawn && !wasInSpawn) {
            insideSpawnZonePlayers.add(player.getUniqueId());
            if (!nowInArena) {
                plugin.hud.sendHudActionBar(player, LinkBridgePlugin.AB_PRIO_ZONE, 2800L, en
                    ? "§b[Spawn] §fSafe zone §7— PvP & building disabled"
                    : "§b[Спавн] §fМирная зона §7— PvP и стройка отключены");
            }
        } else if (!nowInSpawn && wasInSpawn) {
            insideSpawnZonePlayers.remove(player.getUniqueId());
            plugin.spawnBackLocations.remove(player.getUniqueId());
            if (!nowInArena) {
                plugin.hud.sendHudActionBar(player, LinkBridgePlugin.AB_PRIO_ZONE, 2200L, en
                    ? "§7Left spawn safe zone"
                    : "§7Вы вышли со спавна");
            }
        }
        if (!nowInSpawn) {
            PlacedPrivateBlock nowZone = plugin.privateBlocks.getProtectingBlock(to);
            String nextId = nowZone != null ? nowZone.id : null;
            String prevId = lastPrivateZoneByPlayer.get(player.getUniqueId());
            if (!java.util.Objects.equals(prevId, nextId)) {
                if (nextId == null) {
                    lastPrivateZoneByPlayer.remove(player.getUniqueId());
                    plugin.hud.sendHudActionBar(player, LinkBridgePlugin.AB_PRIO_ZONE, 2000L, en
                        ? "§7Left protected zone"
                        : "§7Вы вышли из привата");
                } else {
                    lastPrivateZoneByPlayer.put(player.getUniqueId(), nextId);
                    boolean isOwner = nowZone.ownerUuid != null && nowZone.ownerUuid.equals(player.getUniqueId());
                    // The same rule that decides whether the player may build here.
                    boolean mayBuild = plugin.clans.canAccessZone(player.getUniqueId(), nowZone);
                    String owner = (nowZone.ownerName == null || nowZone.ownerName.isBlank()) ? "?" : nowZone.ownerName;
                    if (isOwner) {
                        plugin.hud.sendHudActionBar(player, LinkBridgePlugin.AB_PRIO_ZONE, 2600L, en
                            ? "§a[Private] §fYour core #" + nowZone.blockIndex
                            : "§a[Приват] §fВаш приват #" + nowZone.blockIndex);
                    } else if (mayBuild) {
                        plugin.hud.sendHudActionBar(player, LinkBridgePlugin.AB_PRIO_ZONE, 2600L, en
                            ? "§b[Private] §f" + owner + " §7(member)"
                            : "§b[Приват] §f" + owner + " §7(участник)");
                    } else {
                        plugin.hud.sendHudActionBar(player, LinkBridgePlugin.AB_PRIO_ZONE, 3000L, en
                            ? "§c[Private] §f" + owner + " §7— cannot break blocks"
                            : "§c[Приват] §fЧужой приват: §e" + owner + " §7— нельзя ломать");
                    }
                }
            }
        } else if (lastPrivateZoneByPlayer.remove(player.getUniqueId()) != null) {
            // Silently clear stale private id upon entering spawn.
        }
        if (!nowInSpawn || wasInSpawn || nowInArena) {
            return;
        }
        if (!plugin.pvpCombat.isInPvpCombat(player)) {
            return;
        }
        double dx = from.getX();
        double dz = from.getZ();
        double len = Math.sqrt(dx * dx + dz * dz);
        if (len < 0.001) {
            dx = 1.0;
            dz = 0.0;
        } else {
            dx /= len;
            dz /= len;
        }
        player.setVelocity(new org.bukkit.util.Vector(dx * 0.65, 0.2, dz * 0.65));
        org.bukkit.Particle.DustOptions red =
                new org.bukkit.Particle.DustOptions(org.bukkit.Color.fromRGB(239, 68, 68), 1.4f);
        to.getWorld().spawnParticle(org.bukkit.Particle.DUST, to.getX(), to.getY() + 1.0, to.getZ(), 10, 0.35, 0.6, 0.35, 0.0, red);
        player.playSound(to, org.bukkit.Sound.ITEM_SHIELD_BLOCK, 0.8f, 0.9f);
        long now = System.currentTimeMillis();
        Long until = spawnPvpBarrierMsgCooldown.get(player.getUniqueId());
        if (until == null || now >= until) {
            spawnPvpBarrierMsgCooldown.put(player.getUniqueId(), now + 2000L);
            plugin.hud.notice(player, plugin.languages.tr(player,
                "§c[Спавн] §7Нельзя зайти на спавн в режиме PvP!",
                "§c[Spawn] §7You cannot enter spawn while in PvP combat!"));
        }
    }

    void setupOverworldBorder() {
        plugin.getServer().getScheduler().runTask(plugin, () -> {
            for (org.bukkit.World world : plugin.getServer().getWorlds()) {
                org.bukkit.World.Environment env = world.getEnvironment();
                if (env == org.bukkit.World.Environment.NORMAL && !world.getName().contains("mine")) {
                    org.bukkit.WorldBorder border = world.getWorldBorder();
                    border.setCenter(0, 0);
                    border.setSize(10000);
                    plugin.getLogger().info("[Map] Overworld world border configured to 10000x10000 (±5000) blocks.");
                } else if (env == org.bukkit.World.Environment.NETHER) {
                    org.bukkit.WorldBorder border = world.getWorldBorder();
                    border.setCenter(0, 0);
                    border.setSize(10000);
                    plugin.getLogger().info("[Map] Nether world border configured to 10000x10000 (±5000) blocks.");
                } else if (env == org.bukkit.World.Environment.THE_END) {
                    world.getWorldBorder().reset();
                    plugin.getLogger().info("[Map] End world border reset (unlimited).");
                }
            }
        });
    }

    @SuppressWarnings({"unchecked", "deprecation", "removal"})
    private void disableLocatorBar(World world) {
        if (world == null) return;
        for (String candidate : new String[] { "locator_bar", "minecraft:locator_bar", "locatorBar" }) {
            org.bukkit.GameRule<?> rule = org.bukkit.GameRule.getByName(candidate);
            if (rule != null && rule.getType() == Boolean.class) {
                org.bukkit.GameRule<Boolean> boolRule = (org.bukkit.GameRule<Boolean>) rule;
                if (!Boolean.FALSE.equals(world.getGameRuleValue(boolRule))) {
                    world.setGameRule(boolRule, Boolean.FALSE);
                    plugin.getLogger().info("[World] Disabled player locator bar in world: " + world.getName());
                }
                return;
            }
        }
    }

    void disableLocatorBarInAllWorlds() {
        plugin.getServer().getScheduler().runTask(plugin, () -> {
            for (World world : plugin.getServer().getWorlds()) {
                disableLocatorBar(world);
            }
        });
    }

    @EventHandler
    public void onWorldLoadDisableLocatorBar(WorldLoadEvent event) {
        disableLocatorBar(event.getWorld());
    }
}
