package dev.mcpanel.linkbridge;

import fr.xephi.authme.api.v3.AuthMeApi;
import java.net.URI;
import java.net.http.HttpClient;
import java.net.http.HttpRequest;
import java.net.http.HttpResponse;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;
import java.io.IOException;
import java.time.Duration;
import java.util.ArrayList;
import java.util.HashMap;
import java.util.LinkedHashMap;
import java.util.Date;
import java.util.HashSet;
import java.util.List;
import java.util.Locale;
import java.util.Map;
import java.util.Set;
import java.util.UUID;
import java.util.concurrent.ConcurrentHashMap;
import java.util.concurrent.ConcurrentLinkedQueue;
import java.util.concurrent.CopyOnWriteArrayList;
import java.util.logging.Handler;
import java.util.logging.LogRecord;
import net.kyori.adventure.text.Component;
import net.kyori.adventure.text.event.ClickEvent;
import net.kyori.adventure.text.event.HoverEvent;
import net.kyori.adventure.text.format.NamedTextColor;
import net.kyori.adventure.text.format.TextDecoration;
import org.bukkit.Color;
import org.bukkit.GameMode;
import org.bukkit.Sound;
import org.bukkit.Chunk;
import org.bukkit.Location;
import org.bukkit.Material;
import org.bukkit.NamespacedKey;
import org.bukkit.Particle;
import org.bukkit.World;
import org.bukkit.block.Block;
import org.bukkit.block.BlockFace;
import org.bukkit.block.data.Bisected;
import org.bukkit.block.data.Directional;
import org.bukkit.block.data.type.Bed;
import org.bukkit.block.data.type.Door;
import org.bukkit.command.Command;
import org.bukkit.command.CommandExecutor;
import org.bukkit.command.CommandSender;
import org.bukkit.event.player.PlayerInteractEvent;
import org.bukkit.entity.ArmorStand;
import org.bukkit.entity.Creeper;
import org.bukkit.entity.Entity;
import org.bukkit.entity.ItemFrame;
import org.bukkit.entity.Player;
import org.bukkit.entity.Projectile;
import org.bukkit.entity.TNTPrimed;
import org.bukkit.event.EventHandler;
import org.bukkit.event.EventPriority;
import org.bukkit.event.Listener;
import org.bukkit.event.block.BlockBreakEvent;
import org.bukkit.event.block.BlockBurnEvent;
import org.bukkit.event.block.BlockDispenseEvent;
import org.bukkit.event.block.BlockExplodeEvent;
import org.bukkit.event.block.BlockFromToEvent;
import org.bukkit.event.block.BlockIgniteEvent;
import org.bukkit.event.block.BlockPlaceEvent;
import org.bukkit.event.block.TNTPrimeEvent;
import org.bukkit.event.entity.EntityChangeBlockEvent;
import org.bukkit.event.entity.EntityDamageByEntityEvent;
import org.bukkit.event.entity.EntityDamageEvent;
import org.bukkit.event.entity.EntityExplodeEvent;
import org.bukkit.event.entity.EntityInteractEvent;
import org.bukkit.event.entity.EntityTargetLivingEntityEvent;
import org.bukkit.event.entity.PlayerDeathEvent;
import org.bukkit.event.hanging.HangingBreakByEntityEvent;
import org.bukkit.event.inventory.InventoryClickEvent;
import org.bukkit.event.inventory.InventoryDragEvent;
import org.bukkit.event.inventory.InventoryMoveItemEvent;
import org.bukkit.event.player.PlayerBucketEmptyEvent;
import org.bukkit.event.player.PlayerBucketFillEvent;
import org.bukkit.event.player.PlayerDropItemEvent;
import org.bukkit.event.player.PlayerInteractEntityEvent;
import org.bukkit.event.player.PlayerMoveEvent;
import org.bukkit.event.player.PlayerQuitEvent;
import org.bukkit.event.world.WorldLoadEvent;
import org.bukkit.inventory.Inventory;
import org.bukkit.inventory.InventoryHolder;
import org.bukkit.inventory.ItemStack;
import org.bukkit.inventory.meta.Damageable;
import org.bukkit.inventory.meta.ItemMeta;
import org.bukkit.plugin.java.JavaPlugin;
import org.bukkit.scheduler.BukkitRunnable;

/**
 * Redeems a one-time code, issued by the web panel, against the panel's internal
 * {@code /internal/link/claim} endpoint, and points unlinked players at the panel
 * once they have authenticated.
 *
 * <p>The plugin is deliberately dumb about links: it holds no state about who is
 * linked to what, never sees a password, and never touches the database. The
 * panel is the only source of truth for "which Minecraft account belongs to
 * which panel account". All the plugin does there is prove that the player has
 * already authenticated in-game before it vouches for them.
 *
 * <p>The plugin also measures in-game activity — time online, blocks placed and
 * broken, mobs killed, deaths, distance travelled, items crafted and picked up,
 * fish caught, damage dealt and taken, logins, enchantments, broken tools,
 * animals bred, times slept and advancements earned — and reports the growth
 * since the panel last accepted a report to {@code /internal/stats/report}, so
 * the panel can show per-account statistics. Only events that actually happened
 * are counted: a cancelled break, a teleport, or a look-around that moves nobody
 * adds nothing. Activity only counts after AuthMe has authenticated the player:
 * before that they are standing at the login gate, not playing.
 *
 * <p>Finally, the plugin samples each authenticated player's inventory and
 * reports the latest snapshot — hotbar, main inventory, armor and off hand,
 * with amounts, durability, custom names and enchantments — to
 * {@code /internal/inventory/report}. A snapshot is current state, not a
 * delta: the panel keeps only the newest one. Item textures come straight from
 * the official Minecraft client textures packaged for the server version and are uploaded once per item key to
 * {@code /internal/items/icons}, so an icon always matches the version that
 * produced the snapshot.
 */
public final class LinkBridgePlugin extends JavaPlugin implements CommandExecutor, Listener {

    // Areas: each class holds one part of the game and reaches the others through this plugin.
    final QuestLog questLog = new QuestLog(this);
    final Menus menus = new Menus(this);
    final Economy economy = new Economy(this);
    final Mining mining = new Mining(this);
    final Casino casino = new Casino(this);
    final RaidShop raidShop = new RaidShop(this);
    final BankMenu bankMenu = new BankMenu(this);
    final MarketMenu marketMenu = new MarketMenu(this);
    final Inventories inventories = new Inventories(this);
    final ItemArt itemArt = new ItemArt(this);
    final Deliveries deliveries = new Deliveries(this);
    final CustomItems customItems = new CustomItems(this);
    final Mailbox mailbox = new Mailbox(this);
    final ShopPurchases shopPurchases = new ShopPurchases(this);
    final ReportCommands reportCommands = new ReportCommands(this);
    final Accounts accounts = new Accounts(this);
    final Statistics statistics = new Statistics(this);
    final PvpCombat pvpCombat = new PvpCombat(this);
    final Hud hud = new Hud(this);
    final Languages languages = new Languages(this);
    final HelpMenu helpMenu = new HelpMenu(this);
    final StaffMode staffMode = new StaffMode(this);

    static final String PREFIX = "[Link] ";

    /** Ten server ticks: how often play time is sampled into the counters. */
    private static final long PLAY_TICK_TICKS = 200L;

    /** The latest inventory snapshot the panel accepted, per player UUID. */
    final Map<UUID, String> inventoryAccepted = new ConcurrentHashMap<>();
    /** Epoch millisecond of the last accepted inventory snapshot, per player UUID. */
    final Map<UUID, Long> inventoryAcceptedAt = new ConcurrentHashMap<>();
    /** Snapshots waiting for the panel; the newest body per UUID wins. */
    final Map<UUID, String> inventoryPending = new ConcurrentHashMap<>();
    /** Names seen from a Player object; a quit flush may run after the player is offline. */
    final Map<UUID, String> names = new ConcurrentHashMap<>();

    /**
     * One lock for "compute deltas, send, mark as reported". Two flushes (the
     * timer and a player quitting) must never report the same activity twice,
     * so the whole round trip is serialized here.
     */
    final Object flushLock = new Object();

    private HttpClient http;
    String claimUrl = "";
    String staffLinkUrl = "";
    final Map<UUID, String> staffRanks = new ConcurrentHashMap<>();
    final Set<UUID> vanishedStaff = ConcurrentHashMap.newKeySet();
    NamespacedKey staffActiveKey;
    NamespacedKey staffDemoteResetKey;
    String statusUrl = "";
    private String emailUrl = "";
    String localeUrl = "";
    String localeSetUrl = "";
    String statsUrl = "";
    String marketplaceUrl = "";
    String marketplaceListingsUrl = "";
    String marketplaceBuyUrl = "";
    String marketplaceCancelUrl = "";
    String balanceUrl = "";
    private String skinsSyncUrl = "";
    private String skinsReportUrl = "";
    String inventoryUrl = "";
    String inventoryDeletesUrl = "";
    String iconsUrl = "";
    String bankStatusUrl = "";
    String bankActionUrl = "";
    private final java.util.concurrent.atomic.AtomicBoolean skinSyncRunning = new java.util.concurrent.atomic.AtomicBoolean();
    String pendingBody;
    Path outbox;
    String panelUrl = "";
    String serviceToken = "";
    long cooldownMillis;
    private long statsReportSeconds;
    long inventoryReportSeconds;
    Duration requestTimeout = Duration.ofSeconds(10);
    long lastTickAt = 0;
    String reportsUrl = "";
    String reportsMineUrl = "";
    String reportNotifPendingUrl = "";
    String reportNotifAckUrl = "";
    String reportsReplyUrl = "";
    private String antiCheatAlertUrl = "";
    private final Map<String, Long> antiCheatAlertCooldown = new ConcurrentHashMap<>();
    String authResetsPendingUrl = "";
    String authResetsAckUrl = "";
    long reportCooldownMillis;
    private boolean spawnProtectionEnabled = false;
    private boolean spawnPvpArenaEnabled = false;
    private int spawnArenaMinX, spawnArenaMaxX, spawnArenaMinY, spawnArenaMaxY, spawnArenaMinZ, spawnArenaMaxZ;
    private final java.util.Map<java.util.UUID, Long> spawnPvpBarrierMsgCooldown =
            new java.util.concurrent.ConcurrentHashMap<>();
    private final java.util.Set<java.util.UUID> insideSpawnArenaPlayers =
            java.util.concurrent.ConcurrentHashMap.newKeySet();

    @Override
    public void onEnable() {
        saveDefaultConfig();
        loadSettings();
        outbox = getDataFolder().toPath().resolve("pending-report.json");
        try {
            if (Files.exists(outbox)) pendingBody = Files.readString(outbox);
        } catch (IOException error) {
            throw new IllegalStateException("Cannot read pending coin report; refusing to risk losing it", error);
        }

        if (serviceToken.isBlank() || serviceToken.contains("${")) {
            getLogger().severe("service-token is not set, so /website will refuse every request.");
            getLogger().severe("Set LINK_SERVICE_TOKEN in .env.docker and recreate this container; "
                + "scripts/mc-init.sh generates one.");
        }

        http = HttpClient.newBuilder()
            .connectTimeout(Duration.ofSeconds(5))
            .version(HttpClient.Version.HTTP_1_1)
            .build();

        if (getCommand("website") != null) {
            getCommand("website").setExecutor(this);
            getCommand("website").setTabCompleter((sender, command, alias, args) -> {
                if (!(sender instanceof Player player) || !isAuthenticated(player)) return List.of();
                if (args.length != 1) return List.of();
                String prefix = args[0].toLowerCase(Locale.ROOT);
                return List.of("link", "email").stream().filter(value -> value.startsWith(prefix)).toList();
            });
        }
        if (getCommand("balance") != null) {
            getCommand("balance").setExecutor(this);
            getCommand("balance").setTabCompleter((sender, command, alias, args) -> List.of());
        }
        if (getCommand("sell") != null) {
            getCommand("sell").setExecutor(this);
            getCommand("sell").setTabCompleter((sender, command, alias, args) -> List.of());
        }
        if (getCommand("mail") != null) {
            getCommand("mail").setExecutor(this);
            getCommand("mail").setTabCompleter((sender, command, alias, args) -> {
                if (args.length == 1) {
                    return List.of("claim", "list").stream().filter(s -> s.startsWith(args[0].toLowerCase(Locale.ROOT))).toList();
                }
                return List.of();
            });
        }
        if (getCommand("clan") != null) {
            getCommand("clan").setExecutor(this);
            getCommand("clan").setTabCompleter((sender, command, alias, args) -> {
                if (!(sender instanceof Player player) || !isAuthenticated(player)) return List.of();
                if (args.length == 1) {
                    String prefix = args[0].toLowerCase(Locale.ROOT);
                    return List.of("create", "invite", "join", "leave", "home", "sethome", "bank", "info", "ally", "enemy", "neutral", "disband")
                        .stream().filter(s -> s.startsWith(prefix)).toList();
                }
                if (args.length == 2 && args[0].equalsIgnoreCase("bank")) {
                    String prefix = args[1].toLowerCase(Locale.ROOT);
                    return List.of("deposit", "withdraw", "balance")
                        .stream().filter(s -> s.startsWith(prefix)).toList();
                }
                return List.of();
            });
        }
        if (getCommand("report") != null) {
            getCommand("report").setExecutor(this);
            getCommand("report").setTabCompleter((sender, command, alias, args) -> {
                if (!(sender instanceof Player player) || !isAuthenticated(player)) return List.of();
                if (args.length != 1) return List.of();
                String prefix = args[0].toLowerCase(Locale.ROOT);
                return List.of("bug", "player", "other", "list", "reply").stream().filter(value -> value.startsWith(prefix)).toList();
            });
        }
        if (getCommand("casino") != null) {
            getCommand("casino").setExecutor(this);
            getCommand("casino").setTabCompleter((sender, command, alias, args) -> {
                if (!(sender instanceof Player player) || !isAuthenticated(player)) return List.of();
                if (args.length != 1) return List.of();
                String prefix = args[0].toLowerCase(Locale.ROOT);
                return List.of("roulette", "mines").stream().filter(value -> value.startsWith(prefix)).toList();
            });
        }
        if (getCommand("scoreboard") != null) {
            getCommand("scoreboard").setExecutor(this);
            getCommand("scoreboard").setTabCompleter((sender, command, alias, args) -> {
                if (!(sender instanceof Player player) || !isAuthenticated(player)) return List.of();
                if (args.length != 1) return List.of();
                String prefix = args[0].toLowerCase(Locale.ROOT);
                return List.of("on", "off").stream().filter(value -> value.startsWith(prefix)).toList();
            });
        }
        if (getCommand("tell") != null) {
            getCommand("tell").setExecutor(this);
            getCommand("tell").setTabCompleter((sender, command, alias, args) -> {
                if (!(sender instanceof Player player) || !isAuthenticated(player)) return List.of();
                if (args.length != 1) return List.of();
                String prefix = args[0].toLowerCase(Locale.ROOT);
                List<String> names = new ArrayList<>();
                for (Player online : getServer().getOnlinePlayers()) {
                    if (!online.getUniqueId().equals(player.getUniqueId())
                            && online.getName().toLowerCase(Locale.ROOT).startsWith(prefix)) {
                        names.add(online.getName());
                    }
                }
                return names;
            });
        }
        if (getCommand("reply") != null) {
            getCommand("reply").setExecutor(this);
            getCommand("reply").setTabCompleter((sender, command, alias, args) -> List.of());
        }
        if (getCommand("help") != null) {
            getCommand("help").setExecutor(this);
            getCommand("help").setTabCompleter((sender, command, alias, args) -> {
                if (!(sender instanceof Player player) || !isAuthenticated(player)) return List.of();
                if (args.length != 1) return List.of();
                String prefix = args[0].toLowerCase(Locale.ROOT);
                return List.of("basics", "travel", "spawn", "privates", "economy", "clans", "chat").stream()
                        .filter(topic -> topic.startsWith(prefix))
                        .toList();
            });
        }
        if (getCommand("lang") != null) {
            getCommand("lang").setExecutor(this);
            getCommand("lang").setTabCompleter((sender, command, alias, args) -> {
                if (!(sender instanceof Player player) || !isAuthenticated(player)) return List.of();
                if (args.length != 1) return List.of();
                String prefix = args[0].toLowerCase(Locale.ROOT);
                return List.of("ru", "en").stream().filter(code -> code.startsWith(prefix)).toList();
            });
        }
        if (getCommand("mail") != null) {
            getCommand("mail").setExecutor(this);
        }
        getServer().getScheduler().runTaskTimerAsynchronously(this, mailbox::pollMailNotifications, 100L, 200L);
        if (getCommand("inspect") != null) {
            getCommand("inspect").setExecutor(this);
            getCommand("inspect").setTabCompleter((sender, command, alias, args) -> {
                if (!(sender instanceof Player player) || !isAuthenticated(player) || !player.hasPermission("linkbridge.inspect")) return List.of();
                if (args.length == 1) {
                    String prefix = args[0].toLowerCase(Locale.ROOT);
                    boolean viewerStaff = staffMode.isStaffCharacter(player);
                    return getServer().getOnlinePlayers().stream()
                        .filter(p -> viewerStaff || !vanishedStaff.contains(p.getUniqueId()))
                        .map(Player::getName)
                        .filter(name -> name.toLowerCase(Locale.ROOT).startsWith(prefix))
                        .sorted(String.CASE_INSENSITIVE_ORDER)
                        .toList();
                }
                if (args.length == 2) {
                    String prefix = args[1].toLowerCase(Locale.ROOT);
                    return List.of("inv", "ec").stream().filter(opt -> opt.startsWith(prefix)).toList();
                }
                return List.of();
            });
        }
        if (getCommand("stafflink") != null) {
            getCommand("stafflink").setExecutor(this);
            getCommand("stafflink").setTabCompleter((sender, command, alias, args) -> List.of());
        }
        if (getCommand("vanish") != null) {
            getCommand("vanish").setExecutor(this);
            getCommand("vanish").setTabCompleter((sender, command, alias, args) -> List.of());
        }
        getServer().getPluginManager().registerEvents(this, this);
        getServer().getPluginManager().registerEvents(questLog, this);
        getServer().getPluginManager().registerEvents(menus, this);
        getServer().getPluginManager().registerEvents(economy, this);
        getServer().getPluginManager().registerEvents(mining, this);
        getServer().getPluginManager().registerEvents(bankMenu, this);
        getServer().getPluginManager().registerEvents(marketMenu, this);
        getServer().getPluginManager().registerEvents(mailbox, this);
        getServer().getPluginManager().registerEvents(accounts, this);
        getServer().getPluginManager().registerEvents(statistics, this);
        getServer().getPluginManager().registerEvents(pvpCombat, this);
        getServer().getPluginManager().registerEvents(staffMode, this);
        getServer().getScheduler().runTaskTimerAsynchronously(this, this::syncSkins, 40L, 100L);
        getServer().getScheduler().runTaskTimerAsynchronously(this, this::syncClans, 50L, 200L);

        economy.initializeEconomy();
        economy.initializeEconomyServices();
        shopPurchases.loadPendingPurchases();
        initializePrivateAndMining();
        setupOverworldBorder();
        buildWinterVillageSpawnIfNeeded();
        setSpawnToHighestPointIfNeeded();
        startSpawnWeatherTask();
        startShrekMouthPortalTask();
        spawnLocalizedHolograms();
        disableLocatorBarInAllWorlds();
        pvpCombat.enforceOpAllowlist();
        initBlueMapIntegration();
        lastTickAt = System.currentTimeMillis();
        getServer().getScheduler()
            .runTaskTimerAsynchronously(this, statistics::tickPlayTime, PLAY_TICK_TICKS, PLAY_TICK_TICKS);
        getServer().getScheduler()
            .runTaskTimerAsynchronously(this, () -> statistics.flush(null, requestTimeout),
                statsReportSeconds * 20L, statsReportSeconds * 20L);
        // Bukkit inventories may only be read on the server thread, so the
        // sampler runs there; the actual HTTP work happens off-thread.
        getServer().getScheduler()
            .runTaskTimer(this, inventories::snapshotInventories, 100L, 100L);
        getServer().getScheduler()
            .runTaskTimerAsynchronously(this, inventories::flushInventories, 200L, 200L);
        if (!iconsUrl.isBlank()) {
            getServer().getScheduler()
                .runTaskLaterAsynchronously(this, itemArt::seedBundledIcons, 60L);
        }
        getServer().getScheduler()
            .runTaskTimerAsynchronously(this, this::syncChat, 20L, 20L);
        getServer().getScheduler()
            .runTaskTimerAsynchronously(this, reportCommands::pollReportNotifications, 300L, 300L);
        getServer().getScheduler()
            .runTaskTimerAsynchronously(this, accounts::pollAuthPasswordResets, 100L, 100L);
        setupAdminLogCapture();
        mining.loadDestroyedPickaxes();
        scoreboardOffKey = new NamespacedKey(this, "scoreboard_off");
        actionBarOffKey = new NamespacedKey(this, "actionbar_off");
        playerLangKey = new NamespacedKey(this, "player_lang");
        staffActiveKey = new NamespacedKey(this, "staff_active");
        staffDemoteResetKey = new NamespacedKey(this, "staff_demote_reset");
        getServer().getScheduler().runTaskTimerAsynchronously(this, this::refreshServerRules, 1L, 20L * 60L);
        getServer().getScheduler()
            .runTaskTimerAsynchronously(this, this::syncAdmin, 25L, 25L);
        getServer().getScheduler()
            .runTaskTimer(this, hud::updateTabList, 10L, 20L);
        getServer().getScheduler()
            .runTaskTimer(this, shopPurchases::tickPurchases, 100L, 100L);
        getServer().getScheduler()
            .runTaskTimer(this, hud::updateAeroScoreboards, 20L, 20L);
        getServer().getScheduler()
            .runTaskTimer(this, inventories::refreshInspectGuis, 20L, 20L);
        getServer().getScheduler()
            .runTaskTimer(this, pvpCombat::checkAirStuckPlayers, 20L, 10L);
        getServer().getScheduler()
            .runTaskTimerAsynchronously(this, hud::refreshScoreboardBalances, 40L, 40L);
        getServer().getScheduler()
            .runTaskTimer(this, pvpCombat::tickPvpCombat, 5L, 5L);
    }

    @Override
    public void onDisable() {
        pluginShuttingDown = true;
        removeLocalizedHolograms();
        pvpCombat.clearAllPvpCombatTags();
        if (adminLog4jAppender != null) {
            try {
                org.apache.logging.log4j.core.LoggerContext context =
                    (org.apache.logging.log4j.core.LoggerContext) org.apache.logging.log4j.LogManager.getContext(false);
                context.getConfiguration().getRootLogger().removeAppender(adminLog4jAppender.getName());
                adminLog4jAppender.stop();
                context.updateLoggers();
            } catch (Throwable ignored) {}
        }
        if (adminLogHandler != null) {
            try {
                java.util.logging.Logger.getLogger("").removeHandler(adminLogHandler);
            } catch (Exception ignored) {}
        }
        for (ActiveBreach breach : activeBreaches.values()) {
            reconstructBreachedZone(breach, true);
        }
        activeBreaches.clear();
        for (org.bukkit.scheduler.BukkitTask task : activeTeleportWarmups.values()) {
            try { task.cancel(); } catch (Exception ignored) {}
        }
        activeTeleportWarmups.clear();

        // One last attempt so a restart does not lose this run's activity. A short
        // timeout keeps the shutdown quick when the panel is down.
        try {
            statistics.flush(null, Duration.ofSeconds(3));
            economy.flushEconomy(Duration.ofSeconds(3));
        } catch (Exception ignored) {
            // Nothing useful to do on the way down.
        }
        // Same for inventories: hand in the current snapshot of everyone still
        // online so the panel shows what they were actually carrying. One
        // request per player, so the whole pass is bounded by a deadline
        // instead of multiplying a timeout by the number of players; the
        // background sender would have caught them otherwise.
        try {
            if (!inventoryUrl.isBlank()) {
                long deadline = System.currentTimeMillis() + 3000;
                for (Player player : getServer().getOnlinePlayers()) {
                    if (System.currentTimeMillis() >= deadline) {
                        break;
                    }
                    if (!isAuthenticated(player)) {
                        continue;
                    }
                    post(inventoryUrl, inventories.inventorySnapshot(player), Duration.ofSeconds(1));
                }
            }
        } catch (Exception ignored) {
            // Nothing useful to do on the way down.
        }
        try {
            if (http instanceof AutoCloseable closeable) {
                closeable.close();
            }
        } catch (Exception ignored) {
            // Nothing useful to do on the way down.
        }
    }

    /** Bukkit keeps getFile() to the plugin class itself. */
    java.io.File jarFile() {
        return getFile();
    }

    private void loadSettings() {
        String base = getConfig().getString("api-base", "http://app:8080");
        base = base == null ? "" : base.trim().replaceAll("/+$", "");
        claimUrl = base + "/internal/link/claim";
        staffLinkUrl = base + "/internal/staff/link/claim";
        statusUrl = base + "/internal/link/status";
        emailUrl = base + "/internal/link/email";
        localeUrl = base + "/internal/locale";
        localeSetUrl = base + "/internal/locale/set";
        statsUrl = base + "/internal/stats/report";
        marketplaceUrl = base + "/internal/marketplace";
        marketplaceListingsUrl = base + "/internal/marketplace/listings";
        marketplaceBuyUrl = base + "/internal/marketplace/buy";
        marketplaceCancelUrl = base + "/internal/marketplace/cancel";
        balanceUrl = base + "/internal/balance";
        skinsSyncUrl = base + "/internal/skins/sync";
        skinsReportUrl = base + "/internal/skins/report";
        inventoryUrl = base + "/internal/inventory/report";
        inventoryDeletesUrl = base + "/internal/inventory/deletions";
        iconsUrl = base + "/internal/items/icons";
        bankStatusUrl = base + "/internal/bank/status";
        bankActionUrl = base + "/internal/bank/action";
        reportsUrl = base + "/internal/reports";
        reportsMineUrl = base + "/internal/reports/mine";
        reportNotifPendingUrl = base + "/internal/reports/notifications/pending";
        reportNotifAckUrl = base + "/internal/reports/notifications/ack";
        reportsReplyUrl = base + "/internal/reports/reply";
        antiCheatAlertUrl = base + "/internal/anticheat/alert";
        authResetsPendingUrl = base + "/internal/auth/resets/pending";
        authResetsAckUrl = base + "/internal/auth/resets/ack";

        String panel = getConfig().getString("panel-url", "");
        panelUrl = panel == null ? "" : panel.trim();

        String token = getConfig().getString("service-token", "");
        serviceToken = token == null ? "" : token.trim();

        cooldownMillis = Math.max(0, getConfig().getInt("cooldown-seconds", 3)) * 1000L;
        statsReportSeconds = Math.max(1, getConfig().getInt("stats-report-seconds", 5));
        inventoryReportSeconds = Math.max(5, getConfig().getInt("inventory-report-seconds", 60));
        reportCooldownMillis = Math.max(0, getConfig().getInt("report-cooldown-seconds", 60)) * 1000L;
        requestTimeout = Duration.ofSeconds(Math.max(1, getConfig().getInt("timeout-seconds", 10)));
        spawnProtectionEnabled = getConfig().getBoolean("spawn-protection-enabled", false);
        spawnPvpArenaEnabled = getConfig().getBoolean("spawn-pvp-arena.enabled", false);
        spawnArenaMinX = Math.min(getConfig().getInt("spawn-pvp-arena.min-x", 0), getConfig().getInt("spawn-pvp-arena.max-x", 0));
        spawnArenaMaxX = Math.max(getConfig().getInt("spawn-pvp-arena.min-x", 0), getConfig().getInt("spawn-pvp-arena.max-x", 0));
        spawnArenaMinY = Math.min(getConfig().getInt("spawn-pvp-arena.min-y", 0), getConfig().getInt("spawn-pvp-arena.max-y", 0));
        spawnArenaMaxY = Math.max(getConfig().getInt("spawn-pvp-arena.min-y", 0), getConfig().getInt("spawn-pvp-arena.max-y", 0));
        spawnArenaMinZ = Math.min(getConfig().getInt("spawn-pvp-arena.min-z", 0), getConfig().getInt("spawn-pvp-arena.max-z", 0));
        spawnArenaMaxZ = Math.max(getConfig().getInt("spawn-pvp-arena.min-z", 0), getConfig().getInt("spawn-pvp-arena.max-z", 0));
    }

    @Override
    public boolean onCommand(CommandSender sender, Command command, String label, String[] args) {
        if (!(sender instanceof Player player)) {
            sender.sendMessage(PREFIX + "Эта команда доступна только в игре. / This command can only be used in game.");
            return true;
        }

        // Second half of the gate. AuthMe already refuses every command that is
        // not in settings.restrictions.allowCommands while a player is not
        // authenticated, and /website is deliberately absent from that list — but an
        // authorisation decision must never rest on a config file alone.
        if (!isAuthenticated(player)) {
            player.sendMessage(languages.tr(player,
                "§c[Привязка] Сначала войдите в аккаунт (/login), затем повторите команду.",
                PREFIX + "Log in first, then try again."));
            return true;
        }

        if (command.getName().equalsIgnoreCase("rtp")) {
            if (!checkCombatAndCooldown(player, rtpCooldownUntil, 3600_000L, "RTP")) {
                return true;
            }
            org.bukkit.World overworld = null;
            for (org.bukkit.World w : getServer().getWorlds()) {
                if (w.getEnvironment() == org.bukkit.World.Environment.NORMAL && !w.getName().contains("mine")) {
                    overworld = w;
                    break;
                }
            }
            if (overworld == null) {
                player.sendMessage(languages.tr(player, "§c[RTP] Основной мир не найден.", "§c[RTP] Overworld not found."));
                return true;
            }
            boolean far = args.length >= 1 && args[0].equalsIgnoreCase("far");
            final org.bukkit.World targetWorld = overworld;
            startTeleportWarmup(player, far ? "RTP Far" : "RTP", () -> {
                rtpCooldownUntil.put(player.getUniqueId(), System.currentTimeMillis() + 3600_000L);
                if (far) {
                    player.sendMessage(languages.tr(player, "§b[RTP] §7Ищу безопасную точку за пределами карты (1100–4800 блоков)...", "§b[RTP] §7Searching for a safe spot outside the map (1100-4800 blocks)..."));
                    teleportRandom(player, targetWorld, 1100.0, 4800.0, 10);
                } else {
                    player.sendMessage(languages.tr(player, "§b[RTP] §7Ищу безопасную точку в пределах карты (200–950 блоков)...", "§b[RTP] §7Searching for a safe spot inside the map (200-950 blocks)..."));
                    teleportRandom(player, targetWorld, 200.0, 950.0, 10);
                }
            });
            return true;
        }
        if (command.getName().equalsIgnoreCase("spawn")) {
            if (!checkCombatAndCooldown(player, spawnBedCooldownUntil, 60_000L, languages.tr(player, "Спавн/Кровать", "Spawn/Bed"))) {
                return true;
            }
            org.bukkit.World overworld = null;
            for (org.bukkit.World w : getServer().getWorlds()) {
                if (w.getEnvironment() == org.bukkit.World.Environment.NORMAL && !w.getName().contains("mine")) {
                    overworld = w;
                    break;
                }
            }
            if (overworld == null) {
                player.sendMessage(languages.tr(player, "§c[Спавн] Мир спавна не найден.", "§c[Spawn] Spawn world not found."));
                return true;
            }
            org.bukkit.Location spawn = overworld.getSpawnLocation().clone();
            spawn.setX(spawn.getBlockX() + 0.5);
            spawn.setZ(spawn.getBlockZ() + 0.5);
            startTeleportWarmup(player, languages.tr(player, "спавн", "spawn"), () -> {
                org.bukkit.Location origin = player.getLocation().clone();
                boolean canReturn = origin.getWorld() != null
                    && !isInSpawnZone(origin.getWorld(), origin.getBlockX(), origin.getBlockZ())
                    && !"mine_world".equals(origin.getWorld().getName());
                spawnBedCooldownUntil.put(player.getUniqueId(), System.currentTimeMillis() + 60_000L);
                player.teleport(spawn);
                if (canReturn) {
                    spawnBackLocations.put(player.getUniqueId(), origin);
                }
                player.playSound(spawn, org.bukkit.Sound.ENTITY_ENDERMAN_TELEPORT, 0.8f, 1.1f);
                player.sendMessage(canReturn
                    ? languages.tr(player,
                        "§b[Спавн] §7Вы телепортированы на спавн. Вернуться обратно: §f/back§7 (пока вы на спавне).",
                        "§b[Spawn] §7Teleported to spawn. Return with §f/back§7 while inside spawn.")
                    : languages.tr(player, "§b[Спавн] §7Вы телепортированы на спавн.", "§b[Spawn] §7Teleported to spawn."));
            });
            return true;
        }
        if (command.getName().equalsIgnoreCase("back")) {
            UUID backId = player.getUniqueId();
            if (pvpCombat.isInPvpCombat(player)) {
                player.sendMessage(languages.tr(player,
                    "§c[Назад] §7Нельзя телепортироваться в режиме PvP!",
                    "§c[Back] §7You cannot teleport while in PvP combat!"));
                return true;
            }
            if (!isInSpawnZone(player.getWorld(), player.getLocation().getBlockX(), player.getLocation().getBlockZ())) {
                spawnBackLocations.remove(backId);
                player.sendMessage(languages.tr(player,
                    "§e[Назад] §7Команда /back работает только пока вы на спавне после /spawn.",
                    "§e[Back] §7/back only works while you are still at spawn after /spawn."));
                return true;
            }
            org.bukkit.Location saved = spawnBackLocations.get(backId);
            if (saved == null || saved.getWorld() == null) {
                spawnBackLocations.remove(backId);
                player.sendMessage(languages.tr(player,
                    "§e[Назад] §7Некуда возвращаться — сначала используйте /spawn из мира.",
                    "§e[Back] §7No previous location saved — use /spawn from outside spawn first."));
                return true;
            }
            final org.bukkit.Location backTarget = saved.clone();
            startTeleportWarmup(player, languages.tr(player, "прежнюю точку", "previous location"), () -> {
                if (!player.isOnline() || pvpCombat.isInPvpCombat(player)) {
                    return;
                }
                if (!isInSpawnZone(player.getWorld(), player.getLocation().getBlockX(), player.getLocation().getBlockZ())) {
                    spawnBackLocations.remove(backId);
                    player.sendMessage(languages.tr(player,
                        "§e[Назад] §7Вы покинули спавн — возврат отменён.",
                        "§e[Back] §7You left spawn — return cancelled."));
                    return;
                }
                spawnBackLocations.remove(backId);
                player.teleport(backTarget);
                player.playSound(backTarget, org.bukkit.Sound.ENTITY_ENDERMAN_TELEPORT, 0.8f, 1.0f);
                player.sendMessage(languages.tr(player,
                    "§a[Назад] §7Вы вернулись на прежнюю точку.",
                    "§a[Back] §7Returned to your previous location."));
            });
            return true;
        }
        if (command.getName().equalsIgnoreCase("bed")) {
            if (!checkCombatAndCooldown(player, spawnBedCooldownUntil, 60_000L, languages.tr(player, "Спавн/Кровать", "Spawn/Bed"))) {
                return true;
            }
            org.bukkit.Location respawn = player.getRespawnLocation();
            if (respawn == null || respawn.getWorld() == null) {
                player.sendMessage(languages.tr(player,
                    "§e[Кровать] §7У вас не установлена точка возрождения (поспите в кровати или зарядите якорь).",
                    "§e[Bed] §7You have no respawn point set (sleep in a bed or charge a respawn anchor)."));
                return true;
            }
            org.bukkit.Location target = respawn.clone();
            startTeleportWarmup(player, languages.tr(player, "кровать", "bed"), () -> {
                spawnBedCooldownUntil.put(player.getUniqueId(), System.currentTimeMillis() + 60_000L);
                player.teleport(target);
                player.playSound(target, org.bukkit.Sound.ENTITY_ENDERMAN_TELEPORT, 0.8f, 1.0f);
                player.sendMessage(languages.tr(player, "§a[Кровать] §7Вы телепортированы к точке возрождения.", "§a[Bed] §7Teleported to your respawn point."));
            });
            return true;
        }
        if (command.getName().equalsIgnoreCase("help")) {
            helpMenu.helpCommand(player, args);
            return true;
        }
        if (command.getName().equalsIgnoreCase("lang")) {
            languages.langCommand(player, args);
            return true;
        }
        if (command.getName().equalsIgnoreCase("mail")) {
            mailbox.mailCommand(player);
            return true;
        }
        if (command.getName().equalsIgnoreCase("casino")) {
            casino.casinoCommand(player, label, args);
            return true;
        }

        if(command.getName().equalsIgnoreCase("services")) {
            if(!accounts.allowAttempt(player.getUniqueId())) {
                player.sendMessage(languages.tr(player, "§e[Услуги] Подождите пару секунд и повторите.", "[Economy] Wait a few seconds and try again."));
                return true;
            }
            economy.serviceCommand(player,args);return true;
        }
        if (command.getName().equalsIgnoreCase("quests")) {
            if (args.length > 2 || (args.length >= 1 && !args[0].equalsIgnoreCase("start")) || (args.length == 2 && !QuestRules.isDailyKind(args[1].toLowerCase(Locale.ROOT)))) {
                player.sendMessage(languages.tr(player,
                    "§e[Квесты] Использование: /quests (меню) или /quests start [hunting|fishing|farming|mining|lumberjack|smelting|ranching]",
                    "[Quests] Usage: /quests (opens visual GUI) or /quests start [hunting|fishing|farming|mining|lumberjack|smelting|ranching]"));
                return true;
            }
            if (!accounts.allowAttempt(player.getUniqueId())) {
                player.sendMessage(languages.tr(player, "§e[Квесты] Подождите пару секунд и повторите.", "[Quests] Wait a few seconds and try again."));
                return true;
            }
            if (args.length == 0) {
                questLog.openQuestsGui(player, 0);
                return true;
            }
            questLog.queryContract(player, true, true, args.length == 2 ? args[1].toLowerCase(Locale.ROOT) : "hunting");
            return true;
        }
        if (command.getName().equalsIgnoreCase("balance")) {
            if (args.length != 0) {
                player.sendMessage(languages.tr(player, "§e[Монеты] Использование: /bal или /balance", "[Coins] Usage: /bal or /balance"));
                return true;
            }
            bankMenu.showBalance(player);
            return true;
        }
        if (command.getName().equalsIgnoreCase("report")) {
            reportCommands.reportCommand(player, args);
            return true;
        }
        if (command.getName().equalsIgnoreCase("scoreboard")) {
            hud.scoreboardCommand(player, args);
            return true;
        }
        if (command.getName().equalsIgnoreCase("actionbar")) {
            hud.actionBarCommand(player, args);
            return true;
        }
        if (command.getName().equalsIgnoreCase("inspect")) {
            inventories.inspectCommand(player, args);
            return true;
        }
        if (command.getName().equalsIgnoreCase("stafflink")) {
            staffMode.staffLinkCommand(player, args);
            return true;
        }
        if (command.getName().equalsIgnoreCase("vanish")) {
            staffMode.vanishCommand(player);
            return true;
        }
        if (command.getName().equalsIgnoreCase("tell")) {
            tellCommand(player, args);
            return true;
        }
        if (command.getName().equalsIgnoreCase("reply")) {
            replyCommand(player, args);
            return true;
        }
        if (command.getName().equalsIgnoreCase("sell")) {
            if (!accounts.allowAttempt(player.getUniqueId())) {
                player.sendMessage(languages.tr(player, "§e[Маркет] Подождите пару секунд и повторите.", "[Market] Wait a few seconds and try again."));
                return true;
            }
            marketMenu.sellCommand(player, args);
            return true;
        }
        if (command.getName().equalsIgnoreCase("market") || command.getName().equalsIgnoreCase("ah")) {
            if (!accounts.allowAttempt(player.getUniqueId())) {
                player.sendMessage(languages.tr(player, "§e[Маркет] Подождите пару секунд и повторите.", "[Market] Wait a few seconds and try again."));
                return true;
            }
            marketMenu.marketCommand(player, args);
            return true;
        }
        if (command.getName().equalsIgnoreCase("ps") || command.getName().equalsIgnoreCase("private") || command.getName().equalsIgnoreCase("protection")) {
            if (!accounts.allowAttempt(player.getUniqueId())) {
                player.sendMessage(languages.tr(player, "§e[Приват] Подождите пару секунд и повторите.", "[Private] Wait a few seconds and try again."));
                return true;
            }
            psCommand(player, args);
            return true;
        }
        if (command.getName().equalsIgnoreCase("home")) {
            if (!accounts.allowAttempt(player.getUniqueId())) {
                player.sendMessage(languages.tr(player, "§e[Приват] Подождите пару секунд и повторите.", "[Private] Wait a few seconds and try again."));
                return true;
            }
            String targetIndex = (args.length >= 1) ? args[0] : "1";
            psCommand(player, new String[]{"tp", targetIndex});
            return true;
        }
        if (command.getName().equalsIgnoreCase("mine")) {
            if (!accounts.allowAttempt(player.getUniqueId())) {
                player.sendMessage(languages.tr(player, "§e[Шахта] Подождите пару секунд и повторите.", "[Mine] Wait a few seconds and try again."));
                return true;
            }
            mining.mineCommand(player, args);
            return true;
        }
        if (command.getName().equalsIgnoreCase("minershop")) {
            if (!accounts.allowAttempt(player.getUniqueId())) {
                player.sendMessage(languages.tr(player, "§e[Шахта] Подождите пару секунд и повторите.", "[Miners] Wait a few seconds and try again."));
                return true;
            }
            mining.minershopCommand(player, args);
            return true;
        }
        if (command.getName().equalsIgnoreCase("raid")) {
            if (!accounts.allowAttempt(player.getUniqueId())) {
                player.sendMessage(languages.tr(player, "§e[Рейд] Подождите пару секунд и повторите.", "[Raid] Wait a few seconds and try again."));
                return true;
            }
            raidShop.raidCommand(player, args);
            return true;
        }
        if (command.getName().equalsIgnoreCase("mail")) {
            if (!accounts.allowAttempt(player.getUniqueId())) {
                player.sendMessage(languages.tr(player, "§e[Почта] Подождите пару секунд и повторите.", "[Mail] Wait a few seconds and try again."));
                return true;
            }
            mailbox.handleMailCommand(player, args);
            return true;
        }
        if (command.getName().equalsIgnoreCase("clan") || command.getName().equalsIgnoreCase("f") || command.getName().equalsIgnoreCase("faction") || command.getName().equalsIgnoreCase("clans")) {
            if (!accounts.allowAttempt(player.getUniqueId())) {
                player.sendMessage(languages.tr(player, "§e[Кланы] Подождите пару секунд и повторите.", "[Clan] Wait a few seconds and try again."));
                return true;
            }
            handleClanCommand(player, args);
            return true;
        }
        if (command.getName().equalsIgnoreCase("bank") || command.getName().equalsIgnoreCase("ebank") || command.getName().equalsIgnoreCase("webbank")) {
            if (!accounts.allowAttempt(player.getUniqueId())) {
                player.sendMessage(languages.tr(player, "§e[Веб-банк] Подождите пару секунд и повторите.", "[Bank] Wait a few seconds and try again."));
                return true;
            }
            bankMenu.handleBankCommand(player, args);
            return true;
        }

        boolean emailRequest = args.length == 1 && args[0].equalsIgnoreCase("email");
        boolean linkRequest = args.length == 2 && args[0].equalsIgnoreCase("link");
        if (!emailRequest && !linkRequest) {
            player.sendMessage(languages.tr(player,
                "§b[Привязка] §7Использование: §f/website link <код> §7или §f/website email",
                PREFIX + "Usage: /website link <code> or /website email"));
            player.sendMessage(languages.tr(player,
                "§b[Привязка] §7Возьмите код в личном кабинете на сайте и введите его здесь.",
                PREFIX + "Get a code on the website, then type it here."));
            return true;
        }

        if (serviceToken.isBlank() || serviceToken.contains("${")) {
            player.sendMessage(languages.tr(player,
                "§c[Привязка] Веб-команды на этом сервере не настроены.",
                PREFIX + "Website commands are not configured on this server."));
            return true;
        }

        String code = linkRequest ? args[1].trim().toUpperCase(Locale.ROOT) : "";
        if (linkRequest && (code.isEmpty() || code.length() > 32)) {
            player.sendMessage(languages.tr(player,
                "§c[Привязка] Не похоже на код привязки.",
                PREFIX + "That does not look like a link code."));
            return true;
        }

        UUID uuid = player.getUniqueId();
        if (!accounts.allowAttempt(uuid)) {
            player.sendMessage(languages.tr(player,
                "§e[Привязка] Слишком много попыток. Подождите пару секунд и повторите.",
                PREFIX + "Too many attempts. Wait a few seconds and try again."));
            return true;
        }

        String uuidText = uuid.toString();
        String username = player.getName();

        player.sendMessage(languages.tr(player,
            emailRequest ? "§b[Привязка] §7Проверяем привязанную почту..." : "§b[Привязка] §7Проверяем код привязки...",
            PREFIX + (emailRequest ? "Checking your linked website email..." : "Checking that code...")));

        // Network I/O must never run on the server thread.
        getServer().getScheduler().runTaskAsynchronously(this, () -> {
            HttpResponse<String> emailResponse = emailRequest
                ? post(emailUrl, "{\"uuid\":\"" + jsonEscape(uuidText) + "\"}", requestTimeout)
                : null;
            int status = emailRequest
                ? (emailResponse == null ? -1 : emailResponse.statusCode())
                : accounts.claim(code, uuidText, username);
            String hint = emailResponse == null ? "" : emailResponse.body().trim();
            try {
                if (!isEnabled()) {
                    return;
                }
                getServer().getScheduler().runTask(this, () -> {
                    // Do not deliver a private hint after logout or disconnect.
                    if (!player.isOnline() || !isAuthenticated(player)) return;
                    if (emailRequest) accounts.respondEmail(player, status, hint);
                    else accounts.respond(player, status);
                });
            } catch (Exception ignored) {
                // The plugin is shutting down; the player keeps the "checking" line.
            }
        });

        return true;
    }

    void updateBlueMapPlayerVisibility(Player player, boolean visible) {
        if (player == null) return;
        try {
            de.bluecolored.bluemap.api.BlueMapAPI.getInstance().ifPresent(api ->
                api.getWebApp().setPlayerVisibility(player.getUniqueId(), visible)
            );
        } catch (Throwable ignored) {}
    }
    final Object economyLock = new Object();
    final Map<EconomyKey, EconomyCount> economyCounts = new LinkedHashMap<>();
    final Map<UUID, Long> lastActive = new ConcurrentHashMap<>();
    final Map<UUID, com.google.gson.JsonObject> contracts = new ConcurrentHashMap<>();
    private final Map<UUID, Location> lastRewardKill = new ConcurrentHashMap<>();
    private final Map<UUID, Long> lastRewardKillAt = new ConcurrentHashMap<>();
    String economyBase;
    String internalBase;
    private final Map<String, PlacedPrivateBlock> placedPrivateBlocks = new ConcurrentHashMap<>();
    final Map<String, OwnedPrivateMeta> ownedPrivateBlocks = new ConcurrentHashMap<>();
    volatile boolean privateOwnershipLoaded = false;
    final Map<UUID, Long> activeMineExpeditions = new ConcurrentHashMap<>();
    final Map<UUID, Location> mineReturnLocations = new ConcurrentHashMap<>();
    final Map<UUID, net.kyori.adventure.bossbar.BossBar> expeditionBossBars = new ConcurrentHashMap<>();
    private final Map<Location, RegeneratingOreNode> regeneratingNodes = new ConcurrentHashMap<>();
    private final Map<UUID, PlacedPrivateBlock> activeCoreGuis = new ConcurrentHashMap<>();
    private final Map<UUID, PlacedPrivateBlock> activeGuiClickedCores = new ConcurrentHashMap<>();
    final Map<String, ActiveBreach> activeBreaches = new ConcurrentHashMap<>();
    private final List<PrimedCharge> primedCharges = new CopyOnWriteArrayList<>();
    private NamespacedKey creeperTriggerKey;
    private NamespacedKey raidTntKey;
    private NamespacedKey breachZoneKey;
    private final Map<String, String> activeRaidTntBlocks = new ConcurrentHashMap<>();
    final Map<UUID, org.bukkit.scheduler.BukkitTask> activeTeleportWarmups = new ConcurrentHashMap<>();
    final Map<UUID, Long> teleportCooldowns = new ConcurrentHashMap<>();
    final Map<UUID, Long> lastCombatMillis = new ConcurrentHashMap<>();

    volatile boolean pluginShuttingDown = false;
    private volatile int lastLoggedPrivateBlockCount = -1;
    final Map<UUID, PvpCombatTag> pvpCombatTags = new ConcurrentHashMap<>();
    final Set<UUID> autoQuestInFlight = ConcurrentHashMap.newKeySet();

    final Map<UUID, com.google.gson.JsonObject> repairQuotes = new ConcurrentHashMap<>();
    /** The panel is the only authority on prices; this keeps the plugin's copy current. */
    private void refreshServerRules() {
        if (internalBase == null || internalBase.isBlank() || serviceToken.isBlank() || serviceToken.contains("${")) return;
        HttpRequest request = HttpRequest.newBuilder(URI.create(internalBase + "/rules"))
            .timeout(requestTimeout).header("Authorization", "Bearer " + serviceToken).GET().build();
        http.sendAsync(request, HttpResponse.BodyHandlers.ofString()).whenComplete((answer, error) -> {
            if (error != null || answer.statusCode() != 200) return; // Asked again soon; the last rules hold.
            try {
                ServerRules.current = ServerRules.parse(answer.body());
            } catch (RuntimeException invalid) {
                getLogger().warning("[Rules] The panel sent rules this plugin cannot use; keeping the last ones: " + invalid);
            }
        });
    }

    // --- Measuring and reporting statistics -----------------------------------

    /**
     * Fails closed, like the /website gate: until AuthMe has proved who the player
     * is, their activity is not credited to the linked account.
     */
    boolean isAuthenticated(Player player) {
        AuthMeApi authMe = AuthMeApi.getInstance();
        return authMe != null && authMe.isAuthenticated(player);
    }

    final Map<UUID, Long> lastPvpHitAt = new ConcurrentHashMap<>();
    final Map<UUID, java.util.Deque<Long>> pvpHitIntervals = new ConcurrentHashMap<>();
    final Map<UUID, Integer> triggerBotFlags = new ConcurrentHashMap<>();

    volatile boolean trustedConsoleDispatch = false;

    final Map<UUID, Long> lastXpBottleThrowAt = new ConcurrentHashMap<>();
    final Map<UUID, java.util.Deque<Long>> xpBottleThrowWindow = new ConcurrentHashMap<>();
    final Map<UUID, Integer> xpBottleViolations = new ConcurrentHashMap<>();
    final Map<UUID, AirHoverInfo> airHoverState = new ConcurrentHashMap<>();

    /** Read and save skin choices off-thread; touch live Player objects only on the server thread. */
    private void syncSkins() {
        if (!skinSyncRunning.compareAndSet(false, true)) return;
        try {
            HttpResponse<String> response = post(skinsSyncUrl, "{}", requestTimeout);
            if (response == null || response.statusCode() != 200 || response.body().length() > 1024 * 1024) return;
            var skins = net.skinsrestorer.api.SkinsRestorerProvider.get();
            var tasks = com.google.gson.JsonParser.parseString(response.body()).getAsJsonArray();
            for (var item : tasks) {
                try {
                    var task = item.getAsJsonObject();
                    UUID uuid = UUID.fromString(task.get("uuid").getAsString());
                    String username = task.get("username").getAsString();
                    String requestId = task.get("request_id").isJsonNull() ? null : task.get("request_id").getAsString();
                    net.skinsrestorer.api.property.SkinProperty property;
                    if (requestId != null) {
                        property = net.skinsrestorer.api.property.SkinProperty.of(
                            task.get("value").getAsString(), task.get("signature").getAsString());
                        String name = "panel_" + uuid.toString().replace("-", "");
                        skins.getSkinStorage().setCustomSkinData(name, property);
                        skins.getPlayerStorage().setSkinIdOfPlayer(uuid,
                            net.skinsrestorer.api.property.SkinIdentifier.ofCustom(name));
                        var saved = property;
                        if (isEnabled()) getServer().getScheduler().runTask(this, () -> {
                            Player player = getServer().getPlayer(uuid);
                            if (player != null && player.isOnline() && isAuthenticated(player)) {
                                skins.getSkinApplier(Player.class).applySkin(player, saved);
                            }
                        });
                    } else {
                        property = skins.getPlayerStorage().getSkinForPlayer(uuid, username, false).orElse(null);
                        if (property == null) {
                            Player online = getServer().getPlayer(uuid);
                            if (online != null && online.isOnline()) {
                                try {
                                    for (var prop : online.getPlayerProfile().getProperties()) {
                                        if ("textures".equalsIgnoreCase(prop.getName()) && prop.getValue() != null && !prop.getValue().isEmpty()) {
                                            property = net.skinsrestorer.api.property.SkinProperty.of(
                                                prop.getValue(),
                                                prop.getSignature() != null ? prop.getSignature() : ""
                                            );
                                            break;
                                        }
                                    }
                                } catch (Throwable ignored) {}
                            }
                        }
                    }
                    String body = "{\"uuid\":\"" + uuid + "\",\"value\":"
                        + (property == null ? "null" : "\"" + jsonEscape(property.getValue()) + "\"")
                        + ",\"request_id\":" + (requestId == null ? "null" : "\"" + jsonEscape(requestId) + "\"") + "}";
                    post(skinsReportUrl, body, requestTimeout);
                } catch (Exception error) {
                    // Keep the pending choice in the panel; the next pass retries.
                    getLogger().warning("Could not synchronize a player skin: " + error.getClass().getSimpleName());
                }
            }
        } catch (Exception error) {
            getLogger().warning("Skin synchronization unavailable: " + error.getClass().getSimpleName());
        } finally { skinSyncRunning.set(false); }
    }

    /**
     * POSTs a JSON body and returns the response, or null when the panel could not
     * be reached. Everything is inside the try so that a malformed URL, a bad header
     * or a dead panel all end in a reply rather than in a player staring at
     * "Checking that code..." forever. The token travels as a header, so it never
     * appears in a log line.
     */
    HttpResponse<String> post(String url, String body, Duration timeout) {
        try {
            HttpRequest request = HttpRequest.newBuilder()
                .uri(URI.create(url))
                .timeout(timeout)
                .header("Content-Type", "application/json")
                .header("Authorization", "Bearer " + serviceToken)
                .POST(HttpRequest.BodyPublishers.ofString(body, StandardCharsets.UTF_8))
                .build();

            return http.send(request, HttpResponse.BodyHandlers.ofString(StandardCharsets.UTF_8));
        } catch (InterruptedException e) {
            Thread.currentThread().interrupt();
            return null;
        } catch (Exception e) {
            getLogger().warning("Could not reach the panel at " + url + ": " + e);
            return null;
        }
    }

    HttpResponse<String> get(String url, Duration timeout) {
        try {
            HttpRequest request = HttpRequest.newBuilder()
                .uri(URI.create(url))
                .timeout(timeout)
                .header("Authorization", "Bearer " + serviceToken)
                .GET()
                .build();

            return http.send(request, HttpResponse.BodyHandlers.ofString(StandardCharsets.UTF_8));
        } catch (InterruptedException e) {
            Thread.currentThread().interrupt();
            return null;
        } catch (Exception e) {
            getLogger().warning("Could not reach the panel at " + url + ": " + e);
            return null;
        }
    }

    static String jsonEscape(String value) {
        return value.replace("\\", "\\\\").replace("\"", "\\\"");
    }

    private void initializePrivateAndMining() {
        creeperTriggerKey = new NamespacedKey(this, "creeper_trigger");
        raidTntKey = new NamespacedKey(this, "raid_tnt");
        breachZoneKey = new NamespacedKey(this, "breach_zone");
        if (getCommand("ps") != null) {
            getCommand("ps").setExecutor(this);
            getCommand("ps").setTabCompleter((sender, cmd, alias, args) -> {
                if (args.length == 1) {
                    return List.of("buy", "list", "claim", "tp", "home", "border", "add", "remove", "info", "raid").stream()
                        .filter(s -> s.startsWith(args[0].toLowerCase(Locale.ROOT))).toList();
                }
                if (args.length == 2 && (args[0].equalsIgnoreCase("tp") || args[0].equalsIgnoreCase("home") || args[0].equalsIgnoreCase("border"))) {
                    return List.of("1", "2", "3").stream()
                        .filter(s -> s.startsWith(args[1])).toList();
                }
                return List.of();
            });
        }
        if (getCommand("home") != null) {
            getCommand("home").setExecutor(this);
            getCommand("home").setTabCompleter((sender, cmd, alias, args) -> {
                if (args.length == 1) {
                    return List.of("1", "2", "3").stream()
                        .filter(s -> s.startsWith(args[0])).toList();
                }
                return List.of();
            });
        }
        loadAllPlacedPrivateBlocks();
        if (getCommand("raid") != null) {
            getCommand("raid").setExecutor(this);
            getCommand("raid").setTabCompleter((sender, cmd, alias, args) -> {
                if (args.length == 1) {
                    return List.of("buy", "tnt", "help").stream()
                        .filter(s -> s.startsWith(args[0].toLowerCase(Locale.ROOT))).toList();
                }
                if (args.length == 2 && args[0].equalsIgnoreCase("buy")) {
                    return List.of("tnt").stream()
                        .filter(s -> s.startsWith(args[1].toLowerCase(Locale.ROOT))).toList();
                }
                return List.of();
            });
        }
        if (getCommand("mine") != null) {
            getCommand("mine").setExecutor(this);
            getCommand("mine").setTabCompleter((sender, cmd, alias, args) -> {
                if (args.length == 1) {
                    return List.of("enter", "time", "leave", "shop").stream()
                        .filter(s -> s.startsWith(args[0].toLowerCase(Locale.ROOT))).toList();
                }
                return List.of();
            });
        }
        if (getCommand("minershop") != null) {
            getCommand("minershop").setExecutor(this);
            getCommand("minershop").setTabCompleter((sender, cmd, alias, args) -> {
                if (args.length == 1) {
                    return List.of("buy").stream().filter(s -> s.startsWith(args[0].toLowerCase(Locale.ROOT))).toList();
                }
                if (args.length == 2 && args[0].equalsIgnoreCase("buy")) {
                    return List.of("1", "2", "3", "4").stream().filter(s -> s.startsWith(args[1])).toList();
                }
                return List.of();
            });
        }

        try {
            World mineWorld = getServer().getWorld("mine_world");
            if (mineWorld == null) {
                var creator = new org.bukkit.WorldCreator("mine_world");
                creator.environment(World.Environment.NORMAL);
                mineWorld = creator.createWorld();
            }
            if (mineWorld != null) {
                mineWorld.setGameRule(org.bukkit.GameRules.SPAWN_MOBS, true);
                mining.getSafeCaveSpawn(mineWorld);
                for (Chunk c : mineWorld.getLoadedChunks()) {
                    mining.sanitizeMineChunk(c);
                }
            }
        } catch (Exception error) {
            getLogger().warning("Could not initialize mine_world: " + error.getMessage());
        }

        getServer().getScheduler().runTaskTimer(this, () -> {
            long now = System.currentTimeMillis();

            // 1. Expedition timer
            for (var entry : activeMineExpeditions.entrySet()) {
                UUID u = entry.getKey();
                long expires = entry.getValue();
                Player p = getServer().getPlayer(u);
                if (p == null || !p.isOnline()) {
                    activeMineExpeditions.remove(u);
                    var b = expeditionBossBars.remove(u);
                    continue;
                }
                long leftSeconds = (expires - now) / 1000L;
                if (leftSeconds <= 0) {
                    mining.endMineExpedition(p, languages.tr(p,
                        "Время вылазки истекло! Вы возвращены на поверхность.",
                        "Expedition time expired! You have been returned to the surface."));
                } else {
                    var bar = expeditionBossBars.get(u);
                    if (bar != null) {
                        float progress = Math.max(0.0f, Math.min(1.0f, (float) leftSeconds / 300.0f));
                        bar.progress(progress);
                        bar.name(Component.text(languages.tr(p,
                            "⏳ [Вылазка в шахту] Осталось: " + ExpeditionRules.formatDuration(leftSeconds),
                            "⏳ [Mine Expedition] " + ExpeditionRules.formatDuration(leftSeconds) + " remaining")));
                    }
                }
            }

            // 2. Ore regeneration
            var it = regeneratingNodes.entrySet().iterator();
            while (it.hasNext()) {
                var entry = it.next();
                if (now >= entry.getValue().regenAtMs) {
                    Location loc = entry.getKey();
                    if (loc.getWorld() != null && loc.getBlock().getType() == Material.BEDROCK) {
                        loc.getBlock().setType(entry.getValue().originalMaterial);
                        loc.getWorld().spawnParticle(Particle.HAPPY_VILLAGER, loc.clone().add(0.5, 0.5, 0.5), 10);
                        loc.getWorld().playSound(loc, org.bukkit.Sound.BLOCK_AMETHYST_BLOCK_CHIME, 1.0f, 1.2f);
                    }
                    it.remove();
                }
            }

            // 3. Fuel burn
            boolean periodicSync = ((now / 1000L) % 30L) == 0L;
            if (periodicSync) {
                pvpCombat.enforceOpAllowlist();
            }
            for (var pb : placedPrivateBlocks.values()) {
                if (!pb.placed) continue;
                if (pb.isClusterPrimary && pb.totalFuelSeconds() > 0) {
                    int prevTier = pb.fuelTier;
                    pb.tickSecond();
                    if (pb.fuelTier != prevTier) {
                        syncPrivateBurnDeltaAsync(pb);
                        Player owner = getServer().getPlayer(pb.ownerUuid);
                        if (owner != null && owner.isOnline()) {
                            owner.sendMessage(languages.isEnglish(owner)
                                ? String.format(Locale.ROOT,
                                    "§e[Private] Protection core #%d transitioned to Tier %d (%dx%d chunks)!",
                                    pb.blockIndex, pb.fuelTier, PrivateRules.radiusToChunks(pb.radius), PrivateRules.radiusToChunks(pb.radius))
                                : String.format(Locale.ROOT,
                                    "§e[Приват] Ядро привата №%d перешло на %d ур. (%dx%d чанков)!",
                                    pb.blockIndex, pb.fuelTier, PrivateRules.radiusToChunks(pb.radius), PrivateRules.radiusToChunks(pb.radius)));
                        }
                    } else if (periodicSync) {
                        syncPrivateBurnDeltaAsync(pb);
                    }
                } else if (periodicSync && (pb.pendingBurnT1 > 0 || pb.pendingBurnT2 > 0 || pb.pendingBurnT3 > 0 || pb.pendingBurnT4 > 0)) {
                    syncPrivateBurnDeltaAsync(pb);
                }
            }

            // Real-time update for open core GUIs
            for (Map.Entry<UUID, PlacedPrivateBlock> entry : activeCoreGuis.entrySet()) {
                Player p = getServer().getPlayer(entry.getKey());
                if (p != null && p.isOnline()) {
                    var top = p.getOpenInventory().getTopInventory();
                    updateCoreGuiItems(p, top, entry.getValue().effectivePrimary());
                }
            }

            // 4. Primed Breach Charges
            for (PrimedCharge pc : primedCharges) {
                pc.ticksRemaining--;
                Location loc = pc.location;
                if (loc.getWorld() != null) {
                    loc.getWorld().spawnParticle(Particle.DUST, loc.clone().add(0, 0.5, 0), 6,
                        new Particle.DustOptions(Color.RED, 1.5f));
                    float pitch = 0.5f + (RaidRules.FUSE_SECONDS - Math.max(0, pc.ticksRemaining)) * 0.15f;
                    loc.getWorld().playSound(loc, Sound.BLOCK_NOTE_BLOCK_HAT, 1.0f, pitch);
                }
                if (pc.ticksRemaining <= 0) {
                    primedCharges.remove(pc);
                    detonateBreachCharge(pc);
                }
            }

            // 5. Active Breaches auto-reconstruction & BossBar countdown
            var abIt = activeBreaches.entrySet().iterator();
            while (abIt.hasNext()) {
                var entry = abIt.next();
                ActiveBreach breach = entry.getValue();
                if (now >= breach.expiresAtMs) {
                    reconstructBreachedZone(breach);
                    abIt.remove();
                } else {
                    updateRaidBossBar(breach, now);
                }
            }
        }, 20L, 20L);
    }

    String blockKey(Location loc) {
        return loc.getWorld().getName() + ":" + loc.getBlockX() + ":" + loc.getBlockY() + ":" + loc.getBlockZ();
    }

    PlacedPrivateBlock getPlacedCoreAt(Location loc) {
        return placedPrivateBlocks.get(blockKey(loc));
    }

    PlacedPrivateBlock getProtectingBlock(Location loc) {
        if (loc == null || loc.getWorld() == null) return null;
        return PrivateClusterRules.resolveProtectingBlock(
            placedPrivateBlocks.values(),
            loc.getWorld().getName(),
            loc.getBlockX(),
            loc.getBlockZ(),
            this::isSameClan
        );
    }

    private PlacedPrivateBlock findSameOwnerCoreAtPlacement(UUID ownerUuid, Location loc) {
        if (ownerUuid == null || loc == null || loc.getWorld() == null) return null;
        String world = loc.getWorld().getName();
        int x = loc.getBlockX();
        int z = loc.getBlockZ();
        for (PlacedPrivateBlock pb : placedPrivateBlocks.values()) {
            if (pb.placed && pb.ownerUuid.equals(ownerUuid) && pb.world.equals(world)) {
                int range = Math.max(8, pb.effectiveRadius());
                int chebyshev = Math.max(Math.abs(x - pb.x), Math.abs(z - pb.z));
                if (chebyshev <= range + 8) {
                    return pb.effectivePrimary();
                }
            }
        }
        return null;
    }

    private PlacedPrivateBlock findForeignOverlapAtPlacement(UUID placerUuid, Location loc, int plannedRadius) {
        if (placerUuid == null || loc == null || loc.getWorld() == null) return null;
        String world = loc.getWorld().getName();
        int x = loc.getBlockX();
        int z = loc.getBlockZ();
        for (PlacedPrivateBlock other : placedPrivateBlocks.values()) {
            if (!other.placed || !other.world.equals(world)) continue;
            if (other.ownerUuid.equals(placerUuid) || isSameClan(placerUuid, other.ownerUuid)) continue;
            int otherRange = other.effectiveFuelSeconds() > 0 ? Math.max(8, other.effectiveRadius()) : 8;
            if (PrivateRules.zonesOverlap(x, z, Math.max(8, plannedRadius), other.x, other.z, otherRange)) {
                return other.effectivePrimary();
            }
        }
        return null;
    }

    private List<PlacedPrivateBlock> recomputePrivateClusters() {
        return PrivateClusterRules.recomputeClusters(placedPrivateBlocks.values());
    }

    private void dismantlePrivateCore(Player player, PlacedPrivateBlock core, Location loc) {
        if (core == null || loc == null) return;
        flushPendingBurnIfAny(core.effectivePrimary());
        core.mutationGen.incrementAndGet();
        PlacedPrivateBlock nextPrimary = PrivateClusterRules.preparePrimaryDismantle(core, placedPrivateBlocks.values());
        placedPrivateBlocks.remove(blockKey(loc));
        core.placed = false;
        core.clusterCoreCount = 1;
        core.isClusterPrimary = true;
        core.clusterPrimary = core;
        core.updateComputedRadius();
        core.dbLoadedRadius = core.radius;

        recomputePrivateClusters();
        updateOwnedMetaFromBlock(core);
        if (nextPrimary != null) {
            nextPrimary.mutationGen.incrementAndGet();
            updateOwnedMetaFromBlock(nextPrimary);
        }
        syncPrivatePlacementAsync(core, "dismantle");
        var leftovers = player.getInventory().addItem(customItems.createProtectionCoreItem(core.blockIndex, player.getUniqueId(), player.getName(), languages.getPlayerLang(player)));
        if (!leftovers.isEmpty()) {
            for (ItemStack leftover : leftovers.values()) {
                loc.getWorld().dropItemNaturally(loc.clone().add(0.5, 0.5, 0.5), leftover);
            }
        }
        player.sendMessage(languages.tr(player,
            "§a[Приват] Ядро привата снято и возвращено в инвентарь.",
            "§a[Private] Protection core dismantled and returned to inventory."));
    }

    private void updateOwnedMetaFromBlock(PlacedPrivateBlock pb) {
        if (pb == null || pb.ownerUuid == null) return;
        ownedPrivateBlocks.put(
            pb.ownerUuid + ":" + pb.blockIndex,
            new OwnedPrivateMeta(
                pb.id, pb.ownerUuid, pb.ownerName, pb.blockIndex, pb.placed,
                pb.world, pb.x, pb.y, pb.z, pb.radius, pb.fuelTier,
                pb.tier1Seconds, pb.tier2Seconds, pb.tier3Seconds, pb.tier4Seconds,
                new ArrayList<>(pb.members)
            )
        );
    }

    private void flushPendingBurnIfAny(PlacedPrivateBlock pb) {
        if (pb == null) return;
        long d1 = pb.pendingBurnT1;
        long d2 = pb.pendingBurnT2;
        long d3 = pb.pendingBurnT3;
        long d4 = pb.pendingBurnT4;
        if (d1 <= 0 && d2 <= 0 && d3 <= 0 && d4 <= 0) return;
        syncPrivateBurnDeltaAsync(pb);
    }

    private com.google.gson.JsonObject basePrivateSyncPayload(PlacedPrivateBlock pb, String syncMode) {
        var body = new com.google.gson.JsonObject();
        body.addProperty("uuid", pb.ownerUuid.toString());
        body.addProperty("block_index", pb.blockIndex);
        body.addProperty("world", pb.world);
        body.addProperty("x", pb.x);
        body.addProperty("y", pb.y);
        body.addProperty("z", pb.z);
        body.addProperty("placed", pb.placed);
        body.addProperty("radius", pb.radius);
        body.addProperty("fuel_seconds", pb.fuelSeconds);
        body.addProperty("fuel_tier", pb.fuelTier);
        body.addProperty("tier_1_seconds", pb.tier1Seconds);
        body.addProperty("tier_2_seconds", pb.tier2Seconds);
        body.addProperty("tier_3_seconds", pb.tier3Seconds);
        body.addProperty("tier_4_seconds", pb.tier4Seconds);
        body.addProperty("sync_mode", syncMode);
        var arr = new com.google.gson.JsonArray();
        for (UUID u : pb.members) arr.add(u.toString());
        body.add("members", arr);
        return body;
    }

    private void syncPrivateBurnDeltaAsync(PlacedPrivateBlock pb) {
        long d1 = pb.pendingBurnT1;
        long d2 = pb.pendingBurnT2;
        long d3 = pb.pendingBurnT3;
        long d4 = pb.pendingBurnT4;
        if (d1 <= 0 && d2 <= 0 && d3 <= 0 && d4 <= 0) return;
        pb.pendingBurnT1 = 0L;
        pb.pendingBurnT2 = 0L;
        pb.pendingBurnT3 = 0L;
        pb.pendingBurnT4 = 0L;
        pb.mutationGen.incrementAndGet();
        pb.lastSyncedDbFuel = pb.fuelSeconds;
        var body = basePrivateSyncPayload(pb, "burn_delta");
        body.addProperty("delta_tier_1_seconds", d1);
        body.addProperty("delta_tier_2_seconds", d2);
        body.addProperty("delta_tier_3_seconds", d3);
        body.addProperty("delta_tier_4_seconds", d4);
        String payload = body.toString();
        getServer().getScheduler().runTaskAsynchronously(this, () -> {
            var resp = post(internalBase + "/private/sync", payload, requestTimeout);
            if (resp == null || resp.statusCode() < 200 || resp.statusCode() >= 300) {
                getServer().getScheduler().runTask(this, () -> {
                    if (pb.placed) {
                        pb.pendingBurnT1 += d1;
                        pb.pendingBurnT2 += d2;
                        pb.pendingBurnT3 += d3;
                        pb.pendingBurnT4 += d4;
                    }
                });
            }
            updateBlueMapMarkers();
        });
    }

    private void syncPrivateFuelDeltaAsync(PlacedPrivateBlock pb, int tier, long signedDeltaSeconds) {
        pb.mutationGen.incrementAndGet();
        pb.lastSyncedDbFuel = pb.fuelSeconds;
        var body = basePrivateSyncPayload(pb, "fuel_delta");
        body.addProperty("delta_tier_1_seconds", tier == 1 ? signedDeltaSeconds : 0L);
        body.addProperty("delta_tier_2_seconds", tier == 2 ? signedDeltaSeconds : 0L);
        body.addProperty("delta_tier_3_seconds", tier == 3 ? signedDeltaSeconds : 0L);
        body.addProperty("delta_tier_4_seconds", tier == 4 ? signedDeltaSeconds : 0L);
        String payload = body.toString();
        getServer().getScheduler().runTaskAsynchronously(this, () -> {
            post(internalBase + "/private/sync", payload, requestTimeout);
            updateBlueMapMarkers();
        });
    }

    private void syncPrivateMembersAsync(PlacedPrivateBlock pb) {
        pb.mutationGen.incrementAndGet();
        var body = basePrivateSyncPayload(pb, "members");
        String payload = body.toString();
        getServer().getScheduler().runTaskAsynchronously(this, () -> {
            post(internalBase + "/private/sync", payload, requestTimeout);
        });
    }

    private void syncPrivatePlacementAsync(PlacedPrivateBlock pb, String mode) {
        pb.mutationGen.incrementAndGet();
        pb.lastSyncedDbFuel = pb.fuelSeconds;
        var body = basePrivateSyncPayload(pb, mode);
        String payload = body.toString();
        getServer().getScheduler().runTaskAsynchronously(this, () -> {
            post(internalBase + "/private/sync", payload, requestTimeout);
            updateBlueMapMarkers();
        });
    }

    private void syncPrivateBlockAsync(PlacedPrivateBlock pb) {
        pb.mutationGen.incrementAndGet();
        pb.lastSyncedDbFuel = pb.fuelSeconds;
        var body = basePrivateSyncPayload(pb, "full");
        getServer().getScheduler().runTaskAsynchronously(this, () -> {
            post(internalBase + "/private/sync", body.toString(), requestTimeout);
            updateBlueMapMarkers();
        });
    }

    private PlacedPrivateBlock getPlacedBlockByUserAndIndex(UUID ownerUuid, int blockIndex) {
        for (PlacedPrivateBlock pb : placedPrivateBlocks.values()) {
            if (pb.ownerUuid.equals(ownerUuid) && pb.blockIndex == blockIndex && pb.placed) {
                return pb;
            }
        }
        return null;
    }

    private PlacedPrivateBlock getPlacedBlockById(String id) {
        if (id == null) return null;
        for (PlacedPrivateBlock pb : placedPrivateBlocks.values()) {
            if (id.equals(pb.id)) return pb;
        }
        return null;
    }

    boolean hasCoreItemInInventory(Player player, int blockIndex) {
        UUID playerUuid = player.getUniqueId();
        ItemStack[] invContents = player.getInventory().getContents();
        for (ItemStack item : invContents) {
            if (matchesPlayerCoreItem(item, blockIndex, playerUuid)) return true;
        }
        if (matchesPlayerCoreItem(player.getItemOnCursor(), blockIndex, playerUuid)) {
            return true;
        }
        for (ItemStack item : player.getEnderChest().getContents()) {
            if (matchesPlayerCoreItem(item, blockIndex, playerUuid)) return true;
        }
        return false;
    }

    private boolean matchesPlayerCoreItem(ItemStack item, int blockIndex, UUID playerUuid) {
        int idx = customItems.getProtectionCoreIndex(item);
        if (idx != blockIndex) return false;
        UUID owner = customItems.getProtectionCoreOwner(item);
        return owner == null || owner.equals(playerUuid);
    }

    void loadAllPlacedPrivateBlocks() {
        if (serviceToken.isBlank() || serviceToken.contains("${")) return;
        Map<String, Long> genSnapshot = new HashMap<>();
        for (Map.Entry<String, PlacedPrivateBlock> entry : placedPrivateBlocks.entrySet()) {
            genSnapshot.put(entry.getKey(), entry.getValue().mutationGen.get());
        }
        getServer().getScheduler().runTaskAsynchronously(this, () -> {
            var response = get(internalBase + "/private/list?all=true", requestTimeout);
            if (response != null && response.statusCode() == 200) {
                try {
                    var array = com.google.gson.JsonParser.parseString(response.body()).getAsJsonArray();
                    getServer().getScheduler().runTask(this, () -> {
                        int loaded = 0;
                        Map<String, OwnedPrivateMeta> nextOwned = new HashMap<>();
                        Set<String> seenPlacedKeys = new HashSet<>();
                        for (var elem : array) {
                            var obj = elem.getAsJsonObject();
                            String id = obj.get("id").getAsString();
                            UUID ownerUuid = UUID.fromString(obj.get("uuid").getAsString());
                            String ownerName = obj.has("username") && !obj.get("username").isJsonNull() ? obj.get("username").getAsString() : ownerUuid.toString();
                            int blockIndex = obj.get("block_index").getAsInt();
                            boolean placed = obj.get("placed").getAsBoolean();
                            String world = obj.get("world").getAsString();
                            int x = obj.get("x").getAsInt();
                            int y = obj.get("y").getAsInt();
                            int z = obj.get("z").getAsInt();
                            int radius = obj.get("radius").getAsInt();
                            long fuelSeconds = obj.get("fuel_seconds").getAsLong();
                            int fuelTier = obj.get("fuel_tier").getAsInt();
                            long t1 = obj.has("tier_1_seconds") ? obj.get("tier_1_seconds").getAsLong() : 0L;
                            long t2 = obj.has("tier_2_seconds") ? obj.get("tier_2_seconds").getAsLong() : 0L;
                            long t3 = obj.has("tier_3_seconds") ? obj.get("tier_3_seconds").getAsLong() : 0L;
                            long t4 = obj.has("tier_4_seconds") ? obj.get("tier_4_seconds").getAsLong() : 0L;
                            if (t1 == 0 && t2 == 0 && t3 == 0 && t4 == 0 && fuelSeconds > 0) {
                                switch (fuelTier) {
                                    case 1 -> t1 = fuelSeconds;
                                    case 2 -> t2 = fuelSeconds;
                                    case 3 -> t3 = fuelSeconds;
                                    case 4 -> t4 = fuelSeconds;
                                    default -> t1 = fuelSeconds;
                                }
                            }
                            List<UUID> members = new ArrayList<>();
                            if (obj.has("members") && obj.get("members").isJsonArray()) {
                                for (var m : obj.get("members").getAsJsonArray()) {
                                    try {
                                        members.add(UUID.fromString(m.getAsString()));
                                    } catch (Exception ignored) {}
                                }
                            }

                            nextOwned.put(
                                ownerUuid + ":" + blockIndex,
                                new OwnedPrivateMeta(
                                    id, ownerUuid, ownerName, blockIndex, placed,
                                    world, x, y, z, radius, fuelTier, t1, t2, t3, t4, members
                                )
                            );

                            if (!placed) continue;

                            String key = world + ":" + x + ":" + y + ":" + z;
                            seenPlacedKeys.add(key);
                            PlacedPrivateBlock existing = placedPrivateBlocks.get(key);
                            if (existing != null) {
                                Long snapGen = genSnapshot.get(key);
                                if (snapGen != null && existing.mutationGen.get() == snapGen.longValue()) {
                                    existing.tier1Seconds = Math.max(0L, t1 - existing.pendingBurnT1);
                                    existing.tier2Seconds = Math.max(0L, t2 - existing.pendingBurnT2);
                                    existing.tier3Seconds = Math.max(0L, t3 - existing.pendingBurnT3);
                                    existing.tier4Seconds = Math.max(0L, t4 - existing.pendingBurnT4);
                                    existing.updateComputedRadius();
                                    existing.lastSyncedDbFuel = t1 + t2 + t3 + t4;
                                    existing.members.clear();
                                    existing.members.addAll(members);
                                }
                            } else {
                                PlacedPrivateBlock pb = new PlacedPrivateBlock(
                                    id, ownerUuid, ownerName, blockIndex, world, x, y, z, true, radius,
                                    fuelSeconds, fuelTier, t1, t2, t3, t4, members
                                );
                                placedPrivateBlocks.put(key, pb);
                            }
                            loaded++;
                        }

                        var it = placedPrivateBlocks.entrySet().iterator();
                        while (it.hasNext()) {
                            var entry = it.next();
                            if (!seenPlacedKeys.contains(entry.getKey())) {
                                Long snapGen = genSnapshot.get(entry.getKey());
                                if (snapGen != null && entry.getValue().mutationGen.get() == snapGen.longValue()) {
                                    it.remove();
                                }
                            }
                        }

                        ownedPrivateBlocks.clear();
                        ownedPrivateBlocks.putAll(nextOwned);
                        privateOwnershipLoaded = true;

                        recomputePrivateClusters();
                        if (loaded != lastLoggedPrivateBlockCount) {
                            lastLoggedPrivateBlockCount = loaded;
                            getLogger().info("[Private] Loaded " + loaded + " active placed private block(s) from database.");
                        }
                        updateBlueMapMarkers();
                    });
                } catch (Exception e) {
                    getLogger().warning("[Private] Could not parse placed private blocks: " + e.getMessage());
                }
            }
        });
    }

    private static final int SPAWN_PROTECT_RADIUS = 100;

    private boolean isInSpawnZone(org.bukkit.World world, int x, int z) {
        if (!spawnProtectionEnabled) return false;
        return world != null
                && world.getEnvironment() == org.bukkit.World.Environment.NORMAL
                && !world.getName().contains("mine")
                && Math.abs(x) <= SPAWN_PROTECT_RADIUS
                && Math.abs(z) <= SPAWN_PROTECT_RADIUS;
    }

    private boolean canBypassSpawnProtection(Player player) {
        return player != null && player.hasPermission("linkbridge.spawn.bypass");
    }

    @EventHandler(priority = EventPriority.HIGHEST, ignoreCancelled = true)
    public void onSpawnBlockBreak(BlockBreakEvent event) {
        if (canBypassSpawnProtection(event.getPlayer())) {
            return;
        }
        Block block = event.getBlock();
        if (isInSpawnZone(block.getWorld(), block.getX(), block.getZ())) {
            event.setCancelled(true);
            event.getPlayer().sendActionBar(Component.text(languages.tr(event.getPlayer(),
                "§b[Спавн] §cНельзя ломать блоки на спавне",
                "§b[Spawn] §cYou cannot break blocks at spawn")));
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
            event.getPlayer().sendActionBar(Component.text(languages.tr(event.getPlayer(),
                "§b[Спавн] §cНельзя строить на спавне",
                "§b[Spawn] §cYou cannot build at spawn")));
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

    private final java.util.Set<java.util.UUID> spawnSnowPlayers =
            java.util.concurrent.ConcurrentHashMap.newKeySet();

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

    private void startSpawnWeatherTask() {
        getServer().getScheduler().runTaskTimer(this, () -> {
            for (Player player : getServer().getOnlinePlayers()) {
                updateSpawnWeather(player);
            }
        }, 20L, 20L);
    }

    private static final double SHREK_MIN_X = -24.0;
    private static final double SHREK_MAX_X = -18.0;
    private static final double SHREK_MIN_Y = 156.5;
    private static final double SHREK_MAX_Y = 159.5;
    private static final double SHREK_MIN_Z = -3.0;
    private static final double SHREK_MAX_Z = 4.0;
    private final java.util.Map<java.util.UUID, Long> shrekPortalCooldowns =
            new java.util.concurrent.ConcurrentHashMap<>();

    private boolean isInShrekMouth(org.bukkit.Location loc) {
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

    private static boolean isNaturalSurfaceBlock(org.bukkit.Material mat) {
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

    private void teleportRandom(Player player, org.bukkit.World world, double minDist, double maxDist, int attemptsLeft) {
        teleportRandom(player, world, minDist, maxDist, 0, Math.max(10, attemptsLeft));
    }

    private void teleportRandom(Player player, org.bukkit.World world, double minDist, double maxDist, int attempt, int maxAttempts) {
        if (!player.isOnline() || attempt >= maxAttempts) {
            if (player.isOnline()) {
                player.sendMessage(languages.tr(player,
                    "§c[RTP] Не удалось найти безопасное место, попробуйте ещё раз.",
                    "§c[RTP] Could not find a safe location, please try again."));
            }
            return;
        }
        java.util.concurrent.ThreadLocalRandom rng = java.util.concurrent.ThreadLocalRandom.current();
        double angle = rng.nextDouble() * Math.PI * 2.0;
        double dist = minDist + rng.nextDouble() * (maxDist - minDist);
        int tx = (int) Math.round(Math.cos(angle) * dist);
        int tz = (int) Math.round(Math.sin(angle) * dist);
        int cx = tx >> 4;
        int cz = tz >> 4;

        world.getChunkAtAsync(cx, cz, true).thenAccept(chunk ->
            getServer().getScheduler().runTask(this, () -> {
                if (!player.isOnline()) {
                    return;
                }
                int hy = world.getHighestBlockYAt(tx, tz);
                org.bukkit.block.Block ground = world.getBlockAt(tx, hy, tz);
                org.bukkit.Material mat = ground.getType();
                if (hy <= world.getMinHeight() + 2
                        || mat.isAir()
                        || ground.isLiquid()
                        || mat == org.bukkit.Material.MAGMA_BLOCK
                        || mat == org.bukkit.Material.CACTUS
                        || mat == org.bukkit.Material.POWDER_SNOW) {
                    teleportRandom(player, world, minDist, maxDist, attempt + 1, maxAttempts);
                    return;
                }
                org.bukkit.Location dest = new org.bukkit.Location(
                    world, tx + 0.5, hy + 1.0, tz + 0.5,
                    player.getLocation().getYaw(), player.getLocation().getPitch());
                boolean inPrivate = getProtectingBlock(dest) != null;
                if (inPrivate && attempt < 5) {
                    // First 5 attempts strictly avoid private territories.
                    teleportRandom(player, world, minDist, maxDist, attempt + 1, maxAttempts);
                    return;
                }
                if (inPrivate && !isNaturalSurfaceBlock(mat)) {
                    // Even after 5 attempts, never drop onto a player-built roof/floor/building.
                    teleportRandom(player, world, minDist, maxDist, attempt + 1, maxAttempts);
                    return;
                }
                player.teleport(dest);
                player.playSound(dest, org.bukkit.Sound.ENTITY_ENDERMAN_TELEPORT, 1.0f, 1.0f);
                player.sendMessage(languages.tr(player,
                    "§a[RTP] §7Вы телепортированы на §f" + tx + " " + (hy + 1) + " " + tz,
                    "§a[RTP] §7Teleported to §f" + tx + " " + (hy + 1) + " " + tz));
            })
        );
    }

    private void teleportRandomFar(Player player, org.bukkit.World world, int attemptsLeft) {
        teleportRandom(player, world, 1100.0, 4800.0, attemptsLeft);
    }

    private void startShrekMouthPortalTask() {
        final org.bukkit.Particle.DustOptions redDust =
                new org.bukkit.Particle.DustOptions(org.bukkit.Color.fromRGB(220, 38, 38), 1.4f);
        final org.bukkit.Particle.DustOptions greenDust =
                new org.bukkit.Particle.DustOptions(org.bukkit.Color.fromRGB(101, 163, 13), 1.4f);

        getServer().getScheduler().runTaskTimer(this, () -> {
            org.bukkit.World overworld = null;
            for (org.bukkit.World w : getServer().getWorlds()) {
                if (w.getEnvironment() == org.bukkit.World.Environment.NORMAL && !w.getName().contains("mine")) {
                    overworld = w;
                    break;
                }
            }
            if (overworld == null) {
                return;
            }
            boolean anyoneNear = false;
            long now = System.currentTimeMillis();
            for (Player player : overworld.getPlayers()) {
                org.bukkit.Location loc = player.getLocation();
                double dx = loc.getX() - (-21.0);
                double dy = loc.getY() - 157.5;
                double dz = loc.getZ() - 0.0;
                if (dx * dx + dy * dy + dz * dz <= 48.0 * 48.0) {
                    anyoneNear = true;
                }
                if (isInShrekMouth(loc)) {
                    Long until = shrekPortalCooldowns.get(player.getUniqueId());
                    if (until == null || now >= until) {
                        shrekPortalCooldowns.put(player.getUniqueId(), now + 4000L);
                        player.playSound(loc, org.bukkit.Sound.ENTITY_ENDERMAN_TELEPORT, 1.0f, 0.7f);
                        player.addPotionEffect(new org.bukkit.potion.PotionEffect(
                                org.bukkit.potion.PotionEffectType.BLINDNESS, 20, 0, false, false, false));
                        player.sendTitle("§a§lШРЕК ПРОГЛОТИЛ!", "§cТелепортация в дальние земли...", 5, 25, 10);
                        teleportRandomFar(player, overworld, 8);
                    }
                }
            }
            if (anyoneNear) {
                java.util.concurrent.ThreadLocalRandom rng = java.util.concurrent.ThreadLocalRandom.current();
                for (int i = 0; i < 6; i++) {
                    double px = -24.0 + rng.nextDouble() * 6.0;
                    double py = 157.0 + rng.nextDouble() * 2.0;
                    double pz = -3.0 + rng.nextDouble() * 7.0;
                    overworld.spawnParticle(org.bukkit.Particle.DUST, px, py, pz, 1, 0.15, 0.15, 0.15, 0.0, redDust);
                    overworld.spawnParticle(org.bukkit.Particle.DUST, px, py, pz, 1, 0.15, 0.15, 0.15, 0.0, greenDust);
                }
                overworld.spawnParticle(org.bukkit.Particle.HAPPY_VILLAGER, -21.0, 158.0, 0.5, 3, 2.5, 0.8, 2.5, 0.0);
            }
        }, 40L, 4L);
    }

    private final java.util.Map<java.util.UUID, Long> rtpCooldownUntil =
            new java.util.concurrent.ConcurrentHashMap<>();
    private final java.util.Map<java.util.UUID, Long> spawnBedCooldownUntil =
            new java.util.concurrent.ConcurrentHashMap<>();
    private final java.util.Map<java.util.UUID, org.bukkit.Location> spawnBackLocations =
            new java.util.concurrent.ConcurrentHashMap<>();
    private final java.util.Map<java.util.UUID, org.bukkit.scheduler.BukkitTask> activeWarmups =
            new java.util.concurrent.ConcurrentHashMap<>();

    private boolean checkCombatAndCooldown(Player player, java.util.Map<java.util.UUID, Long> map, long defaultMs, String label) {
        java.util.UUID id = player.getUniqueId();
        if (pvpCombat.isInPvpCombat(player)) {
            player.sendMessage(languages.tr(player,
                "§c[Телепорт] §7Нельзя телепортироваться в режиме PvP!",
                "§c[Teleport] §7You cannot teleport while in PvP combat!"));
            return false;
        }
        Long until = map.get(id);
        long now = System.currentTimeMillis();
        if (until != null && now < until) {
            long left = (until - now + 999L) / 1000L;
            long mins = left / 60L;
            long secs = left % 60L;
            String timeStrRu = mins > 0 ? (mins + " мин " + secs + " сек") : (secs + " сек");
            String timeStrEn = mins > 0 ? (mins + "m " + secs + "s") : (secs + "s");
            player.sendMessage(languages.tr(player,
                "§e[" + label + "] §7Перезарядка! Повторно через §f" + timeStrRu + "§7.",
                "§e[" + label + "] §7Cooldown! Try again in §f" + timeStrEn + "§7."));
            return false;
        }
        return true;
    }

    private void startTeleportWarmup(Player player, String targetName, Runnable action) {
        java.util.UUID id = player.getUniqueId();
        org.bukkit.scheduler.BukkitTask prev = activeWarmups.remove(id);
        if (prev != null) {
            prev.cancel();
        }
        final org.bukkit.Location start = player.getLocation().clone();
        final double startHealth = player.getHealth();
        final int[] secondsLeft = {5};
        player.sendMessage(languages.tr(player,
            "§b[Телепорт] §7Стойте на месте! Перенос на §f" + targetName + "§7 через §f5 сек§7...",
            "§b[Teleport] §7Stand still! Teleporting to §f" + targetName + "§7 in §f5s§7..."));

        final org.bukkit.scheduler.BukkitTask[] holder = new org.bukkit.scheduler.BukkitTask[1];
        holder[0] = getServer().getScheduler().runTaskTimer(this, () -> {
            if (!player.isOnline()) {
                if (holder[0] != null) holder[0].cancel();
                activeWarmups.remove(id);
                return;
            }
            if (pvpCombat.isInPvpCombat(player)) {
                player.sendMessage(languages.tr(player,
                    "§c[Телепорт] §7Отменено: вы вступили в бой!",
                    "§c[Teleport] §7Cancelled: you entered PvP combat!"));
                if (holder[0] != null) holder[0].cancel();
                activeWarmups.remove(id);
                return;
            }
            org.bukkit.Location cur = player.getLocation();
            if (cur.getWorld() != start.getWorld()
                    || cur.distanceSquared(start) > 0.04
                    || player.getHealth() < startHealth - 0.01) {
                player.sendMessage(languages.tr(player,
                    "§c[Телепорт] §7Отменено: вы сдвинулись или получили урон.",
                    "§c[Teleport] §7Cancelled: you moved or took damage."));
                if (holder[0] != null) holder[0].cancel();
                activeWarmups.remove(id);
                return;
            }
            if (secondsLeft[0] <= 0) {
                if (holder[0] != null) holder[0].cancel();
                activeWarmups.remove(id);
                action.run();
                return;
            }
            hud.sendHudActionBar(player, AB_PRIO_CRITICAL, 1500L, languages.tr(player,
                "§b[Телепорт] §fПеренос через §e" + secondsLeft[0] + " §fсек...",
                "§b[Teleport] §fTeleporting in §e" + secondsLeft[0] + "s..."));
            secondsLeft[0]--;
        }, 0L, 20L);
        activeWarmups.put(id, holder[0]);
    }

    @EventHandler
    public void onSpawnWeatherQuit(PlayerQuitEvent event) {
        java.util.UUID id = event.getPlayer().getUniqueId();
        spawnSnowPlayers.remove(id);
        shrekPortalCooldowns.remove(id);
        spawnPvpBarrierMsgCooldown.remove(id);
        insideSpawnArenaPlayers.remove(id);
        spawnBackLocations.remove(id);
        activeActionBars.remove(id);
        lastPrivateZoneByPlayer.remove(id);
        insideSpawnZonePlayers.remove(id);
        actionBarDisabled.remove(id);
        lastChatMessageAt.remove(id);
        chatRecentMessages.remove(id);
        lastXpBottleThrowAt.remove(id);
        xpBottleThrowWindow.remove(id);
        xpBottleViolations.remove(id);
        airHoverState.remove(id);
        lastPvpHitAt.remove(id);
        pvpHitIntervals.remove(id);
        triggerBotFlags.remove(id);
        org.bukkit.scheduler.BukkitTask t = activeWarmups.remove(id);
        if (t != null) t.cancel();
    }

    private void setSpawnToHighestPointIfNeeded() {
        getServer().getScheduler().runTaskLater(this, () -> {
            java.io.File marker = new java.io.File(getDataFolder(), ".spawn_highest_v1");
            if (marker.exists()) {
                return;
            }
            org.bukkit.World world = null;
            for (org.bukkit.World w : getServer().getWorlds()) {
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
                getLogger().info("[Spawn] World spawn set to highest point (" + bestX + ", " + (bestY + 1) + ", " + bestZ + ")");
                try {
                    getDataFolder().mkdirs();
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
        if (!spawnPvpArenaEnabled || loc == null || loc.getWorld() == null) {
            return false;
        }
        org.bukkit.World w = loc.getWorld();
        if (w.getEnvironment() != org.bukkit.World.Environment.NORMAL || w.getName().contains("mine")) {
            return false;
        }
        int x = loc.getBlockX();
        int y = loc.getBlockY();
        int z = loc.getBlockZ();
        return x >= spawnArenaMinX && x <= spawnArenaMaxX
                && y >= spawnArenaMinY && y <= spawnArenaMaxY
                && z >= spawnArenaMinZ && z <= spawnArenaMaxZ;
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

    private final java.util.List<org.bukkit.entity.TextDisplay> ruHolograms = new java.util.ArrayList<>();
    private final java.util.List<org.bukkit.entity.TextDisplay> enHolograms = new java.util.ArrayList<>();

    private static final java.util.List<LocalizedHoloSpec> SPAWN_HOLO_SPECS = java.util.List.of(
        new LocalizedHoloSpec(0.4669, 196.1165, 4.9128, -0.75f, -4.05f, 1.8f, true,
            org.bukkit.entity.Display.Billboard.VERTICAL,
            "<gradient:#38bdf8:#a5f3fc><bold>✦ OASIS AERO ✦</bold></gradient>\n<gradient:#7dd3fc:#ffffff>Добро пожаловать</gradient>\n<color:#38bdf8><bold>↓ ПРЫГАЙ! ↓</bold></color>\n<color:#38bdf8><bold>/help </bold></color><gradient:#7dd3fc:#ffffff>— гайд</gradient>",
            "<gradient:#38bdf8:#a5f3fc><bold>✦ OASIS AERO ✦</bold></gradient>\n<gradient:#7dd3fc:#ffffff>Welcome</gradient>\n<color:#38bdf8><bold>↓ JUMP! ↓</bold></color>\n<color:#38bdf8><bold>/help </bold></color><gradient:#7dd3fc:#ffffff>— guide</gradient>"),
        new LocalizedHoloSpec(-2.6647, 158.5, 7.5289, 147.0f, 35.55f, 1.1f, true,
            org.bukkit.entity.Display.Billboard.CENTER,
            "<gradient:#38bdf8:#a5f3fc><bold>✦ АУКЦИОН И МАРКЕТ ✦</bold></gradient>\n<color:#e2e8f0>Покупай и продавай предметы</color>\n<color:#e2e8f0>прямо в игре или на сайте</color>\n<color:#7dd3fc>▸ ПКМ по NPC</color> <color:#94a3b8>— открыть меню</color>\n<color:#7dd3fc>▸ /ah</color> <color:#94a3b8>— список всех лотов</color>\n<color:#7dd3fc>▸ /ah sell <цена></color> <color:#94a3b8>— выставить предмет</color>\n<color:#94a3b8>Синхронизация: </color><color:#38bdf8>oasisaero.ru</color>",
            "<gradient:#38bdf8:#a5f3fc><bold>✦ AUCTION & MARKET ✦</bold></gradient>\n<color:#e2e8f0>Buy & sell items</color>\n<color:#e2e8f0>in-game or on the website</color>\n<color:#7dd3fc>▸ Right-click NPC</color> <color:#94a3b8>— open menu</color>\n<color:#7dd3fc>▸ /ah</color> <color:#94a3b8>— browse all listings</color>\n<color:#7dd3fc>▸ /ah sell <price></color> <color:#94a3b8>— list item</color>\n<color:#94a3b8>Synced with </color><color:#38bdf8>oasisaero.ru</color>"),
        new LocalizedHoloSpec(-16.6230, 160.2493, 0.5775, 90.41f, 66.47f, 1.3f, true,
            org.bukkit.entity.Display.Billboard.CENTER,
            "<gradient:#65a30d:#bef264><bold>✦ ПОРТАЛ ШРЕКА ✦</bold></gradient>\n<color:#f8fafc>Прыгай в рот — унесёт в дальние земли!</color>\n<color:#ef4444><bold>↓ RTP FAR (1100–4800 блоков) ↓</bold></color>",
            "<gradient:#65a30d:#bef264><bold>✦ SHREK PORTAL ✦</bold></gradient>\n<color:#f8fafc>Jump in his mouth for a far teleport!</color>\n<color:#ef4444><bold>↓ RTP FAR (1100–4800 blocks) ↓</bold></color>"),
        new LocalizedHoloSpec(-9.3275, 156.3035, -23.3187, 99.45f, 37.73f, 1.3f, true,
            org.bukkit.entity.Display.Billboard.CENTER,
            "<gradient:#ef4444:#fb923c><bold>⚔ PVP АРЕНА ⚔</bold></gradient>\n<color:#e2e8f0>Здесь разрешено PvP между игроками</color>\n<color:#4ade80>✔ Вещи и опыт сохраняются</color>\n<color:#7dd3fc>✦ Отработка боя без потерь ✦</color>",
            "<gradient:#ef4444:#fb923c><bold>⚔ PVP ARENA ⚔</bold></gradient>\n<color:#e2e8f0>Player vs Player combat enabled</color>\n<color:#4ade80>✔ Keep inventory & XP</color>\n<color:#7dd3fc>✦ Safe duel zone with zero loss ✦</color>"),
        new LocalizedHoloSpec(-1.5116, 158.3742, -8.1017, -178.36f, 3.08f, 1.1f, true,
            org.bukkit.entity.Display.Billboard.CENTER,
            "<gradient:#f59e0b:#fde047><bold>⛏ КИРКИ СТАРАТЕЛЯ ⛏</bold></gradient>\n<color:#e2e8f0>Покупай спец-кирки и припасы</color>\n<color:#7dd3fc>▸ ПКМ по NPC</color> <color:#94a3b8>— открыть магазин</color>\n<color:#7dd3fc>▸ /minershop</color> <color:#94a3b8>— магазин кирок</color>\n<color:#7dd3fc>▸ /mine</color> <color:#94a3b8>— вход в шахту (5 мин)</color>",
            "<gradient:#f59e0b:#fde047><bold>⛏ PROSPECTOR PICKAXES ⛏</bold></gradient>\n<color:#e2e8f0>Buy special pickaxes & gear</color>\n<color:#7dd3fc>▸ Right-click NPC</color> <color:#94a3b8>— open shop</color>\n<color:#7dd3fc>▸ /minershop</color> <color:#94a3b8>— pickaxe shop</color>\n<color:#7dd3fc>▸ /mine</color> <color:#94a3b8>— enter mine (5 min)</color>"),
        new LocalizedHoloSpec(29.7737, 158.0006, -18.1510, -171.53f, 11.92f, 1.1f, false,
            org.bukkit.entity.Display.Billboard.CENTER,
            "<gradient:#38bdf8:#a5f3fc><bold>✉ ПОЧТА И ПОСЫЛКИ ✉</bold></gradient>\n<color:#e2e8f0>Получай предметы и монеты</color>\n<color:#e2e8f0>от игроков и с сайта</color>\n<color:#7dd3fc>▸ ПКМ по NPC</color> <color:#94a3b8>— открыть ящик</color>\n<color:#7dd3fc>▸ /mail</color> <color:#94a3b8>— забрать посылки</color>\n<color:#94a3b8>Отправка доступна на </color><color:#38bdf8>oasisaero.ru</color>",
            "<gradient:#38bdf8:#a5f3fc><bold>✉ MAIL & PARCELS ✉</bold></gradient>\n<color:#e2e8f0>Receive items & coins</color>\n<color:#e2e8f0>from players and the website</color>\n<color:#7dd3fc>▸ Right-click NPC</color> <color:#94a3b8>— open mailbox</color>\n<color:#7dd3fc>▸ /mail</color> <color:#94a3b8>— claim parcels</color>\n<color:#94a3b8>Send parcels at </color><color:#38bdf8>oasisaero.ru</color>"),
        new LocalizedHoloSpec(-14.4433, 157.1165, 38.5677, 50.61f, 8.35f, 1.1f, true,
            org.bukkit.entity.Display.Billboard.CENTER,
            "<gradient:#f59e0b:#fde047><bold>★ КВЕСТЫ И КОНТРАКТЫ ★</bold></gradient>\n<color:#e2e8f0>Выполняй задания и зарабатывай</color>\n<color:#e2e8f0>монеты на приваты и кирки</color>\n<color:#7dd3fc>▸ ПКМ по NPC</color> <color:#94a3b8>— открыть меню квестов</color>\n<color:#7dd3fc>▸ /quests</color> <color:#94a3b8>— стартовые и ежедневные</color>\n<color:#4ade80>До 1 200 монет в день на контрактах!</color>",
            "<gradient:#f59e0b:#fde047><bold>★ QUESTS & CONTRACTS ★</bold></gradient>\n<color:#e2e8f0>Complete quests and earn</color>\n<color:#e2e8f0>coins for privates & pickaxes</color>\n<color:#7dd3fc>▸ Right-click NPC</color> <color:#94a3b8>— open quests menu</color>\n<color:#7dd3fc>▸ /quests</color> <color:#94a3b8>— starter & daily contracts</color>\n<color:#4ade80>Up to 1,200 coins/day from contracts!</color>"),
        new LocalizedHoloSpec(11.4613, 160.1165, 36.2321, -84.09f, 35.27f, 1.1f, true,
            org.bukkit.entity.Display.Billboard.CENTER,
            "<gradient:#06b6d4:#67e8f9><bold>◆ ШАХТА ТОПЛИВА ◆</bold></gradient>\n<color:#e2e8f0>Добывай кристаллы топлива</color>\n<color:#e2e8f0>для своих приватов (5 минут)</color>\n<color:#7dd3fc>▸ ПКМ по NPC</color> <color:#94a3b8>— войти в шахту</color>\n<color:#7dd3fc>▸ /mine</color> <color:#94a3b8>— статус и кулдаун (4 часа)</color>\n<color:#f59e0b>Нужна кирка старателя (/minershop)</color>",
            "<gradient:#06b6d4:#67e8f9><bold>◆ FUEL MINE ◆</bold></gradient>\n<color:#e2e8f0>Mine fuel crystals</color>\n<color:#e2e8f0>for your privates (5 minutes)</color>\n<color:#7dd3fc>▸ Right-click NPC</color> <color:#94a3b8>— enter mine</color>\n<color:#7dd3fc>▸ /mine</color> <color:#94a3b8>— status & cooldown (4 hours)</color>\n<color:#f59e0b>Prospector pickaxe required (/minershop)</color>"),
        new LocalizedHoloSpec(58.4247, 158.0038, 5.9917, -88.75f, 54.90f, 1.15f, false,
            org.bukkit.entity.Display.Billboard.CENTER,
            "<gradient:#38bdf8:#a5f3fc><bold>✦ СТАРТОВЫЙ ДОМИК ✦</bold></gradient>\n<color:#e2e8f0>Всё необходимое для комфортного старта</color>\n<color:#7dd3fc>▸ Верстаки, печи и наковальни</color>\n<color:#7dd3fc>▸ Стол зачарования и точило</color>\n<color:#7dd3fc>▸ Зельеварки и базовые станки</color>\n<color:#4ade80>Пользуйся свободно — вход открыт всем!</color>",
            "<gradient:#38bdf8:#a5f3fc><bold>✦ STARTER HOUSE ✦</bold></gradient>\n<color:#e2e8f0>Everything you need to get started</color>\n<color:#7dd3fc>▸ Crafting tables, furnaces & anvils</color>\n<color:#7dd3fc>▸ Enchanting table & grindstone</color>\n<color:#7dd3fc>▸ Brewing stands & utility stations</color>\n<color:#4ade80>Free to use — open to everyone!</color>"),
        new LocalizedHoloSpec(0.5844, 160.9858, -31.6995, -179.87f, 12.75f, 1.4f, true,
            org.bukkit.entity.Display.Billboard.CENTER,
            "<gradient:#f59e0b:#fde047><bold>✦ OASIS CASINO ✦</bold></gradient>\n<color:#e2e8f0>Испытай удачу и приумножь монеты!</color>\n<color:#7dd3fc>▸ Слоты · Мины</color>\n<color:#94a3b8>Честная игра · Синхронизация с </color><color:#38bdf8>oasisaero.ru</color>",
            "<gradient:#f59e0b:#fde047><bold>✦ OASIS CASINO ✦</bold></gradient>\n<color:#e2e8f0>Try your luck and multiply your coins!</color>\n<color:#7dd3fc>▸ Slots · Mines</color>\n<color:#94a3b8>Fair play · Synced with </color><color:#38bdf8>oasisaero.ru</color>"),
        new LocalizedHoloSpec(7.4464, 159.4560, -36.4648, -90.40f, 69.37f, 1.1f, true,
            org.bukkit.entity.Display.Billboard.CENTER,
            "<gradient:#38bdf8:#a5f3fc><bold>🎰 СЛОТЫ 🎰</bold></gradient>\n<color:#e2e8f0>Крути барабан и лови джекпот</color>\n<color:#4ade80>▸ ПКМ по автомату — играть</color>",
            "<gradient:#38bdf8:#a5f3fc><bold>🎰 SLOTS 🎰</bold></gradient>\n<color:#e2e8f0>Spin the reel & win the jackpot</color>\n<color:#4ade80>▸ Right-click machine — play</color>"),
        new LocalizedHoloSpec(3.9858, 158.3165, -41.0911, -106.75f, 61.27f, 1.1f, true,
            org.bukkit.entity.Display.Billboard.CENTER,
            "<gradient:#ef4444:#fb923c><bold>💣 МИНЫ 💣</bold></gradient>\n<color:#e2e8f0>Открывай клетки и забирай множитель</color>\n<color:#4ade80>▸ ПКМ по столу — играть</color>",
            "<gradient:#ef4444:#fb923c><bold>💣 MINES 💣</bold></gradient>\n<color:#e2e8f0>Reveal tiles & cash out your multiplier</color>\n<color:#4ade80>▸ Right-click table — play</color>")
    );

    private void removeLocalizedHolograms() {
        for (org.bukkit.entity.TextDisplay td : ruHolograms) {
            try { if (td != null && td.isValid()) td.remove(); } catch (Exception ignored) {}
        }
        for (org.bukkit.entity.TextDisplay td : enHolograms) {
            try { if (td != null && td.isValid()) td.remove(); } catch (Exception ignored) {}
        }
        ruHolograms.clear();
        enHolograms.clear();
    }

    private org.bukkit.entity.TextDisplay createHoloEntity(org.bukkit.World world, LocalizedHoloSpec spec, String mini) {
        org.bukkit.Location loc = new org.bukkit.Location(world, spec.x(), spec.y(), spec.z(), spec.yaw(), spec.pitch());
        loc.getChunk().load(true);
        return world.spawn(loc, org.bukkit.entity.TextDisplay.class, td -> {
            td.text(net.kyori.adventure.text.minimessage.MiniMessage.miniMessage().deserialize(mini));
            td.setBillboard(spec.billboard());
            td.setAlignment(org.bukkit.entity.TextDisplay.TextAlignment.CENTER);
            td.setShadowed(spec.shadow());
            td.setSeeThrough(false);
            td.setLineWidth(1000);
            td.setViewRange(2.0f);
            td.setBackgroundColor(org.bukkit.Color.fromARGB(0, 0, 0, 0));
            td.setPersistent(false);
            td.setShadowRadius(0f);
            org.bukkit.util.Transformation t = td.getTransformation();
            t.getScale().set(spec.scale(), spec.scale(), spec.scale());
            td.setTransformation(t);
            td.setVisibleByDefault(false);
        });
    }

    private void spawnLocalizedHolograms() {
        getServer().getScheduler().runTaskLater(this, () -> {
            removeLocalizedHolograms();
            org.bukkit.World overworld = null;
            for (org.bukkit.World w : getServer().getWorlds()) {
                if (w.getEnvironment() == org.bukkit.World.Environment.NORMAL && !w.getName().contains("mine")) {
                    overworld = w;
                    break;
                }
            }
            if (overworld == null) return;
            for (LocalizedHoloSpec spec : SPAWN_HOLO_SPECS) {
                ruHolograms.add(createHoloEntity(overworld, spec, spec.ruMini()));
                enHolograms.add(createHoloEntity(overworld, spec, spec.enMini()));
            }
            for (Player p : getServer().getOnlinePlayers()) {
                refreshLocalizedHologramsForPlayer(p);
            }
            getLogger().info("[Holograms] Spawned " + SPAWN_HOLO_SPECS.size() + " per-player RU/EN holograms.");
        }, 60L);

        // Keep per-player hologram entities alive if spawn chunks unload/reload.
        getServer().getScheduler().runTaskTimer(this, () -> {
            if (ruHolograms.size() != SPAWN_HOLO_SPECS.size()) return;
            org.bukkit.World overworld = null;
            for (org.bukkit.World w : getServer().getWorlds()) {
                if (w.getEnvironment() == org.bukkit.World.Environment.NORMAL && !w.getName().contains("mine")) {
                    overworld = w;
                    break;
                }
            }
            if (overworld == null) return;
            boolean respawned = false;
            for (int i = 0; i < SPAWN_HOLO_SPECS.size(); i++) {
                LocalizedHoloSpec spec = SPAWN_HOLO_SPECS.get(i);
                org.bukkit.entity.TextDisplay ru = ruHolograms.get(i);
                org.bukkit.entity.TextDisplay en = enHolograms.get(i);
                if (ru == null || !ru.isValid()) {
                    ruHolograms.set(i, createHoloEntity(overworld, spec, spec.ruMini()));
                    respawned = true;
                }
                if (en == null || !en.isValid()) {
                    enHolograms.set(i, createHoloEntity(overworld, spec, spec.enMini()));
                    respawned = true;
                }
            }
            if (respawned) {
                for (Player p : getServer().getOnlinePlayers()) {
                    refreshLocalizedHologramsForPlayer(p);
                }
            }
        }, 120L, 100L);
    }

    void refreshLocalizedHologramsForPlayer(Player player) {
        if (player == null || !player.isOnline()) return;
        boolean en = "en".equals(languages.getPlayerLang(player));
        for (org.bukkit.entity.TextDisplay td : ruHolograms) {
            if (td != null && td.isValid()) {
                if (en) player.hideEntity(this, td);
                else player.showEntity(this, td);
            }
        }
        for (org.bukkit.entity.TextDisplay td : enHolograms) {
            if (td != null && td.isValid()) {
                if (en) player.showEntity(this, td);
                else player.hideEntity(this, td);
            }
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
            spawnBackLocations.remove(event.getPlayer().getUniqueId());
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
        boolean en = languages.isEnglish(player);
        if (nowInArena && !wasInArena) {
            if (insideSpawnArenaPlayers.add(player.getUniqueId())) {
                hud.sendHudActionBar(player, AB_PRIO_ZONE, 3000L, en
                    ? "§c[PvP Arena] §fEntered PvP arena §7— items kept on death"
                    : "§c[PvP Арена] §fВход на PvP-арену §7— вещи сохраняются");
                player.playSound(to, org.bukkit.Sound.ITEM_ARMOR_EQUIP_IRON, 0.8f, 1.0f);
            }
        } else if (!nowInArena && wasInArena) {
            if (insideSpawnArenaPlayers.remove(player.getUniqueId())) {
                hud.sendHudActionBar(player, AB_PRIO_ZONE, 2500L, en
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
                hud.sendHudActionBar(player, AB_PRIO_ZONE, 2800L, en
                    ? "§b[Spawn] §fSafe zone §7— PvP & building disabled"
                    : "§b[Спавн] §fМирная зона §7— PvP и стройка отключены");
            }
        } else if (!nowInSpawn && wasInSpawn) {
            insideSpawnZonePlayers.remove(player.getUniqueId());
            spawnBackLocations.remove(player.getUniqueId());
            if (!nowInArena) {
                hud.sendHudActionBar(player, AB_PRIO_ZONE, 2200L, en
                    ? "§7Left spawn safe zone"
                    : "§7Вы вышли со спавна");
            }
        }
        if (!nowInSpawn) {
            PlacedPrivateBlock nowZone = getProtectingBlock(to);
            String nextId = nowZone != null ? nowZone.id : null;
            String prevId = lastPrivateZoneByPlayer.get(player.getUniqueId());
            if (!java.util.Objects.equals(prevId, nextId)) {
                if (nextId == null) {
                    lastPrivateZoneByPlayer.remove(player.getUniqueId());
                    hud.sendHudActionBar(player, AB_PRIO_ZONE, 2000L, en
                        ? "§7Left protected zone"
                        : "§7Вы вышли из привата");
                } else {
                    lastPrivateZoneByPlayer.put(player.getUniqueId(), nextId);
                    boolean isOwner = nowZone.ownerUuid != null && nowZone.ownerUuid.equals(player.getUniqueId());
                    boolean isMember = nowZone.members != null && nowZone.members.contains(player.getName().toLowerCase(Locale.ROOT));
                    boolean isAlly = nowZone.ownerUuid != null && isSameClan(nowZone.ownerUuid, player.getUniqueId());
                    String owner = (nowZone.ownerName == null || nowZone.ownerName.isBlank()) ? "?" : nowZone.ownerName;
                    if (isOwner) {
                        hud.sendHudActionBar(player, AB_PRIO_ZONE, 2600L, en
                            ? "§a[Private] §fYour core #" + nowZone.blockIndex
                            : "§a[Приват] §fВаш приват #" + nowZone.blockIndex);
                    } else if (isMember || isAlly) {
                        hud.sendHudActionBar(player, AB_PRIO_ZONE, 2600L, en
                            ? "§b[Private] §f" + owner + " §7(member)"
                            : "§b[Приват] §f" + owner + " §7(участник)");
                    } else {
                        hud.sendHudActionBar(player, AB_PRIO_ZONE, 3000L, en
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
        if (!pvpCombat.isInPvpCombat(player)) {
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
            player.sendMessage(languages.tr(player,
                "§c[Спавн] §7Нельзя зайти на спавн в режиме PvP!",
                "§c[Spawn] §7You cannot enter spawn while in PvP combat!"));
        }
    }

    private void buildWinterVillageSpawnIfNeeded() {
        getServer().getScheduler().runTaskLater(this, () -> {
            java.io.File marker = new java.io.File(getDataFolder(), ".winter_spawn_v4");
            if (marker.exists()) {
                return;
            }
            org.bukkit.World world = null;
            for (org.bukkit.World w : getServer().getWorlds()) {
                if (w.getEnvironment() == org.bukkit.World.Environment.NORMAL && !w.getName().contains("mine")) {
                    world = w;
                    break;
                }
            }
            if (world == null) {
                return;
            }

            java.io.File legacyMarker = new java.io.File(getDataFolder(), ".winter_spawn_v3");
            if (legacyMarker.exists()) {
                lowerExistingWinterVillage(world);
                try {
                    if (!getDataFolder().exists()) {
                        getDataFolder().mkdirs();
                    }
                    java.nio.file.Files.writeString(marker.toPath(), "v4\n");
                } catch (IOException ignored) {
                }
                return;
            }

            int baseY = Math.min(240, Math.max(64, Math.min(108, world.getHighestBlockYAt(0, 0))) + 70);

            // 1. Central Nordic plaza (r <= 16)
            for (int dx = -16; dx <= 16; dx++) {
                for (int dz = -16; dz <= 16; dz++) {
                    double dist = Math.hypot(dx, dz);
                    if (dist > 16.5) continue;
                    for (int y = baseY + 1; y <= baseY + 24; y++) {
                        world.getBlockAt(dx, y, dz).setType(Material.AIR, false);
                    }
                    for (int y = baseY - 6; y < baseY; y++) {
                        Block b = world.getBlockAt(dx, y, dz);
                        if (b.isEmpty() || b.isLiquid()) {
                            b.setType(Material.STONE, false);
                        }
                    }
                    Material floor;
                    if (dist <= 4.0) {
                        floor = Material.STONE_BRICKS;
                    } else if (dist <= 12.0) {
                        int h = Math.abs((dx * 31 + dz * 17) % 5);
                        floor = h == 0 ? Material.ANDESITE : (h % 2 == 0 ? Material.COBBLESTONE : Material.STONE_BRICKS);
                    } else {
                        floor = ((dx * dx + dz * dz) % 3 == 0) ? Material.SNOW_BLOCK : Material.COBBLESTONE;
                    }
                    world.getBlockAt(dx, baseY, dz).setType(floor, false);
                }
            }

            // 2. Central Winter Spruce Tree & Nordic Stone Ring
            for (int y = baseY + 1; y <= baseY + 14; y++) {
                world.getBlockAt(0, y, 0).setType(Material.SPRUCE_LOG, false);
            }
            for (int dy = 3; dy <= 14; dy++) {
                int r = dy <= 5 ? 4 : dy <= 8 ? 3 : dy <= 11 ? 2 : dy <= 13 ? 1 : 0;
                for (int dx = -r; dx <= r; dx++) {
                    for (int dz = -r; dz <= r; dz++) {
                        if (dx == 0 && dz == 0 && dy < 14) continue;
                        if (Math.abs(dx) + Math.abs(dz) > r + 1) continue;
                        Block leaf = world.getBlockAt(dx, baseY + dy, dz);
                        if (leaf.isEmpty()) {
                            leaf.setType(Material.SPRUCE_LEAVES, false);
                        }
                        if ((dx + dz + dy) % 6 == 0 && dy < 12) {
                            world.getBlockAt(dx, baseY + dy - 1, dz).setType(
                                    ((dx + dy) & 1) == 0 ? Material.LANTERN : Material.GLOWSTONE, false);
                        }
                    }
                }
            }
            world.getBlockAt(0, baseY + 15, 0).setType(Material.GLOWSTONE, false);
            world.getBlockAt(0, baseY + 16, 0).setType(Material.SNOW, false);

            // 4 Nordic brazier pillars around central plaza
            int[][] plazaPosts = { { -10, -10 }, { 10, -10 }, { -10, 10 }, { 10, 10 } };
            for (int[] p : plazaPosts) {
                placeNordicBrazier(world, p[0], baseY, p[1]);
            }

            // 3. Four wide Nordic roads (width 5, out to ±92) with braziers & grand gates
            for (int i = -92; i <= 92; i++) {
                for (int w = -2; w <= 2; w++) {
                    if (Math.abs(i) > 15) {
                        placeRoadTile(world, i, baseY, w);
                        placeRoadTile(world, w, baseY, i);
                    }
                }
                if (Math.abs(i) >= 24 && Math.abs(i) <= 84 && Math.abs(i) % 14 == 0) {
                    placeNordicBrazier(world, i, baseY, -3);
                    placeNordicBrazier(world, i, baseY, 3);
                    placeNordicBrazier(world, -3, baseY, i);
                    placeNordicBrazier(world, 3, baseY, i);
                }
            }
            placeArchway(world, 0, baseY, -92, true);
            placeArchway(world, 0, baseY, 92, true);
            placeArchway(world, -92, baseY, 0, false);
            placeArchway(world, 92, baseY, 0, false);

            // 4. Nordic Jarl's Longhouse (north centerpiece)
            buildNordicLonghouse(world, 0, baseY, -46);

            // 5. Nordic Watchtower (west) & Blacksmith Forge / Utility Hall (east)
            buildNordicWatchtower(world, -42, baseY, -18);
            buildUtilityStall(world, 36, baseY, -16);

            // 6. Ten Skyrim-style Nordic timber houses
            int[][] cottages = {
                { -56, -44 }, { 56, -44 },
                { -26, -24 }, { 26, -24 },
                { -54, 18 },  { 54, 18 },
                { -24, 24 },  { 24, 24 },
                { -58, 52 },  { 58, 52 },
            };
            for (int[] c : cottages) {
                buildWinterCottage(world, c[0], baseY, c[1]);
            }

            // 7. Two fenced Nordic wheat farms with hay bales
            buildNordicFarm(world, -34, baseY, 44);
            buildNordicFarm(world, 34, baseY, 44);

            // 8. Tall 2x2 snowy taiga pines framing the outer perimeter
            int[][] pines = {
                { -76, -72 }, { -42, -78 }, { 42, -78 }, { 76, -72 },
                { -82, -28 }, { 82, -28 },  { -82, 28 }, { 82, 28 },
                { -76, 74 },  { -36, 80 },  { 36, 80 },  { 76, 74 },
            };
            for (int[] p : pines) {
                placeGiantTaigaPine(world, p[0], baseY, p[1]);
            }

            // 9. Set world spawn at central plaza facing the Jarl's Longhouse
            world.setSpawnLocation(0, baseY + 1, 10);

            try {
                if (!getDataFolder().exists()) {
                    getDataFolder().mkdirs();
                }
                java.nio.file.Files.writeString(marker.toPath(), "v4\n");
            } catch (IOException ignored) {
            }
            getLogger().info("[Spawn] Built 200x200 Skyrim-style Nordic winter village spawn at (0, " + baseY + ", 0).");
        }, 40L);
    }

    private void lowerExistingWinterVillage(org.bukkit.World world) {
        int oldBaseY = world.getSpawnLocation().getBlockY() - 1;
        int newBaseY = oldBaseY - 30;
        record SavedBlock(int x, int y, int z, org.bukkit.block.data.BlockData data) {}
        List<SavedBlock> saved = new ArrayList<>();
        int minX = -96, maxX = 96, minZ = -96, maxZ = 96;
        int minY = oldBaseY - 6, maxY = oldBaseY + 19;
        for (int x = minX; x <= maxX; x++) {
            for (int z = minZ; z <= maxZ; z++) {
                for (int y = minY; y <= maxY; y++) {
                    Block block = world.getBlockAt(x, y, z);
                    if (!block.isEmpty()) {
                        saved.add(new SavedBlock(x, y, z, block.getBlockData().clone()));
                    }
                }
            }
        }
        for (SavedBlock block : saved) {
            world.getBlockAt(block.x, block.y, block.z).setType(Material.AIR, false);
        }
        for (SavedBlock block : saved) {
            if (block.y - 30 >= world.getMinHeight() && block.y - 30 < world.getMaxHeight()) {
                world.getBlockAt(block.x, block.y - 30, block.z).setBlockData(block.data, false);
            }
        }
        world.setSpawnLocation(0, newBaseY + 1, 10);
        getLogger().info("[Spawn] Lowered existing winter village from Y=" + oldBaseY + " to Y=" + newBaseY + " (" + saved.size() + " blocks).");
    }

    private void placeNordicBrazier(org.bukkit.World world, int x, int baseY, int z) {
        world.getBlockAt(x, baseY, z).setType(Material.STONE_BRICKS, false);
        world.getBlockAt(x, baseY + 1, z).setType(Material.STONE_BRICK_WALL, false);
        world.getBlockAt(x, baseY + 2, z).setType(Material.SPRUCE_FENCE, false);
        world.getBlockAt(x, baseY + 3, z).setType(Material.COBBLESTONE, false);
        world.getBlockAt(x, baseY + 4, z).setType(Material.CAMPFIRE, false);
    }

    private void buildNordicLonghouse(org.bukkit.World world, int cx, int baseY, int cz) {
        int halfW = 8;
        int halfL = 12;
        for (int dx = -halfW - 1; dx <= halfW + 1; dx++) {
            for (int dz = -halfL - 1; dz <= halfL + 1; dz++) {
                for (int y = baseY + 1; y <= baseY + 18; y++) {
                    world.getBlockAt(cx + dx, y, cz + dz).setType(Material.AIR, false);
                }
                for (int y = baseY - 6; y < baseY; y++) {
                    Block b = world.getBlockAt(cx + dx, y, cz + dz);
                    if (b.isEmpty() || b.isLiquid()) {
                        b.setType(Material.STONE_BRICKS, false);
                    }
                }
                world.getBlockAt(cx + dx, baseY, cz + dz).setType(
                        (Math.abs(dx) <= halfW && Math.abs(dz) <= halfL) ? Material.SPRUCE_PLANKS : Material.STONE_BRICKS, false);
            }
        }
        for (int dx = -halfW; dx <= halfW; dx++) {
            for (int dz = -halfL; dz <= halfL; dz++) {
                boolean edgeX = Math.abs(dx) == halfW;
                boolean edgeZ = Math.abs(dz) == halfL;
                if (!edgeX && !edgeZ) continue;
                boolean beam = (edgeX && Math.abs(dz) % 4 == 0) || (edgeZ && Math.abs(dx) % 4 == 0);
                for (int dy = 1; dy <= 5; dy++) {
                    Material m;
                    if (dy == 1) {
                        m = Material.STONE_BRICKS;
                    } else if (beam) {
                        m = Material.SPRUCE_LOG;
                    } else if (dy == 3 && (dz % 4 == 2 || Math.abs(dx) == 4) && !(dz == halfL && Math.abs(dx) <= 1)) {
                        m = Material.GLASS_PANE;
                    } else {
                        m = Material.DARK_OAK_PLANKS;
                    }
                    world.getBlockAt(cx + dx, baseY + dy, cz + dz).setType(m, false);
                }
            }
        }
        // Grand front entrance (south)
        for (int dx = -1; dx <= 1; dx++) {
            for (int dy = 1; dy <= 3; dy++) {
                world.getBlockAt(cx + dx, baseY + dy, cz + halfL).setType(Material.AIR, false);
            }
        }
        placeNordicBrazier(world, cx - 3, baseY, cz + halfL + 2);
        placeNordicBrazier(world, cx + 3, baseY, cz + halfL + 2);
        // Steep A-frame Nordic roof with snow ridge
        for (int layer = 0; layer <= halfW; layer++) {
            int span = halfW - layer;
            for (int dx = -span; dx <= span; dx++) {
                for (int dz = -halfL - 1; dz <= halfL + 1; dz++) {
                    Material roofMat = (Math.abs(dx) == span) ? Material.DARK_OAK_PLANKS : Material.SPRUCE_PLANKS;
                    world.getBlockAt(cx + dx, baseY + 6 + layer, cz + dz).setType(roofMat, false);
                    if (Math.abs(dx) == span && ((dx + dz) & 1) == 0) {
                        world.getBlockAt(cx + dx, baseY + 7 + layer, cz + dz).setType(Material.SNOW, false);
                    }
                }
            }
        }
        // Interior central hearth & Jarl's throne
        world.getBlockAt(cx, baseY + 1, cz).setType(Material.CAMPFIRE, false);
        world.getBlockAt(cx, baseY + 1, cz - 9).setType(Material.STONE_BRICKS, false);
        world.getBlockAt(cx, baseY + 2, cz - 9).setType(Material.DARK_OAK_STAIRS, false);
        world.getBlockAt(cx - 2, baseY + 2, cz - 8).setType(Material.LANTERN, false);
        world.getBlockAt(cx + 2, baseY + 2, cz - 8).setType(Material.LANTERN, false);
    }

    private void buildNordicWatchtower(org.bukkit.World world, int cx, int baseY, int cz) {
        int r = 4;
        for (int dx = -r - 1; dx <= r + 1; dx++) {
            for (int dz = -r - 1; dz <= r + 1; dz++) {
                for (int y = baseY + 1; y <= baseY + 20; y++) {
                    world.getBlockAt(cx + dx, y, cz + dz).setType(Material.AIR, false);
                }
                for (int y = baseY - 5; y < baseY; y++) {
                    Block b = world.getBlockAt(cx + dx, y, cz + dz);
                    if (b.isEmpty() || b.isLiquid()) {
                        b.setType(Material.COBBLESTONE, false);
                    }
                }
                world.getBlockAt(cx + dx, baseY, cz + dz).setType(Material.STONE_BRICKS, false);
            }
        }
        for (int dy = 1; dy <= 11; dy++) {
            for (int dx = -r; dx <= r; dx++) {
                for (int dz = -r; dz <= r; dz++) {
                    boolean edgeX = Math.abs(dx) == r;
                    boolean edgeZ = Math.abs(dz) == r;
                    if (!edgeX && !edgeZ) continue;
                    boolean corner = edgeX && edgeZ;
                    Material m = corner ? Material.SPRUCE_LOG : (dy <= 5 ? Material.STONE_BRICKS : Material.SPRUCE_PLANKS);
                    if (dy == 9 && (dx == 0 || dz == 0)) m = Material.AIR;
                    world.getBlockAt(cx + dx, baseY + dy, cz + dz).setType(m, false);
                }
            }
        }
        world.getBlockAt(cx, baseY + 1, cz + r).setType(Material.AIR, false);
        world.getBlockAt(cx, baseY + 2, cz + r).setType(Material.AIR, false);
        for (int layer = 0; layer <= r + 1; layer++) {
            int span = r + 1 - layer;
            for (int dx = -span; dx <= span; dx++) {
                for (int dz = -span; dz <= span; dz++) {
                    world.getBlockAt(cx + dx, baseY + 12 + layer, cz + dz).setType(Material.DARK_OAK_PLANKS, false);
                    if (Math.abs(dx) == span || Math.abs(dz) == span) {
                        world.getBlockAt(cx + dx, baseY + 13 + layer, cz + dz).setType(Material.SNOW, false);
                    }
                }
            }
        }
        world.getBlockAt(cx, baseY + 11, cz).setType(Material.LANTERN, false);
        world.getBlockAt(cx, baseY + 18, cz).setType(Material.LANTERN, false);
    }

    private void buildNordicFarm(org.bukkit.World world, int cx, int baseY, int cz) {
        int halfW = 6;
        int halfL = 5;
        for (int dx = -halfW; dx <= halfW; dx++) {
            for (int dz = -halfL; dz <= halfL; dz++) {
                for (int y = baseY + 1; y <= baseY + 6; y++) {
                    world.getBlockAt(cx + dx, y, cz + dz).setType(Material.AIR, false);
                }
                for (int y = baseY - 4; y < baseY; y++) {
                    Block b = world.getBlockAt(cx + dx, y, cz + dz);
                    if (b.isEmpty() || b.isLiquid()) {
                        b.setType(Material.DIRT, false);
                    }
                }
                boolean fence = Math.abs(dx) == halfW || Math.abs(dz) == halfL;
                if (fence) {
                    world.getBlockAt(cx + dx, baseY, cz + dz).setType(Material.COBBLESTONE, false);
                    if (!(dx == 0 && dz == halfL)) {
                        world.getBlockAt(cx + dx, baseY + 1, cz + dz).setType(Material.SPRUCE_FENCE, false);
                    }
                } else if (dx == 0) {
                    world.getBlockAt(cx + dx, baseY, cz + dz).setType(Material.WATER, false);
                } else {
                    world.getBlockAt(cx + dx, baseY, cz + dz).setType(Material.FARMLAND, false);
                    world.getBlockAt(cx + dx, baseY + 1, cz + dz).setType(Material.WHEAT, false);
                }
            }
        }
        world.getBlockAt(cx - halfW + 1, baseY + 1, cz - halfL + 1).setType(Material.HAY_BLOCK, false);
        world.getBlockAt(cx - halfW + 1, baseY + 2, cz - halfL + 1).setType(Material.HAY_BLOCK, false);
        world.getBlockAt(cx + halfW - 1, baseY + 1, cz - halfL + 1).setType(Material.COMPOSTER, false);
        placeLanternPost(world, cx - halfW, baseY, cz + halfL);
        placeLanternPost(world, cx + halfW, baseY, cz + halfL);
    }

    private void placeGiantTaigaPine(org.bukkit.World world, int x, int baseY, int z) {
        int height = 16;
        for (int y = baseY; y <= baseY + height; y++) {
            world.getBlockAt(x, y, z).setType(Material.SPRUCE_LOG, false);
            world.getBlockAt(x + 1, y, z).setType(Material.SPRUCE_LOG, false);
            world.getBlockAt(x, y, z + 1).setType(Material.SPRUCE_LOG, false);
            world.getBlockAt(x + 1, y, z + 1).setType(Material.SPRUCE_LOG, false);
        }
        for (int dy = 7; dy <= height + 2; dy++) {
            int r = dy <= 10 ? 3 : dy <= 14 ? 2 : 1;
            for (int dx = -r; dx <= r + 1; dx++) {
                for (int dz = -r; dz <= r + 1; dz++) {
                    if (dx >= 0 && dx <= 1 && dz >= 0 && dz <= 1 && dy <= height) continue;
                    Block leaf = world.getBlockAt(x + dx, baseY + dy, z + dz);
                    if (leaf.isEmpty()) {
                        leaf.setType(Material.SPRUCE_LEAVES, false);
                    }
                    Block above = world.getBlockAt(x + dx, baseY + dy + 1, z + dz);
                    if (above.isEmpty() && dy >= 12 && ((dx + dz) & 1) == 0) {
                        above.setType(Material.SNOW, false);
                    }
                }
            }
        }
    }

    private void placeRoadTile(org.bukkit.World world, int x, int baseY, int z) {
        for (int y = baseY + 1; y <= baseY + 8; y++) {
            world.getBlockAt(x, y, z).setType(Material.AIR, false);
        }
        for (int y = baseY - 4; y < baseY; y++) {
            Block b = world.getBlockAt(x, y, z);
            if (b.isEmpty() || b.isLiquid()) {
                b.setType(Material.STONE, false);
            }
        }
        int hash = Math.abs((x * 31 + z * 17) % 5);
        Material m = hash == 0 ? Material.SNOW_BLOCK : (hash % 2 == 0 ? Material.COBBLESTONE : Material.GRAVEL);
        world.getBlockAt(x, baseY, z).setType(m, false);
    }

    private void placeLanternPost(org.bukkit.World world, int x, int baseY, int z) {
        world.getBlockAt(x, baseY, z).setType(Material.COBBLESTONE, false);
        world.getBlockAt(x, baseY + 1, z).setType(Material.SPRUCE_FENCE, false);
        world.getBlockAt(x, baseY + 2, z).setType(Material.SPRUCE_FENCE, false);
        world.getBlockAt(x, baseY + 3, z).setType(Material.SPRUCE_FENCE, false);
        world.getBlockAt(x, baseY + 4, z).setType(Material.LANTERN, false);
    }

    private void placeArchway(org.bukkit.World world, int x, int baseY, int z, boolean alongX) {
        for (int side = -2; side <= 2; side += 4) {
            int px = alongX ? x + side : x;
            int pz = alongX ? z : z + side;
            for (int y = baseY; y <= baseY + 5; y++) {
                world.getBlockAt(px, y, pz).setType(Material.SPRUCE_LOG, false);
            }
        }
        for (int span = -2; span <= 2; span++) {
            int px = alongX ? x + span : x;
            int pz = alongX ? z : z + span;
            world.getBlockAt(px, baseY + 5, pz).setType(Material.SPRUCE_PLANKS, false);
            world.getBlockAt(px, baseY + 6, pz).setType(Material.SNOW, false);
        }
        world.getBlockAt(x, baseY + 4, z).setType(Material.LANTERN, false);
    }

    private void buildWinterCottage(org.bukkit.World world, int cx, int baseY, int cz) {
        for (int dx = -4; dx <= 4; dx++) {
            for (int dz = -4; dz <= 4; dz++) {
                for (int y = baseY + 1; y <= baseY + 10; y++) {
                    world.getBlockAt(cx + dx, y, cz + dz).setType(Material.AIR, false);
                }
                for (int y = baseY - 5; y < baseY; y++) {
                    Block b = world.getBlockAt(cx + dx, y, cz + dz);
                    if (b.isEmpty() || b.isLiquid()) {
                        b.setType(Material.COBBLESTONE, false);
                    }
                }
                world.getBlockAt(cx + dx, baseY, cz + dz).setType(
                        (Math.abs(dx) <= 3 && Math.abs(dz) <= 3) ? Material.SPRUCE_PLANKS : Material.SNOW_BLOCK, false);
            }
        }
        for (int dx = -3; dx <= 3; dx++) {
            for (int dz = -3; dz <= 3; dz++) {
                boolean edgeX = Math.abs(dx) == 3;
                boolean edgeZ = Math.abs(dz) == 3;
                if (!edgeX && !edgeZ) continue;
                boolean corner = edgeX && edgeZ;
                for (int dy = 1; dy <= 3; dy++) {
                    Material m;
                    if (corner) {
                        m = Material.SPRUCE_LOG;
                    } else if (dy == 2 && (dx == 0 || dz == 0) && !(dx == 0 && dz == 3)) {
                        m = Material.GLASS_PANE;
                    } else {
                        m = Material.SPRUCE_PLANKS;
                    }
                    world.getBlockAt(cx + dx, baseY + dy, cz + dz).setType(m, false);
                }
            }
        }
        // Doorway on south side
        world.getBlockAt(cx, baseY + 1, cz + 3).setType(Material.AIR, false);
        world.getBlockAt(cx, baseY + 2, cz + 3).setType(Material.AIR, false);
        // Pitched snow-covered roof
        for (int layer = 0; layer <= 3; layer++) {
            int span = 3 - layer;
            for (int dx = -span; dx <= span; dx++) {
                for (int dz = -3; dz <= 3; dz++) {
                    world.getBlockAt(cx + dx, baseY + 4 + layer, cz + dz).setType(Material.SPRUCE_PLANKS, false);
                    world.getBlockAt(cx + dx, baseY + 5 + layer, cz + dz).setType(Material.SNOW, false);
                }
            }
        }
        // Cozy interior utilities
        world.getBlockAt(cx - 2, baseY + 1, cz - 2).setType(Material.CRAFTING_TABLE, false);
        world.getBlockAt(cx - 1, baseY + 1, cz - 2).setType(Material.FURNACE, false);
        world.getBlockAt(cx + 2, baseY + 1, cz - 2).setType(Material.TORCH, false);
        world.getBlockAt(cx, baseY + 3, cz).setType(Material.LANTERN, false);
    }

    private void buildUtilityStall(org.bukkit.World world, int sx, int baseY, int sz) {
        for (int dx = -2; dx <= 2; dx++) {
            for (int dz = -1; dz <= 1; dz++) {
                for (int y = baseY + 1; y <= baseY + 5; y++) {
                    world.getBlockAt(sx + dx, y, sz + dz).setType(Material.AIR, false);
                }
                world.getBlockAt(sx + dx, baseY, sz + dz).setType(Material.STONE_BRICKS, false);
                world.getBlockAt(sx + dx, baseY + 4, sz + dz).setType(Material.SPRUCE_PLANKS, false);
                world.getBlockAt(sx + dx, baseY + 5, sz + dz).setType(Material.SNOW, false);
            }
        }
        world.getBlockAt(sx - 2, baseY + 1, sz - 1).setType(Material.SPRUCE_FENCE, false);
        world.getBlockAt(sx - 2, baseY + 2, sz - 1).setType(Material.SPRUCE_FENCE, false);
        world.getBlockAt(sx - 2, baseY + 3, sz - 1).setType(Material.SPRUCE_FENCE, false);
        world.getBlockAt(sx + 2, baseY + 1, sz - 1).setType(Material.SPRUCE_FENCE, false);
        world.getBlockAt(sx + 2, baseY + 2, sz - 1).setType(Material.SPRUCE_FENCE, false);
        world.getBlockAt(sx + 2, baseY + 3, sz - 1).setType(Material.SPRUCE_FENCE, false);
        world.getBlockAt(sx - 2, baseY + 1, sz + 1).setType(Material.CRAFTING_TABLE, false);
        world.getBlockAt(sx - 1, baseY + 1, sz + 1).setType(Material.FURNACE, false);
        world.getBlockAt(sx, baseY + 1, sz + 1).setType(Material.ANVIL, false);
        world.getBlockAt(sx + 1, baseY + 1, sz + 1).setType(Material.ENCHANTING_TABLE, false);
        world.getBlockAt(sx + 2, baseY + 1, sz + 1).setType(Material.ENDER_CHEST, false);
        world.getBlockAt(sx, baseY + 3, sz).setType(Material.LANTERN, false);
    }

    private void setupOverworldBorder() {
        getServer().getScheduler().runTask(this, () -> {
            for (org.bukkit.World world : getServer().getWorlds()) {
                org.bukkit.World.Environment env = world.getEnvironment();
                if (env == org.bukkit.World.Environment.NORMAL && !world.getName().contains("mine")) {
                    org.bukkit.WorldBorder border = world.getWorldBorder();
                    border.setCenter(0, 0);
                    border.setSize(10000);
                    getLogger().info("[Map] Overworld world border configured to 10000x10000 (±5000) blocks.");
                } else if (env == org.bukkit.World.Environment.NETHER) {
                    org.bukkit.WorldBorder border = world.getWorldBorder();
                    border.setCenter(0, 0);
                    border.setSize(10000);
                    getLogger().info("[Map] Nether world border configured to 10000x10000 (±5000) blocks.");
                } else if (env == org.bukkit.World.Environment.THE_END) {
                    world.getWorldBorder().reset();
                    getLogger().info("[Map] End world border reset (unlimited).");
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
                    getLogger().info("[World] Disabled player locator bar in world: " + world.getName());
                }
                return;
            }
        }
    }

    private void disableLocatorBarInAllWorlds() {
        getServer().getScheduler().runTask(this, () -> {
            for (World world : getServer().getWorlds()) {
                disableLocatorBar(world);
            }
        });
    }

    @EventHandler
    public void onWorldLoadDisableLocatorBar(WorldLoadEvent event) {
        disableLocatorBar(event.getWorld());
    }

    private boolean blueMapVisibilityTaskStarted = false;

    private void initBlueMapIntegration() {
        try {
            if (getServer().getPluginManager().getPlugin("BlueMap") != null) {
                de.bluecolored.bluemap.api.BlueMapAPI.onEnable(api -> {
                    getLogger().info("[BlueMap] BlueMap detected, initializing territory markers.");
                    updateBlueMapMarkers();
                    if (!blueMapVisibilityTaskStarted) {
                        blueMapVisibilityTaskStarted = true;
                        getServer().getScheduler().runTaskTimer(this, () -> {
                            try {
                                de.bluecolored.bluemap.api.BlueMapAPI.getInstance().ifPresent(bmApi -> {
                                    for (org.bukkit.entity.Player p : getServer().getOnlinePlayers()) {
                                        boolean inOverworld = p.getWorld().getEnvironment() == org.bukkit.World.Environment.NORMAL
                                                && !p.getWorld().getName().contains("mine");
                                        boolean inRenderBounds = Math.abs(p.getLocation().getX()) <= 1000.0
                                                && Math.abs(p.getLocation().getZ()) <= 1000.0;
                                        boolean onSurface = p.getLocation().getBlock().getLightFromSky() >= 4;
                                        bmApi.getWebApp().setPlayerVisibility(p.getUniqueId(), inOverworld && inRenderBounds && onSurface);
                                    }
                                });
                            } catch (Throwable ignored) {}
                        }, 20L, 20L);
                    }
                });
            }
        } catch (Throwable t) {
            getLogger().info("[BlueMap] BlueMap integration deferred: " + t.getMessage());
        }
    }

    public void updateBlueMapMarkers() {
        try {
            de.bluecolored.bluemap.api.BlueMapAPI.getInstance().ifPresent(api -> {
                de.bluecolored.bluemap.api.markers.MarkerSet markerSet = de.bluecolored.bluemap.api.markers.MarkerSet.builder()
                        .label("Private Territories")
                        .toggleable(true)
                        .defaultHidden(false)
                        .build();

                for (PlacedPrivateBlock pb : placedPrivateBlocks.values()) {
                    if (!pb.placed) continue;
                    if (Math.abs(pb.x) > 1000 || Math.abs(pb.z) > 1000) continue;
                    PlacedPrivateBlock primary = pb.effectivePrimary();
                    int effRadius = Math.max(8, primary.radius);
                    long effFuel = primary.fuelSeconds;
                    String markerId = "core_" + pb.id;
                    String shapeId = "zone_" + pb.id;

                    int size = PrivateRules.radiusToSize(effRadius);
                    int chunks = PrivateRules.radiusToChunks(effRadius);
                    String fuelText = effFuel > 0 ? "<span style='color:#16a34a'>ACTIVE</span>" : "<span style='color:#ef4444'>DEPLETED</span>";

                    String detail = "<div style='font-family:sans-serif;padding:6px;min-width:180px;'>"
                            + "<b style='color:#0284c7;font-size:1.1em;'>Protection Core #" + pb.blockIndex + " (" + primary.clusterCoreCount + "/3 cores)</b><br>"
                            + "<b>Owner:</b> " + pb.ownerName + "<br>"
                            + "<b>Shield Area:</b> " + size + "×" + size + " (" + chunks + "×" + chunks + " chunks, Full Height)<br>"
                            + "<b>Shield Status:</b> " + fuelText + "<br>"
                            + "<b>Coordinates:</b> " + pb.x + ", " + pb.y + ", " + pb.z
                            + "</div>";

                    de.bluecolored.bluemap.api.markers.POIMarker poi = de.bluecolored.bluemap.api.markers.POIMarker.builder()
                            .label("Core #" + pb.blockIndex + " (" + pb.ownerName + ")")
                            .position(new com.flowpowered.math.vector.Vector3d(pb.x + 0.5, pb.y + 1.2, pb.z + 0.5))
                            .detail(detail)
                            .build();
                    markerSet.getMarkers().put(markerId, poi);

                    if (effRadius > 0) {
                        de.bluecolored.bluemap.api.math.Shape shape = de.bluecolored.bluemap.api.math.Shape.createRect(
                                PrivateRules.minCoord(pb.x, effRadius), PrivateRules.minCoord(pb.z, effRadius),
                                PrivateRules.maxCoord(pb.x, effRadius) + 1, PrivateRules.maxCoord(pb.z, effRadius) + 1
                        );
                        de.bluecolored.bluemap.api.math.Color lineColor = effFuel > 0
                                ? new de.bluecolored.bluemap.api.math.Color(2, 132, 199, 0.9f)
                                : new de.bluecolored.bluemap.api.math.Color(239, 68, 68, 0.9f);
                        de.bluecolored.bluemap.api.math.Color fillColor = effFuel > 0
                                ? new de.bluecolored.bluemap.api.math.Color(56, 189, 248, 0.25f)
                                : new de.bluecolored.bluemap.api.math.Color(239, 68, 68, 0.2f);

                        de.bluecolored.bluemap.api.markers.ShapeMarker zone = de.bluecolored.bluemap.api.markers.ShapeMarker.builder()
                                .label("Territory: " + pb.ownerName + " (" + chunks + "×" + chunks + " chunks)")
                                .shape(shape, pb.y)
                                .lineColor(lineColor)
                                .fillColor(fillColor)
                                .lineWidth(2)
                                .depthTestEnabled(false)
                                .detail(detail)
                                .build();
                        markerSet.getMarkers().put(shapeId, zone);
                    }
                }

                for (de.bluecolored.bluemap.api.BlueMapMap map : api.getMaps()) {
                    if (map.getWorld().getId().endsWith("overworld") || map.getId().contains("world")) {
                        map.getMarkerSets().put("private-territories", markerSet);
                    }
                }
            });
        } catch (Throwable ignored) {
        }
    }
    final Map<String, PlayerPrefixInfo> playerPrefixes = new ConcurrentHashMap<>();
    NamespacedKey scoreboardOffKey;
    NamespacedKey actionBarOffKey;
    final Set<UUID> actionBarDisabled = ConcurrentHashMap.newKeySet();
    final Map<UUID, ActionBarEntry> activeActionBars = new ConcurrentHashMap<>();
    private final Map<UUID, String> lastPrivateZoneByPlayer = new ConcurrentHashMap<>();
    private final Set<UUID> insideSpawnZonePlayers = ConcurrentHashMap.newKeySet();
    static final int AB_PRIO_ZONE = 2;
    static final int AB_PRIO_DENY = 3;
    static final int AB_PRIO_CRITICAL = 4;
    NamespacedKey playerLangKey;
    final Map<UUID, String> playerLanguage = new ConcurrentHashMap<>();
    final Map<UUID, org.bukkit.scoreboard.Scoreboard> playerScoreboards = new ConcurrentHashMap<>();
    final Map<UUID, Long> cachedBalances = new ConcurrentHashMap<>();
    final Set<UUID> scoreboardDisabled = ConcurrentHashMap.newKeySet();

    private void reclaimPrivateBlocks(Player player) {
        UUID uuid = player.getUniqueId();
        boolean en = languages.isEnglish(player);
        player.sendMessage(en
            ? "[Private] Checking your purchased private blocks..."
            : "§b[Приват] §7Проверяем купленные приватные блоки...");
        getServer().getScheduler().runTaskAsynchronously(this, () -> {
            var response = get(internalBase + "/private/list?uuid=" + uuid, requestTimeout);
            getServer().getScheduler().runTask(this, () -> {
                if (response == null || response.statusCode() != 200) {
                    player.sendMessage(languages.tr(player,
                        "§c[Приват] Сервер недоступен. Попробуйте через секунду.",
                        "[Private] Cannot contact server right now. Try again shortly."));
                    return;
                }
                try {
                    var array = com.google.gson.JsonParser.parseString(response.body()).getAsJsonArray();
                    if (array.isEmpty()) {
                        player.sendMessage(languages.tr(player,
                            "§e[Приват] У вас ещё нет купленных ядер привата! Купить: §f/ps buy§e.",
                            "[Private] You have not purchased any private blocks yet! Use /ps buy."));
                        return;
                    }
                    int reclaimed = 0;
                    for (var elem : array) {
                        var obj = elem.getAsJsonObject();
                        int blockIndex = obj.get("block_index").getAsInt();
                        boolean placed = obj.get("placed").getAsBoolean();
                        String worldName = obj.get("world").getAsString();
                        int x = obj.get("x").getAsInt();
                        int y = obj.get("y").getAsInt();
                        int z = obj.get("z").getAsInt();

                        if (placed) {
                            World w = getServer().getWorld(worldName);
                            if (w == null || w.getBlockAt(x, y, z).getType() != Material.LODESTONE) {
                                placed = false;
                                PlacedPrivateBlock removed = placedPrivateBlocks.remove(worldName + ":" + x + ":" + y + ":" + z);
                                List<UUID> preservedMembers = new ArrayList<>();
                                if (obj.has("members") && obj.get("members").isJsonArray()) {
                                    for (var m : obj.get("members").getAsJsonArray()) {
                                        try { preservedMembers.add(UUID.fromString(m.getAsString())); } catch (Exception ignored) {}
                                    }
                                }
                                PlacedPrivateBlock updated = removed != null ? removed : new PlacedPrivateBlock(
                                    obj.get("id").getAsString(), uuid, player.getName(), blockIndex,
                                    worldName, x, y, z, false, obj.get("radius").getAsInt(),
                                    obj.get("fuel_seconds").getAsLong(), obj.get("fuel_tier").getAsInt(),
                                    preservedMembers
                                );
                                if (removed != null) {
                                    PrivateClusterRules.preparePrimaryDismantle(removed, placedPrivateBlocks.values());
                                }
                                updated.placed = false;
                                updated.clusterCoreCount = 1;
                                updated.isClusterPrimary = true;
                                updated.clusterPrimary = updated;
                                updated.updateComputedRadius();
                                recomputePrivateClusters();
                                updateOwnedMetaFromBlock(updated);
                                syncPrivatePlacementAsync(updated, "dismantle");
                            }
                        }

                        if (!placed) {
                            if (!hasCoreItemInInventory(player, blockIndex)) {
                                var leftovers = player.getInventory().addItem(customItems.createProtectionCoreItem(blockIndex, uuid, player.getName(), languages.getPlayerLang(player)));
                                if (!leftovers.isEmpty()) {
                                    for (ItemStack leftover : leftovers.values()) {
                                        player.getWorld().dropItemNaturally(player.getLocation(), leftover);
                                    }
                                }
                                reclaimed++;
                                player.sendMessage(languages.isEnglish(player)
                                    ? String.format(Locale.ROOT, "§a[Private] Recovered your purchased Protection Core #%d for free!", blockIndex)
                                    : String.format(Locale.ROOT, "§a[Приват] Ядро привата №%d бесплатно восстановлено в инвентарь!", blockIndex));
                            } else {
                                player.sendMessage(languages.isEnglish(player)
                                    ? String.format(Locale.ROOT, "§e[Private] Protection Core #%d is already in your inventory.", blockIndex)
                                    : String.format(Locale.ROOT, "§e[Приват] Ядро привата №%d уже лежит у вас в инвентаре.", blockIndex));
                            }
                        } else {
                            player.sendMessage(languages.isEnglish(player)
                                ? String.format(Locale.ROOT, "§7[Private] Protection Core #%d is currently active at %s (%d, %d, %d).", blockIndex, worldName, x, y, z)
                                : String.format(Locale.ROOT, "§7[Приват] Ядро привата №%d сейчас установлено: %s (%d, %d, %d).", blockIndex, worldName, x, y, z));
                        }
                    }
                    if (reclaimed > 0) {
                        player.saveData();
                        player.playSound(player.getLocation(), org.bukkit.Sound.ENTITY_PLAYER_LEVELUP, 1.0f, 1.0f);
                    }
                } catch (Exception e) {
                    player.sendMessage(languages.tr(player,
                        "§c[Приват] Ошибка чтения статуса приватных блоков.",
                        "[Private] Error reading your private block status."));
                }
            });
        });
    }

    private void openPsMenuGui(Player player) {
        UUID uuid = player.getUniqueId();
        player.sendMessage(languages.tr(player,
            "§e[Приват] Открываем меню управления приватами...",
            "§e[Private] Opening protection manager..."));
        getServer().getScheduler().runTaskAsynchronously(this, () -> {
            var listResp = get(internalBase + "/private/list?uuid=" + uuid, requestTimeout);
            long coins = 0L;
            var balResp = post(internalBase + "/balance", "{\"uuid\":\"" + uuid + "\"}", requestTimeout);
            if (balResp != null && balResp.statusCode() == 200) {
                coins = Accounts.parseBalanceCoins(balResp.body());
            }
            long finalCoins = coins;
            com.google.gson.JsonArray array = new com.google.gson.JsonArray();
            if (listResp != null && listResp.statusCode() == 200) {
                try {
                    array = com.google.gson.JsonParser.parseString(listResp.body()).getAsJsonArray();
                } catch (Exception ignored) {}
            }
            com.google.gson.JsonArray finalArray = array;

            getServer().getScheduler().runTask(this, () -> {
                if (!player.isOnline()) return;
                boolean en = languages.isEnglish(player);

                PsMenuHolder holder = new PsMenuHolder(finalArray, finalCoins);
                Inventory inv = org.bukkit.Bukkit.createInventory(holder, 27, Component.text(en ? "§8Protection Cores & Travel" : "§8Ядра привата и телепорт"));
                holder.setInventory(inv);

                ItemStack pane = new ItemStack(Material.GRAY_STAINED_GLASS_PANE);
                ItemMeta pm = pane.getItemMeta();
                if (pm != null) {
                    pm.displayName(Component.text(" "));
                    pane.setItemMeta(pm);
                }
                for (int i = 0; i < 27; i++) {
                    inv.setItem(i, pane.clone());
                }

                Map<Integer, com.google.gson.JsonObject> owned = new HashMap<>();
                for (var elem : finalArray) {
                    var obj = elem.getAsJsonObject();
                    owned.put(obj.get("block_index").getAsInt(), obj);
                }

                // Slots for cores 1, 2, 3: 11, 13, 15
                int[] coreSlots = {11, 13, 15};
                for (int idx = 1; idx <= 3; idx++) {
                    int slot = coreSlots[idx - 1];
                    if (owned.containsKey(idx)) {
                        var obj = owned.get(idx);
                        boolean placed = obj.get("placed").getAsBoolean();
                        long fuel = obj.has("effective_fuel_seconds") ? obj.get("effective_fuel_seconds").getAsLong() : obj.get("fuel_seconds").getAsLong();
                        int size = obj.has("effective_size") ? obj.get("effective_size").getAsInt() : obj.get("size").getAsInt();
                        int chunks = PrivateRules.radiusToChunks(PrivateRules.sizeToRadius(size));

                        ItemStack coreItem = new ItemStack(placed ? (fuel > 0 ? Material.BEACON : Material.LODESTONE) : Material.RESPAWN_ANCHOR);
                        ItemMeta meta = coreItem.getItemMeta();
                        if (meta != null) {
                            meta.displayName(Component.text(String.format(Locale.ROOT, en ? "§6§lProtection Core #%d" : "§6§lЯдро привата №%d", idx)));
                            List<Component> lore = new ArrayList<>();
                            if (placed) {
                                String loc = String.format(Locale.ROOT, "%s (%d, %d, %d)",
                                    obj.get("world").getAsString(), obj.get("x").getAsInt(), obj.get("y").getAsInt(), obj.get("z").getAsInt());
                                lore.add(Component.text(en ? "§7Status: §aPlaced & Active" : "§7Статус: §aУстановлено и активно"));
                                lore.add(Component.text((en ? "§7Location: §f" : "§7Координаты: §f") + loc));
                                lore.add(Component.text(String.format(Locale.ROOT, en ? "§7Size: §e%dx%d blocks §7(%dx%d chunks)" : "§7Размер: §e%d×%d блоков §7(%d×%d чанков)", size, size, chunks, chunks)));
                                lore.add(Component.text((en ? "§7Fuel remaining: " : "§7Топливо: ") + (fuel > 0 ? "§a" + ExpeditionRules.formatDuration(fuel) : (en ? "§cDormant (No Fuel)" : "§cНе запитано (нет топлива)"))));
                                lore.add(Component.text(""));
                                if (fuel > 0) {
                                    lore.add(Component.text(en ? "§a§l▶ Click to Fast-Travel §7(" + ServerRules.number(ServerRules.current().travelPrice(), true) + " coins)" : "§a§l▶ Нажмите для телепорта §7(" + ServerRules.number(ServerRules.current().travelPrice(), false) + " монет)"));
                                } else {
                                    lore.add(Component.text(en ? "§cCannot fast-travel: Core needs fuel crystals" : "§cТелепорт недоступен: добавьте топливо в ядро"));
                                }
                            } else {
                                boolean inInv = hasCoreItemInInventory(player, idx);
                                lore.add(Component.text(en ? "§7Status: §ePurchased (Not Placed)" : "§7Статус: §eКуплено (не установлено)"));
                                if (inInv) {
                                    lore.add(Component.text(en ? "§a✔ Currently in your inventory (Place down to activate)" : "§a✔ Находится у вас в инвентаре (поставьте на землю)"));
                                } else {
                                    lore.add(Component.text(en ? "§cMissing / Not in inventory" : "§cОтсутствует в инвентаре"));
                                    lore.add(Component.text(""));
                                    lore.add(Component.text(en ? "§e§l▶ Click to Reclaim for Free" : "§e§l▶ Нажмите, чтобы вернуть бесплатно"));
                                }
                            }
                            meta.lore(lore);
                            coreItem.setItemMeta(meta);
                        }
                        inv.setItem(slot, coreItem);
                    } else {
                        // Not purchased yet
                        long price = PrivateRules.nextBlockPrice(idx - 1);
                        long reserve = PrivateRules.requiredReserve(idx);
                        boolean canAfford = finalCoins >= price + reserve;
                        boolean isNextInQueue = (idx == owned.size() + 1);

                        ItemStack lockItem = new ItemStack(isNextInQueue ? Material.NETHER_STAR : Material.BARRIER);
                        ItemMeta meta = lockItem.getItemMeta();
                        if (meta != null) {
                            meta.displayName(Component.text(String.format(Locale.ROOT, en ? "§7Protection Core #%d §8[Locked]" : "§7Ядро привата №%d §8[Закрыто]", idx)));
                            List<Component> lore = new ArrayList<>();
                            lore.add(Component.text(String.format(Locale.ROOT, en ? "§7Purchase Cost: §6%,d coins" : "§7Цена покупки: §6%,d монет", price)));
                            lore.add(Component.text(en ? "§7Territory: 1x1 up to 30x30 chunks (stack up to 3 cores), full height" : "§7Зона: от 1×1 до 30×30 чанков (кластер до 3 ядер), от дна до неба"));
                            lore.add(Component.text(""));
                            if (isNextInQueue) {
                                if (canAfford) {
                                    lore.add(Component.text(en ? "§a§l▶ Click to Purchase!" : "§a§l▶ Нажмите для покупки!"));
                                } else {
                                    lore.add(Component.text(reserve > 0
                                        ? (en ? "§cInsufficient coins (" + ServerRules.reserve(true) + "c reserve required)" : "§cНедостаточно монет (нужен резерв " + ServerRules.reserve(false) + " монет)")
                                        : (en ? "§cInsufficient coins" : "§cНедостаточно монет")));
                                }
                            } else {
                                lore.add(Component.text(en ? "§8Purchase Core #" + (idx - 1) + " first" : "§8Сначала купите Ядро №" + (idx - 1)));
                            }
                            meta.lore(lore);
                            lockItem.setItemMeta(meta);
                        }
                        inv.setItem(slot, lockItem);
                    }
                }

                // Balance info at slot 4
                ItemStack bal = new ItemStack(Material.GOLD_INGOT);
                ItemMeta bm = bal.getItemMeta();
                if (bm != null) {
                    bm.displayName(Component.text(en ? "§6§lYour Coin Balance" : "§6§lВаш баланс"));
                    bm.lore(en
                        ? List.of(
                            Component.text(String.format(Locale.ROOT, "§7Available: §6%,d coins", finalCoins)),
                            Component.text("§7Fast-travel fee: §e" + ServerRules.number(ServerRules.current().travelPrice(), true) + " coins"),
                            Component.text("§7Minimum required reserve: §e" + ServerRules.reserve(true) + " coins")
                        )
                        : List.of(
                            Component.text(String.format(Locale.ROOT, "§7Доступно: §6%,d монет", finalCoins)),
                            Component.text("§7Стоимость телепорта: §e" + ServerRules.number(ServerRules.current().travelPrice(), false) + " монет"),
                            Component.text("§7Неснижаемый резерв: §e" + ServerRules.reserve(false) + " монет")
                        ));
                    bal.setItemMeta(bm);
                }
                inv.setItem(4, bal);

                // Reclaim all button at slot 22
                ItemStack reclaim = new ItemStack(Material.HOPPER);
                ItemMeta rm = reclaim.getItemMeta();
                if (rm != null) {
                    rm.displayName(Component.text(en ? "§e§lReclaim All Missing Cores" : "§e§lВернуть пропавшие ядра"));
                    rm.lore(en
                        ? List.of(
                            Component.text("§7Recover any unplaced cores that were lost"),
                            Component.text("§7or destroyed back into your inventory."),
                            Component.text(""),
                            Component.text("§e▶ Click to Reclaim")
                        )
                        : List.of(
                            Component.text("§7Восстанавливает потерянные или не"),
                            Component.text("§7установленные ядра обратно в инвентарь."),
                            Component.text(""),
                            Component.text("§e▶ Нажмите для возврата")
                        ));
                    reclaim.setItemMeta(rm);
                }
                inv.setItem(22, reclaim);

                player.openInventory(inv);
                player.playSound(player.getLocation(), Sound.BLOCK_CHEST_OPEN, 0.8f, 1.2f);
            });
        });
    }

    void handlePsMenuClick(Player player, PsMenuHolder holder, int slot) {
        if (slot == 22) {
            player.closeInventory();
            reclaimPrivateBlocks(player);
            return;
        }

        int targetIdx = switch (slot) {
            case 11 -> 1;
            case 13 -> 2;
            case 15 -> 3;
            default -> 0;
        };
        if (targetIdx == 0) return;

        Map<Integer, com.google.gson.JsonObject> owned = new HashMap<>();
        for (var elem : holder.getBlocks()) {
            var obj = elem.getAsJsonObject();
            owned.put(obj.get("block_index").getAsInt(), obj);
        }

        if (owned.containsKey(targetIdx)) {
            var obj = owned.get(targetIdx);
            boolean placed = obj.get("placed").getAsBoolean();
            if (placed) {
                player.closeInventory();
                handlePrivateTeleport(player, targetIdx);
            } else {
                boolean inInv = hasCoreItemInInventory(player, targetIdx);
                if (inInv) {
                    player.playSound(player.getLocation(), Sound.ENTITY_VILLAGER_YES, 0.8f, 1.0f);
                    player.sendMessage(languages.tr(player,
                        "§e[Приват] Ядро №" + targetIdx + " уже лежит в вашем инвентаре! Поставьте его на землю.",
                        "§e[Private] Protection Core #" + targetIdx + " is already in your inventory! Place it on the ground."));
                } else {
                    player.closeInventory();
                    player.getInventory().addItem(customItems.createProtectionCoreItem(targetIdx, player.getUniqueId(), player.getName(), languages.getPlayerLang(player)));
                    player.playSound(player.getLocation(), Sound.ENTITY_PLAYER_LEVELUP, 1.0f, 1.0f);
                    player.sendMessage(languages.isEnglish(player)
                        ? String.format(Locale.ROOT, "§a[Private] Recovered Protection Core #%d for free into your inventory!", targetIdx)
                        : String.format(Locale.ROOT, "§a[Приват] Ядро привата №%d бесплатно возвращено в инвентарь!", targetIdx));
                }
            }
        } else {
            // Check if it's the next purchasable core
            if (targetIdx == owned.size() + 1) {
                player.closeInventory();
                psCommand(player, new String[]{"buy"});
            } else {
                player.playSound(player.getLocation(), Sound.ENTITY_VILLAGER_NO, 1.0f, 0.8f);
                player.sendMessage(languages.tr(player,
                    "§c[Приват] Сначала купите Ядро №" + (targetIdx - 1) + "!",
                    "§c[Private] You must purchase Core #" + (targetIdx - 1) + " first!"));
            }
        }
    }

    private void psCommand(Player player, String[] args) {
        if (args.length == 0 || args[0].equalsIgnoreCase("gui") || args[0].equalsIgnoreCase("menu")) {
            openPsMenuGui(player);
            return;
        }
        boolean en = languages.isEnglish(player);
        if (args[0].equalsIgnoreCase("help")) {
            if (en) {
                player.sendMessage("§6=== Private Block System ===");
                player.sendMessage("§e/ps buy §7— Buy next private block (" + ServerRules.numbers(ServerRules.current().privatePrices(), true) + " coins)");
                player.sendMessage("§e/ps tp [1|2|3] §7— Fast travel to your placed & fueled core (" + ServerRules.number(ServerRules.current().travelPrice(), true) + "c, 3s warmup)");
                player.sendMessage("§e/home [1|2|3] §7— Quick alias for /ps tp");
                player.sendMessage("§e/ps claim §7— Recover any destroyed or lost private blocks for free");
                player.sendMessage("§e/ps list §7— List all your owned private blocks and status");
                player.sendMessage("§e/ps add <player> §7— Add a trusted friend to current private block");
                player.sendMessage("§e/ps remove <player> §7— Remove friend from current private block");
                player.sendMessage("§e/ps info §7— View details of the private block where you stand");
                player.sendMessage("§e/ps raid §7— Base raiding rules and breach charges");
            } else {
                player.sendMessage("§6=== Система приватов ===");
                player.sendMessage("§e/ps buy §7— Купить Ядро привата (" + ServerRules.numbers(ServerRules.current().privatePrices(), false) + " монет)");
                player.sendMessage("§e/ps tp [1|2|3] §7— Телепорт к активному ядру (" + ServerRules.number(ServerRules.current().travelPrice(), false) + " монет, задержка 3 с)");
                player.sendMessage("§e/home [1|2|3] §7— Быстрый телепорт к привату");
                player.sendMessage("§e/ps claim §7— Бесплатно вернуть потерянные ядра");
                player.sendMessage("§e/ps list §7— Список всех ваших приватов и статус топлива");
                player.sendMessage("§e/ps add <игрок> §7— Добавить друга в текущий приват");
                player.sendMessage("§e/ps remove <игрок> §7— Удалить игрока из привата");
                player.sendMessage("§e/ps info §7— Информация о привате под ногами");
                player.sendMessage("§e/ps raid §7— Правила рейдов и пробивных зарядов");
            }
            return;
        }
        if (args[0].equalsIgnoreCase("tp") || args[0].equalsIgnoreCase("teleport") || args[0].equalsIgnoreCase("home")) {
            int targetIndex = 1;
            if (args.length >= 2) {
                try {
                    targetIndex = Integer.parseInt(args[1]);
                } catch (NumberFormatException e) {
                    player.sendMessage(en ? "§c[Private] Usage: /ps tp [1|2|3] or /home [1|2|3]" : "§c[Приват] Использование: /ps tp [1|2|3] или /home [1|2|3]");
                    return;
                }
            }
            if (targetIndex < 1 || targetIndex > 3) {
                player.sendMessage(en ? "§c[Private] Invalid Protection Core index. Choose 1, 2, or 3." : "§c[Приват] Укажите номер ядра: 1, 2 или 3.");
                return;
            }
            handlePrivateTeleport(player, targetIndex);
            return;
        }
        if (args[0].equalsIgnoreCase("raid")) {
            raidShop.raidCommand(player, java.util.Arrays.copyOfRange(args, 1, args.length));
            return;
        }
        if (args[0].equalsIgnoreCase("claim") || args[0].equalsIgnoreCase("get") || args[0].equalsIgnoreCase("reclaim")) {
            reclaimPrivateBlocks(player);
            return;
        }
        if (args[0].equalsIgnoreCase("buy")) {
            UUID uuid = player.getUniqueId();
            String username = player.getName();
            player.sendMessage(en ? "[Private] Checking private block availability..." : "§b[Приват] §7Проверяем доступные слоты привата...");
            getServer().getScheduler().runTaskAsynchronously(this, () -> {
                var listResp = get(internalBase + "/private/list?uuid=" + uuid, requestTimeout);
                getServer().getScheduler().runTask(this, () -> {
                    boolean isEn = languages.isEnglish(player);
                    if (listResp != null && listResp.statusCode() == 200) {
                        try {
                            var array = com.google.gson.JsonParser.parseString(listResp.body()).getAsJsonArray();
                            for (var elem : array) {
                                var obj = elem.getAsJsonObject();
                                int idx = obj.get("block_index").getAsInt();
                                boolean placed = obj.get("placed").getAsBoolean();
                                if (!placed && !hasCoreItemInInventory(player, idx)) {
                                    var leftovers = player.getInventory().addItem(customItems.createProtectionCoreItem(idx, uuid, username, languages.getPlayerLang(player)));
                                    for (ItemStack leftover : leftovers.values()) {
                                        player.getWorld().dropItemNaturally(player.getLocation(), leftover);
                                    }
                                    player.saveData();
                                    player.playSound(player.getLocation(), org.bukkit.Sound.ENTITY_PLAYER_LEVELUP, 1.0f, 1.0f);
                                    player.sendMessage(isEn
                                        ? String.format(Locale.ROOT, "§a[Private] You already own Protection Core #%d! Recovered it for free into your inventory.", idx)
                                        : String.format(Locale.ROOT, "§a[Приват] У вас уже куплено Ядро №%d! Бесплатно выдано в инвентарь.", idx));
                                    return;
                                }
                            }
                            if (array.size() >= 3) {
                                player.sendMessage(isEn
                                    ? "§e[Private] You already own the maximum of 3 private blocks! Use /ps list or /ps claim to manage them."
                                    : "§e[Приват] У вас уже максимальные 3 ядра привата! Управление: /ps list или /ps claim.");
                                return;
                            }
                        } catch (Exception ignored) {}
                    }

                    shopPurchases.startPurchase(player, "private", 0, null);
                });
            });
            return;
        }
        if (args[0].equalsIgnoreCase("list")) {
            UUID uuid = player.getUniqueId();
            getServer().getScheduler().runTaskAsynchronously(this, () -> {
                var response = get(internalBase + "/private/list?uuid=" + uuid, requestTimeout);
                getServer().getScheduler().runTask(this, () -> {
                    boolean nowEn = languages.isEnglish(player);
                    if (response == null || response.statusCode() != 200) {
                        player.sendMessage(nowEn ? "[Private] Cannot fetch your private blocks right now." : "§c[Приват] Не удалось загрузить список приватов.");
                        return;
                    }
                    try {
                        var array = com.google.gson.JsonParser.parseString(response.body()).getAsJsonArray();
                        player.sendMessage(nowEn
                            ? "§6=== Your Private Blocks (" + array.size() + "/3 Purchased) ==="
                            : "§6=== Ваши приваты (куплено " + array.size() + "/3) ===");
                        Map<Integer, com.google.gson.JsonObject> owned = new HashMap<>();
                        for (var elem : array) {
                            var obj = elem.getAsJsonObject();
                            owned.put(obj.get("block_index").getAsInt(), obj);
                        }
                        for (int i = 1; i <= 3; i++) {
                            if (owned.containsKey(i)) {
                                var obj = owned.get(i);
                                boolean placed = obj.get("placed").getAsBoolean();
                                long fuel = obj.has("effective_fuel_seconds") ? obj.get("effective_fuel_seconds").getAsLong() : obj.get("fuel_seconds").getAsLong();
                                int size = obj.has("effective_size") ? obj.get("effective_size").getAsInt() : obj.get("size").getAsInt();
                                if (placed) {
                                    String loc = String.format(Locale.ROOT, "%s (%d, %d, %d)",
                                        obj.get("world").getAsString(), obj.get("x").getAsInt(), obj.get("y").getAsInt(), obj.get("z").getAsInt());
                                    player.sendMessage(nowEn
                                        ? String.format(Locale.ROOT, "§e#%d: §aPlaced §7at %s | §bSize: %dx%d | §7Fuel: %s",
                                            i, loc, size, size, fuel > 0 ? "§a" + ExpeditionRules.formatDuration(fuel) : "§cDormant (No Fuel)")
                                        : String.format(Locale.ROOT, "§e№%d: §aУстановлено §7(%s) | §b%d×%d | §7Топливо: %s",
                                            i, loc, size, size, fuel > 0 ? "§a" + ExpeditionRules.formatDuration(fuel) : "§cНе запитано"));
                                    if (fuel > 0) {
                                        player.sendMessage(nowEn
                                            ? String.format(Locale.ROOT, "  §7↳ Type §e/ps tp %d §7or §e/home %d §7to fast-travel (" + ServerRules.number(ServerRules.current().travelPrice(), true) + " coins)", i, i)
                                            : String.format(Locale.ROOT, "  §7↳ Телепорт: §e/ps tp %d §7или §e/home %d §7(" + ServerRules.number(ServerRules.current().travelPrice(), false) + " монет)", i, i));
                                    }
                                } else {
                                    boolean inInv = hasCoreItemInInventory(player, i);
                                    if (inInv) {
                                        player.sendMessage(nowEn
                                            ? String.format(Locale.ROOT, "§e#%d: §7In your inventory (Ready to place)", i)
                                            : String.format(Locale.ROOT, "§e№%d: §7В инвентаре (можно ставить)", i));
                                    } else {
                                        player.sendMessage(nowEn
                                            ? String.format(Locale.ROOT, "§e#%d: §cNot Placed / Missing §7(Type §a/ps claim §7to recover for free)", i)
                                            : String.format(Locale.ROOT, "§e№%d: §cОтсутствует §7(введите §a/ps claim §7для бесплатного возврата)", i));
                                    }
                                }
                            } else {
                                long price = PrivateRules.nextBlockPrice(i - 1);
                                player.sendMessage(nowEn
                                    ? String.format(Locale.ROOT, "§8#%d: Not purchased (Buy for %,d coins with /ps buy)", i, price)
                                    : String.format(Locale.ROOT, "§8№%d: Не куплено (купить за %,d монет: /ps buy)", i, price));
                            }
                        }
                    } catch (Exception e) {
                        player.sendMessage(nowEn ? "[Private] Error parsing block list." : "§c[Приват] Ошибка разбора списка приватов.");
                    }
                });
            });
            return;
        }
        if (args[0].equalsIgnoreCase("info")) {
            PlacedPrivateBlock pb = getProtectingBlock(player.getLocation());
            if (pb == null) {
                player.sendMessage(en
                    ? "[Private] You are not currently standing inside any protected zone."
                    : "§e[Приват] Вы находитесь на дикой территории (вне привата).");
                return;
            }
            int size = PrivateRules.radiusToSize(pb.radius);
            int chunks = PrivateRules.radiusToChunks(pb.radius);
            int cores = pb.clusterCoreCount;
            boolean inMap = FuelRules.isInsideRenderedMap(pb.world, pb.x, pb.z);
            int c1 = PrivateRules.radiusToChunks(FuelRules.fuelRadius(cores, 1, inMap));
            int c2 = PrivateRules.radiusToChunks(FuelRules.fuelRadius(cores, 2, inMap));
            int c3 = PrivateRules.radiusToChunks(FuelRules.fuelRadius(cores, 3, inMap));
            int c4 = PrivateRules.radiusToChunks(FuelRules.fuelRadius(cores, 4, inMap));
            if (en) {
                player.sendMessage("§6=== Protection Zone Info ===");
                player.sendMessage("§7Owner: §f" + pb.ownerName + " §7| Linked Cores: §e" + cores + "/3");
                player.sendMessage(String.format(Locale.ROOT, "§7Size: §e%dx%d blocks §7(%dx%d chunks, Full World Height)", size, size, chunks, chunks));
                player.sendMessage("§7Fuel Queue (Shared):");
                player.sendMessage("  §d• Tier 4 (" + c4 + "x" + c4 + "): §f" + ExpeditionRules.formatDuration(pb.tier4Seconds) + (pb.tier4Seconds > 0 ? " §a[ACTIVE]" : ""));
                player.sendMessage("  §c• Tier 3 (" + c3 + "x" + c3 + "): §f" + ExpeditionRules.formatDuration(pb.tier3Seconds) + (pb.tier4Seconds == 0 && pb.tier3Seconds > 0 ? " §a[ACTIVE]" : ""));
                player.sendMessage("  §b• Tier 2 (" + c2 + "x" + c2 + "): §f" + ExpeditionRules.formatDuration(pb.tier2Seconds) + (pb.tier4Seconds == 0 && pb.tier3Seconds == 0 && pb.tier2Seconds > 0 ? " §a[ACTIVE]" : ""));
                player.sendMessage("  §6• Tier 1 (" + c1 + "x" + c1 + "): §f" + ExpeditionRules.formatDuration(pb.tier1Seconds) + (pb.tier4Seconds == 0 && pb.tier3Seconds == 0 && pb.tier2Seconds == 0 && pb.tier1Seconds > 0 ? " §a[ACTIVE]" : ""));
                player.sendMessage("§7Total Fuel: " + (pb.fuelSeconds > 0 ? "§a" + ExpeditionRules.formatDuration(pb.fuelSeconds) : "§c00:00 (Inactive)"));
                player.sendMessage("§7Members: §f" + (pb.members.isEmpty() ? "None" : pb.members.size() + " players"));
            } else {
                player.sendMessage("§6=== Информация о привате ===");
                player.sendMessage("§7Владелец: §f" + pb.ownerName + " §7| Ядер в кластере: §e" + cores + "/3");
                player.sendMessage(String.format(Locale.ROOT, "§7Размер: §e%d×%d блоков §7(%d×%d чанков, на всю высоту)", size, size, chunks, chunks));
                player.sendMessage("§7Очередь топлива (общая):");
                player.sendMessage("  §d• 4 ур. (" + c4 + "×" + c4 + "): §f" + ExpeditionRules.formatDuration(pb.tier4Seconds) + (pb.tier4Seconds > 0 ? " §a[АКТИВНО]" : ""));
                player.sendMessage("  §c• 3 ур. (" + c3 + "×" + c3 + "): §f" + ExpeditionRules.formatDuration(pb.tier3Seconds) + (pb.tier4Seconds == 0 && pb.tier3Seconds > 0 ? " §a[АКТИВНО]" : ""));
                player.sendMessage("  §b• 2 ур. (" + c2 + "×" + c2 + "): §f" + ExpeditionRules.formatDuration(pb.tier2Seconds) + (pb.tier4Seconds == 0 && pb.tier3Seconds == 0 && pb.tier2Seconds > 0 ? " §a[АКТИВНО]" : ""));
                player.sendMessage("  §6• 1 ур. (" + c1 + "×" + c1 + "): §f" + ExpeditionRules.formatDuration(pb.tier1Seconds) + (pb.tier4Seconds == 0 && pb.tier3Seconds == 0 && pb.tier2Seconds == 0 && pb.tier1Seconds > 0 ? " §a[АКТИВНО]" : ""));
                player.sendMessage("§7Всего топлива: " + (pb.fuelSeconds > 0 ? "§a" + ExpeditionRules.formatDuration(pb.fuelSeconds) : "§c00:00 (не активно)"));
                player.sendMessage("§7Участники: §f" + (pb.members.isEmpty() ? "нет" : pb.members.size() + " чел."));
            }
            return;
        }
        if (args[0].equalsIgnoreCase("border")) {
            handlePrivateBorder(player, args);
            return;
        }
        if (args[0].equalsIgnoreCase("add")) {
            if (args.length < 2) {
                player.sendMessage(en ? "[Private] Usage: /ps add <player>" : "§e[Приват] Использование: /ps add <игрок>");
                return;
            }
            PlacedPrivateBlock pb = getProtectingBlock(player.getLocation());
            if (pb == null || !pb.ownerUuid.equals(player.getUniqueId())) {
                player.sendMessage(en
                    ? "[Private] You must be standing inside a private zone that YOU own!"
                    : "§c[Приват] Встаньте внутри привата, которым владеете вы!");
                return;
            }
            Player target = getServer().getPlayer(args[1]);
            if (target == null || !target.isOnline()) {
                player.sendMessage(en
                    ? "[Private] Player '" + args[1] + "' is not online."
                    : "§c[Приват] Игрок «" + args[1] + "» сейчас не в сети.");
                return;
            }
            if (target.getUniqueId().equals(player.getUniqueId())) {
                player.sendMessage(en ? "[Private] You are already the owner of this zone!" : "§e[Приват] Вы уже владелец этого привата!");
                return;
            }
            if (!pb.members.contains(target.getUniqueId())) {
                pb.members.add(target.getUniqueId());
                updateOwnedMetaFromBlock(pb);
                syncPrivateMembersAsync(pb);
                player.sendMessage(en
                    ? "[Private] Added " + target.getName() + " as a trusted member of this zone."
                    : "§a[Приват] Игрок §f" + target.getName() + " §aдобавлен в доверенные этого привата.");
                target.sendMessage(languages.tr(target,
                    "§a[Приват] Игрок §f" + player.getName() + " §aдобавил вас в свой приват!",
                    "[Private] You were added as a trusted member to " + player.getName() + "'s private zone!"));
            } else {
                player.sendMessage(en
                    ? "[Private] " + target.getName() + " is already a member of this zone."
                    : "§e[Приват] " + target.getName() + " уже состоит в этом привате.");
            }
            return;
        }
        if (args[0].equalsIgnoreCase("remove")) {
            if (args.length < 2) {
                player.sendMessage(en ? "[Private] Usage: /ps remove <player>" : "§e[Приват] Использование: /ps remove <игрок>");
                return;
            }
            PlacedPrivateBlock pb = getProtectingBlock(player.getLocation());
            if (pb == null || !pb.ownerUuid.equals(player.getUniqueId())) {
                player.sendMessage(en
                    ? "[Private] You must be standing inside a private zone that YOU own!"
                    : "§c[Приват] Встаньте внутри привата, которым владеете вы!");
                return;
            }
            Player target = getServer().getPlayer(args[1]);
            UUID targetUuid = target != null ? target.getUniqueId() : null;
            if (targetUuid != null && pb.members.remove(targetUuid)) {
                updateOwnedMetaFromBlock(pb);
                syncPrivateMembersAsync(pb);
                player.sendMessage(en
                    ? "[Private] Removed " + target.getName() + " from this zone."
                    : "§a[Приват] Игрок §f" + target.getName() + " §aудалён из этого привата.");
            } else {
                player.sendMessage(en
                    ? "[Private] Player not found in this zone's member list."
                    : "§c[Приват] Игрок не найден в списке участников этого привата.");
            }
            return;
        }
        player.sendMessage(en ? "[Private] Unknown subcommand. Use /ps for help." : "§e[Приват] Неизвестная подкоманда. Введите /ps help.");
    }

    private void handlePrivateBorder(Player player, String[] args) {
        int requestedIndex = -1;
        if (args.length >= 2) {
            try {
                requestedIndex = Integer.parseInt(args[1]);
                if (requestedIndex < 1 || requestedIndex > 3) {
                    player.sendMessage(languages.tr(player,
                        "§c[Приват] Номер ядра должен быть 1, 2 или 3.",
                        "§c[Private] Core index must be 1, 2, or 3."));
                    return;
                }
            } catch (NumberFormatException e) {
                player.sendMessage(languages.tr(player,
                    "§c[Приват] Использование: /ps border [1|2|3]",
                    "§c[Private] Usage: /ps border [1|2|3]"));
                return;
            }
        }

        String worldName = player.getWorld().getName();
        PlacedPrivateBlock pb;
        if (requestedIndex > 0) {
            pb = getPlacedBlockByUserAndIndex(player.getUniqueId(), requestedIndex);
        } else {
            pb = getProtectingBlock(player.getLocation());
            if (pb != null && !pb.ownerUuid.equals(player.getUniqueId()) && !pb.members.contains(player.getUniqueId())) {
                pb = null;
            }
            if (pb == null) {
                double bestDist = Double.MAX_VALUE;
                for (PlacedPrivateBlock cand : placedPrivateBlocks.values()) {
                    if (!cand.placed || !cand.ownerUuid.equals(player.getUniqueId()) || !cand.world.equals(worldName)) {
                        continue;
                    }
                    double dx = cand.x - player.getLocation().getX();
                    double dz = cand.z - player.getLocation().getZ();
                    double distSq = dx * dx + dz * dz;
                    if (distSq < bestDist) {
                        bestDist = distSq;
                        pb = cand;
                    }
                }
            }
            if (pb != null && pb.clusterPrimary != null) {
                pb = pb.clusterPrimary;
            }
        }

        if (pb == null || !pb.placed) {
            player.sendMessage(languages.tr(player,
                "§c[Приват] В этом мире нет установленного Ядра привата. Купите и поставьте: /ps buy.",
                "§c[Private] No placed Protection Core found in this world. Buy & place one with /ps buy."));
            return;
        }
        if (!pb.world.equals(worldName)) {
            player.sendMessage(languages.tr(player,
                "§c[Приват] Ядро привата №" + pb.blockIndex + " находится в мире «" + pb.world + "».",
                "§c[Private] Protection Core #" + pb.blockIndex + " is in world '" + pb.world + "'."));
            return;
        }

        int effectiveRadius = Math.max(8, pb.effectiveRadius());
        int minX = PrivateRules.minCoord(pb.x, effectiveRadius);
        int maxX = PrivateRules.maxCoord(pb.x, effectiveRadius);
        int minZ = PrivateRules.minCoord(pb.z, effectiveRadius);
        int maxZ = PrivateRules.maxCoord(pb.z, effectiveRadius);
        int size = PrivateRules.radiusToSize(effectiveRadius);
        int chunks = PrivateRules.radiusToChunks(effectiveRadius);

        player.sendMessage(String.format(
            Locale.ROOT,
            languages.tr(
                player,
                "§b[Приват] Показываем границы §fЯдра #%d §b(§f%dx%d блоков / %dx%d чанков§b) на 20 сек.",
                "§b[Private] Showing §fCore #%d §bperimeter (§f%dx%d blocks / %dx%d chunks§b) for 20s."
            ),
            pb.blockIndex, size, size, chunks, chunks
        ));
        player.playSound(player.getLocation(), Sound.BLOCK_AMETHYST_BLOCK_CHIME, 0.7f, 1.3f);

        final World world = player.getWorld();
        final Particle.DustOptions dust = new Particle.DustOptions(Color.fromRGB(0, 229, 255), 1.4f);
        final int[] remainingTicks = {40};
        getServer().getScheduler().runTaskTimer(this, task -> {
            if (!isEnabled() || !player.isOnline() || !player.getWorld().equals(world) || remainingTicks[0]-- <= 0) {
                task.cancel();
                return;
            }
            Location pLoc = player.getLocation();
            double px = pLoc.getX();
            double py = pLoc.getY() + 1.1;
            double pz = pLoc.getZ();
            int maxDist = 64;

            for (int x = minX; x <= maxX; x += 2) {
                if (Math.abs(x - px) <= maxDist) {
                    if (Math.abs(minZ - pz) <= maxDist) {
                        player.spawnParticle(Particle.DUST, x + 0.5, py, minZ + 0.5, 1, 0, 0.25, 0, 0, dust);
                    }
                    if (Math.abs(maxZ - pz) <= maxDist) {
                        player.spawnParticle(Particle.DUST, x + 0.5, py, maxZ + 0.5, 1, 0, 0.25, 0, 0, dust);
                    }
                }
            }
            for (int z = minZ; z <= maxZ; z += 2) {
                if (Math.abs(z - pz) <= maxDist) {
                    if (Math.abs(minX - px) <= maxDist) {
                        player.spawnParticle(Particle.DUST, minX + 0.5, py, z + 0.5, 1, 0, 0.25, 0, 0, dust);
                    }
                    if (Math.abs(maxX - px) <= maxDist) {
                        player.spawnParticle(Particle.DUST, maxX + 0.5, py, z + 0.5, 1, 0, 0.25, 0, 0, dust);
                    }
                }
            }
        }, 0L, 10L);
    }

    private void handlePrivateTeleport(Player player, int targetIndex) {
        PlacedPrivateBlock pb = getPlacedBlockByUserAndIndex(player.getUniqueId(), targetIndex);
        boolean en = languages.isEnglish(player);
        if (pb == null || !pb.placed) {
            player.sendMessage(en
                ? String.format(Locale.ROOT, "§c[Private] Protection Core #%d is not placed in the world! Use /ps list to view status.", targetIndex)
                : String.format(Locale.ROOT, "§c[Приват] Ядро привата №%d не установлено в мире! Проверить статус: /ps list.", targetIndex));
            return;
        }
        if (pb.effectiveFuelSeconds() <= 0) {
            player.sendMessage(en
                ? String.format(Locale.ROOT, "§c[Private] Protection Core #%d is dormant (out of fuel)! Deposit fuel crystals to activate fast travel.", targetIndex)
                : String.format(Locale.ROOT, "§c[Приват] Ядро привата №%d без топлива! Загрузите кристаллы, чтобы включить телепорт.", targetIndex));
            return;
        }
        World destinationWorld = getServer().getWorld(pb.world);
        if (destinationWorld == null) {
            player.sendMessage(en
                ? "§c[Private] Destination world '" + pb.world + "' is currently unavailable."
                : "§c[Приват] Мир «" + pb.world + "» сейчас недоступен.");
            return;
        }

        if (pvpCombat.isInPvpCombat(player)) {
            player.sendMessage(en
                ? "§c[Private] You cannot teleport while in PvP combat!"
                : "§c[Приват] Нельзя телепортироваться в режиме PvP!");
            return;
        }
        long lastCombat = lastCombatMillis.getOrDefault(player.getUniqueId(), 0L);
        long now = System.currentTimeMillis();
        if (now - lastCombat < 10_000L) {
            long waitSec = (10_000L - (now - lastCombat) + 999) / 1000;
            player.sendMessage(en
                ? "§c[Private] You cannot fast travel while in combat! Wait " + waitSec + "s without taking damage."
                : "§c[Приват] Нельзя телепортироваться в бою! Подождите " + waitSec + " с без урона.");
            return;
        }

        long cdUntil = teleportCooldowns.getOrDefault(player.getUniqueId(), 0L);
        if (now < cdUntil) {
            long remainSec = (cdUntil - now + 999) / 1000;
            player.sendMessage(en
                ? "§e[Private] Fast travel is on cooldown. Wait " + remainSec + "s."
                : "§e[Приват] Телепорт перезаряжается. Подождите " + remainSec + " с.");
            return;
        }

        if (activeTeleportWarmups.containsKey(player.getUniqueId())) {
            player.sendMessage(en
                ? "§e[Private] You already have an active fast travel in progress!"
                : "§e[Приват] Телепортация уже выполняется!");
            return;
        }

        int landY = pb.y + 1;
        while (landY < destinationWorld.getMaxHeight() - 2 && destinationWorld.getBlockAt(pb.x, landY, pb.z).getType().isSolid()) {
            landY++;
        }
        Location landingLoc = new Location(destinationWorld, pb.x + 0.5, landY, pb.z + 0.5, player.getLocation().getYaw(), player.getLocation().getPitch());

        Location origin = player.getLocation().clone();
        player.sendMessage(en
            ? String.format(Locale.ROOT, "§e[Private] Fast traveling to Protection Core #%d in 3 seconds... Do not move! (Cost: " + ServerRules.number(ServerRules.current().travelPrice(), true) + " coins)", targetIndex)
            : String.format(Locale.ROOT, "§e[Приват] Телепорт к Ядру привата №%d через 3 секунды... Не двигайтесь! (Цена: " + ServerRules.number(ServerRules.current().travelPrice(), false) + " монет)", targetIndex));
        player.playSound(origin, Sound.BLOCK_NOTE_BLOCK_PLING, 1.0f, 1.0f);

        org.bukkit.scheduler.BukkitTask warmupTask = new BukkitRunnable() {
            int ticksElapsed = 0;

            @Override
            public void run() {
                if (!player.isOnline()) {
                    activeTeleportWarmups.remove(player.getUniqueId());
                    cancel();
                    return;
                }
                ticksElapsed += 5;

                Location current = player.getLocation();
                current.getWorld().spawnParticle(Particle.PORTAL, current.clone().add(0, 0.4, 0), 8, 0.2, 0.3, 0.2, 0.05);

                if (ticksElapsed % 20 == 0 && ticksElapsed < 60) {
                    player.playSound(current, Sound.BLOCK_NOTE_BLOCK_PLING, 0.8f, 1.2f);
                }

                if (ticksElapsed >= 60) {
                    activeTeleportWarmups.remove(player.getUniqueId());
                    cancel();
                    shopPurchases.executeTeleportAsync(player, targetIndex, landingLoc);
                }
            }
        }.runTaskTimer(this, 5L, 5L);

        activeTeleportWarmups.put(player.getUniqueId(), warmupTask);
    }

    void cancelTeleportWarmup(Player player, String reason) {
        org.bukkit.scheduler.BukkitTask task = activeTeleportWarmups.remove(player.getUniqueId());
        if (task != null) {
            task.cancel();
            player.sendMessage(languages.tr(player, "§c[Приват] ", "§c[Private] ") + reason);
            player.playSound(player.getLocation(), Sound.ENTITY_ITEM_BREAK, 1.0f, 0.8f);
        }
    }

    private static boolean isProtectedContainerOrCoreMaterial(Material type) {
        return type != null && PrivateRules.isProtectedContainerOrCore(type.name());
    }

    private void recordBreachedBlockWithPartners(ActiveBreach breach, Block b, boolean clearBlock) {
        recordBreachedBlockWithPartners(breach, b, clearBlock, false);
    }

    private final Set<Block> raidClearedBlocks = new java.util.LinkedHashSet<>();

    /**
     * Removes a block during a raid explosion. No block event fires for it, so
     * Orebfuscator would keep showing fake ores on the opened wall; everything
     * cleared in this tick is handed to it once, on the next tick.
     */
    private void clearRaidBlock(Block block) {
        block.setType(Material.AIR, false);
        if (!isEnabled()) return;
        if (raidClearedBlocks.isEmpty()) {
            getServer().getScheduler().runTask(this, this::revealRaidWalls);
        }
        raidClearedBlocks.add(block);
    }

    private void revealRaidWalls() {
        Map<World, List<Block>> byWorld = new HashMap<>();
        for (Block block : raidClearedBlocks) {
            byWorld.computeIfAbsent(block.getWorld(), w -> new ArrayList<>()).add(block);
        }
        raidClearedBlocks.clear();
        for (List<Block> blocks : byWorld.values()) {
            try {
                OrebfuscatorBridge.reveal(getServer().getServicesManager(), blocks);
            } catch (ReflectiveOperationException | RuntimeException e) {
                getLogger().log(java.util.logging.Level.WARNING, "Could not refresh raid walls through Orebfuscator", e);
            }
        }
    }

    private void recordBreachedBlockWithPartners(ActiveBreach breach, Block b, boolean clearBlock, boolean includeContainers) {
        if (breach == null || b == null) return;
        Material type = b.getType();
        if (type.isAir() || type == Material.CAVE_AIR || type == Material.VOID_AIR) return;
        if (getPlacedCoreAt(b.getLocation()) != null || PrivateRules.isIndestructibleCoreMaterial(type.name())) return;
        if (!includeContainers && isProtectedContainerOrCoreMaterial(type)) return;

        org.bukkit.block.data.BlockData data = b.getBlockData().clone();
        String key = blockKey(b.getLocation());
        if (breach.raiderPlacedBlocks.containsKey(key) && !breach.restoredBlocksByKey.containsKey(key)) {
            breach.raiderPlacedBlocks.remove(key);
            breach.raiderPlacedBy.remove(key);
            if (clearBlock) {
                org.bukkit.block.BlockState cs = b.getState(false);
                if (cs instanceof org.bukkit.block.Chest cState) {
                    cState.getBlockInventory().clear();
                } else if (cs instanceof InventoryHolder holder) {
                    holder.getInventory().clear();
                }
                clearRaidBlock(b);
            }
            return;
        }
        SignSnapshot signSnap = (b.getState(false) instanceof org.bukkit.block.Sign sign) ? SignSnapshot.from(sign) : null;
        if (!breach.recordIfAbsent(key, new BreachedBlock(b.getLocation().clone(), data, signSnap))) {
            return;
        }

        String matName = type.name();
        // Capture 2-block vertical partner (Doors & tall plants only — never stairs/trapdoors)
        if ((data instanceof Door || BreachRestoreRules.isTwoBlockTall(matName)) && data instanceof Bisected bisected) {
            BlockFace partnerFace = bisected.getHalf() == Bisected.Half.TOP ? BlockFace.DOWN : BlockFace.UP;
            Block partner = b.getRelative(partnerFace);
            if (partner.getType() == type) {
                recordBreachedBlockWithPartners(breach, partner, true, false);
            }
        }
        // Capture 2-block horizontal Bed partner (HEAD <-> FOOT)
        if (data instanceof Bed bed) {
            BlockFace partnerFace = bed.getPart() == Bed.Part.HEAD
                ? bed.getFacing().getOppositeFace()
                : bed.getFacing();
            Block partner = b.getRelative(partnerFace);
            if (partner.getType() == type) {
                recordBreachedBlockWithPartners(breach, partner, true, false);
            }
        }
        // Capture supported blocks standing on top (doors, beds, torches, carpets, rails, etc.)
        Block above = b.getRelative(BlockFace.UP);
        Material aboveType = above.getType();
        if (!aboveType.isAir()
            && !isProtectedContainerOrCoreMaterial(aboveType)
            && BreachRestoreRules.isSupportedAboveCandidate(aboveType.name(), aboveType.isSolid())) {
            recordBreachedBlockWithPartners(breach, above, true, false);
        }
        // Capture horizontally wall-attached blocks (wall torches, ladders, wall signs, levers, buttons)
        for (BlockFace face : new BlockFace[] { BlockFace.NORTH, BlockFace.SOUTH, BlockFace.EAST, BlockFace.WEST }) {
            Block neighbor = b.getRelative(face);
            Material nType = neighbor.getType();
            if (nType.isAir() || isProtectedContainerOrCoreMaterial(nType)) continue;
            if (!BreachRestoreRules.isWallAttachable(nType.name())) continue;
            org.bukkit.block.data.BlockData nData = neighbor.getBlockData();
            if (nData instanceof Directional dir && dir.getFacing() != face) {
                continue;
            }
            recordBreachedBlockWithPartners(breach, neighbor, true, false);
        }

        if (clearBlock) {
            clearRaidBlock(b);
        }
    }

    private void explodeRaidContainer(ActiveBreach breach, Block b) {
        if (breach == null || b == null) return;
        Material type = b.getType();
        if (type.isAir() || type == Material.CAVE_AIR || type == Material.VOID_AIR) return;
        if (getPlacedCoreAt(b.getLocation()) != null || PrivateRules.isIndestructibleCoreMaterial(type.name())) return;

        String key = blockKey(b.getLocation());
        boolean isRaiderOwned = breach.raiderPlacedBlocks.containsKey(key) && !breach.restoredBlocksByKey.containsKey(key);

        List<ItemStack> drops = new ArrayList<>();
        org.bukkit.block.BlockState state = b.getState(false);
        if (state instanceof org.bukkit.block.Chest chestState) {
            Inventory inv = chestState.getBlockInventory();
            for (ItemStack item : inv.getContents()) {
                if (item != null && !item.getType().isAir() && item.getAmount() > 0) {
                    drops.add(item.clone());
                }
            }
            inv.clear();
        } else if (state instanceof InventoryHolder holder) {
            Inventory inv = holder.getInventory();
            for (ItemStack item : inv.getContents()) {
                if (item != null && !item.getType().isAir() && item.getAmount() > 0) {
                    drops.add(item.clone());
                }
            }
            inv.clear();
        } else if (state instanceof org.bukkit.block.Jukebox jukebox) {
            ItemStack rec = jukebox.getRecord();
            if (rec != null && !rec.getType().isAir() && rec.getAmount() > 0) {
                drops.add(rec.clone());
            }
            jukebox.setRecord(null);
            jukebox.update(true, false);
        }

        if (isRaiderOwned) {
            breach.raiderPlacedBlocks.remove(key);
            breach.raiderPlacedBy.remove(key);
            clearRaidBlock(b);
        } else {
            breach.explodedContainerLocations.put(key, b.getLocation().clone());
            recordBreachedBlockWithPartners(breach, b, true, true);
        }

        World w = b.getWorld();
        Location dropLoc = b.getLocation().clone().add(0.5, 0.5, 0.5);
        for (ItemStack stack : drops) {
            org.bukkit.entity.Item dropped = w.dropItemNaturally(dropLoc, stack);
            if (!isRaiderOwned && dropped != null) {
                dropped.setUnlimitedLifetime(true);
                breach.trackedDrops.add(new TrackedRaidDrop(key, dropped.getUniqueId(), dropLoc.clone()));
            }
        }
    }

    private boolean isTrackedRaidDrop(UUID entityUuid) {
        if (entityUuid == null || activeBreaches.isEmpty()) return false;
        for (ActiveBreach breach : activeBreaches.values()) {
            for (TrackedRaidDrop td : breach.trackedDrops) {
                if (td != null && entityUuid.equals(td.entityUuid)) {
                    return true;
                }
            }
        }
        return false;
    }

    @EventHandler(priority = EventPriority.NORMAL, ignoreCancelled = true)
    public void onTrackedRaidDropMerge(org.bukkit.event.entity.ItemMergeEvent event) {
        if (isTrackedRaidDrop(event.getEntity().getUniqueId()) || isTrackedRaidDrop(event.getTarget().getUniqueId())) {
            event.setCancelled(true);
        }
    }

    @EventHandler(priority = EventPriority.NORMAL, ignoreCancelled = true)
    public void onTrackedRaidDropDamage(EntityDamageEvent event) {
        if (event.getEntity() instanceof org.bukkit.entity.Item item && isTrackedRaidDrop(item.getUniqueId())) {
            event.setCancelled(true);
        }
    }

    @EventHandler(priority = EventPriority.MONITOR, ignoreCancelled = true)
    public void onRaidPlayerDropItem(PlayerDropItemEvent event) {
        org.bukkit.entity.Item drop = event.getItemDrop();
        Location loc = drop.getLocation();
        PlacedPrivateBlock pb = getProtectingBlock(loc);
        if (pb == null) return;
        ActiveBreach breach = activeBreaches.get(pb.id);
        if (breach == null || breach.explodedContainerLocations.isEmpty()) return;

        String bestKey = null;
        double bestDistSq = Double.MAX_VALUE;
        String fallbackKey = null;
        double fallbackDistSq = Double.MAX_VALUE;
        for (var entry : breach.explodedContainerLocations.entrySet()) {
            Location cLoc = entry.getValue();
            if (cLoc == null || cLoc.getWorld() == null || !cLoc.getWorld().equals(loc.getWorld())) continue;
            double dSq = cLoc.distanceSquared(loc);
            if (dSq < fallbackDistSq) {
                fallbackDistSq = dSq;
                fallbackKey = entry.getKey();
            }
            if (dSq <= 256.0 && dSq < bestDistSq) {
                bestDistSq = dSq;
                bestKey = entry.getKey();
            }
        }
        String targetKey = bestKey != null ? bestKey : fallbackKey;
        if (targetKey == null) return;
        drop.setUnlimitedLifetime(true);
        breach.trackedDrops.add(new TrackedRaidDrop(targetKey, drop.getUniqueId(), loc.clone()));
    }

    private void detonateBreachCharge(PrimedCharge pc) {
        Location center = pc.location;
        World world = center.getWorld();
        if (world == null) return;

        world.spawnParticle(Particle.EXPLOSION_EMITTER, center, 1);
        world.playSound(center, Sound.ENTITY_GENERIC_EXPLODE, 2.0f, 0.8f);

        long expiresAt = System.currentTimeMillis() + RaidRules.BREACH_DURATION_SECONDS * 1000L;
        ActiveBreach existing = activeBreaches.get(pc.zoneId);
        ActiveBreach breach;
        if (existing != null) {
            existing.expiresAtMs = Math.max(existing.expiresAtMs, expiresAt);
            breach = existing;
        } else {
            breach = new ActiveBreach(pc.zoneId, expiresAt);
            activeBreaches.put(pc.zoneId, breach);
        }

        int radius = RaidRules.BREACH_RADIUS;
        int cx = center.getBlockX();
        int cy = center.getBlockY();
        int cz = center.getBlockZ();

        for (int dx = -radius; dx <= radius; dx++) {
            for (int dy = -radius; dy <= radius; dy++) {
                for (int dz = -radius; dz <= radius; dz++) {
                    if (dx * dx + dy * dy + dz * dz > radius * radius) continue;
                    Block b = world.getBlockAt(cx + dx, cy + dy, cz + dz);
                    if (PrivateRules.isRaidLootContainer(b.getType().name())) {
                        explodeRaidContainer(breach, b);
                    } else {
                        recordBreachedBlockWithPartners(breach, b, true);
                    }
                }
            }
        }

        Player planter = getServer().getPlayer(pc.planterUuid);
        if (planter != null && planter.isOnline()) {
            planter.sendMessage(languages.tr(planter,
                "§a§l[Рейд] Прорыв выполнен! У вас есть 5 минут, чтобы залутать сундуки до автовосстановления!",
                "§a§l[Raid] Zone breached! You have 5 minutes to raid containers before auto-reconstruction!"));
            planter.playSound(planter.getLocation(), Sound.ENTITY_ENDER_DRAGON_GROWL, 1.0f, 1.2f);
        }

        PlacedPrivateBlock pb = getPlacedBlockById(pc.zoneId);
        if (pb != null) {
            reportTerritoryAlertAsync(pb.ownerUuid, "breach", "Base Breached!",
                String.format(Locale.ROOT, "Your base at (%d, %d, %d) was breached by %s! Containers are vulnerable for 5 minutes!", pb.x, pb.y, pb.z, pc.planterName),
                pb.blockIndex, pb.world, pb.x, pb.y, pb.z, pc.planterName);
            Player owner = getServer().getPlayer(pb.ownerUuid);
            if (owner != null && owner.isOnline()) {
                owner.sendMessage(languages.isEnglish(owner)
                    ? String.format(Locale.ROOT, "§4§l[RAID ALERT] §cYour base was breached by %s! Containers are vulnerable for 5 minutes!", pc.planterName)
                    : String.format(Locale.ROOT, "§4§l[ТРЕВОГА РЕЙДА] §cВаш приват прорвал игрок %s! Сундуки уязвимы 5 минут!", pc.planterName));
                owner.playSound(owner.getLocation(), Sound.ENTITY_WITHER_SPAWN, 1.0f, 1.0f);
            }
            for (UUID memberUuid : pb.members) {
                reportTerritoryAlertAsync(memberUuid, "breach", "Team Base Breached!",
                    String.format(Locale.ROOT, "Your team base at (%d, %d, %d) was breached by %s! Containers are vulnerable for 5 minutes!", pb.x, pb.y, pb.z, pc.planterName),
                    pb.blockIndex, pb.world, pb.x, pb.y, pb.z, pc.planterName);
                Player member = getServer().getPlayer(memberUuid);
                if (member != null && member.isOnline()) {
                    member.sendMessage(languages.isEnglish(member)
                        ? String.format(Locale.ROOT, "§4§l[RAID ALERT] §cYour team base was breached by %s! Containers are vulnerable for 5 minutes!", pc.planterName)
                        : String.format(Locale.ROOT, "§4§l[ТРЕВОГА РЕЙДА] §cПриват команды прорвал игрок %s! Сундуки уязвимы 5 минут!", pc.planterName));
                }
            }
        }
        updateRaidBossBar(breach, System.currentTimeMillis());
    }

    void refreshRaidBossBarsForPlayerNextTick(Player player) {
        if (player == null || activeBreaches.isEmpty()) return;
        getServer().getScheduler().runTask(this, () -> {
            if (!player.isOnline() || activeBreaches.isEmpty()) return;
            long now = System.currentTimeMillis();
            for (ActiveBreach breach : activeBreaches.values()) {
                if (now < breach.expiresAtMs) {
                    updateRaidBossBar(breach, now);
                }
            }
        });
    }

    private void updateRaidBossBar(ActiveBreach breach, long now) {
        if (breach == null) return;
        long leftSeconds = Math.max(0L, (breach.expiresAtMs - now + 999L) / 1000L);
        float progress = Math.max(0.0f, Math.min(1.0f, (float) leftSeconds / (float) RaidRules.BREACH_DURATION_SECONDS));
        PlacedPrivateBlock pb = getPlacedBlockById(breach.coreKey);
        String ownerName = pb != null ? pb.ownerName : "Base";
        String duration = ExpeditionRules.formatDuration(leftSeconds);
        breach.raidBossBar.progress(progress);
        breach.raidBossBar.name(Component.text("§c§l⚔ РЕЙД ПРИВАТА §f" + ownerName + " §7• §e" + duration));
        breach.raidBossBarEn.progress(progress);
        breach.raidBossBarEn.name(Component.text("§c§l⚔ BASE RAID §f" + ownerName + " §7• §e" + duration));

        Set<UUID> eligible = new HashSet<>();
        if (pb != null) {
            for (Player p : getServer().getOnlinePlayers()) {
                boolean nearZone = false;
                if (p.getWorld().getName().equals(pb.world)) {
                    int px = p.getLocation().getBlockX();
                    int pz = p.getLocation().getBlockZ();
                    if (PrivateRules.isInside(px, pz, pb.x, pb.z, pb.effectiveRadius() + 24)) {
                        nearZone = true;
                    } else if (pb.clusterCoreCount > 1 && pb.clusterPrimary != null) {
                        for (PlacedPrivateBlock core : placedPrivateBlocks.values()) {
                            if (core.clusterPrimary == pb.clusterPrimary && core.world.equals(pb.world)
                                && PrivateRules.isInside(px, pz, core.x, core.z, core.radius + 24)) {
                                nearZone = true;
                                break;
                            }
                        }
                    }
                }
                if (canAccessZone(p.getUniqueId(), pb) || nearZone) {
                    UUID pid = p.getUniqueId();
                    eligible.add(pid);
                    boolean wantsEn = languages.isEnglish(p);
                    boolean wasShowing = breach.bossBarViewers.contains(pid);
                    Boolean prevEn = breach.bossBarViewerEn.get(pid);
                    if (!wasShowing || prevEn == null || prevEn != wantsEn) {
                        if (wasShowing && prevEn != null) {
                            p.hideBossBar(prevEn ? breach.raidBossBarEn : breach.raidBossBar);
                        }
                        p.showBossBar(wantsEn ? breach.raidBossBarEn : breach.raidBossBar);
                        breach.bossBarViewerEn.put(pid, wantsEn);
                        breach.bossBarViewers.add(pid);
                    }
                }
            }
        }
        var viewerIt = breach.bossBarViewers.iterator();
        while (viewerIt.hasNext()) {
            UUID u = viewerIt.next();
            if (!eligible.contains(u)) {
                viewerIt.remove();
                Boolean wasEn = breach.bossBarViewerEn.remove(u);
                Player p = getServer().getPlayer(u);
                if (p != null && p.isOnline()) {
                    p.hideBossBar(Boolean.TRUE.equals(wasEn) ? breach.raidBossBarEn : breach.raidBossBar);
                }
            }
        }
    }

    private void hideRaidBossBar(ActiveBreach breach) {
        if (breach == null) return;
        for (UUID u : breach.bossBarViewers) {
            Player p = getServer().getPlayer(u);
            if (p != null && p.isOnline()) {
                Boolean wasEn = breach.bossBarViewerEn.get(u);
                p.hideBossBar(Boolean.TRUE.equals(wasEn) ? breach.raidBossBarEn : breach.raidBossBar);
            }
        }
        breach.bossBarViewers.clear();
        breach.bossBarViewerEn.clear();
    }

    private static boolean isSuffocatingLocation(Location loc) {
        if (loc == null || loc.getWorld() == null) return false;
        Block feet = loc.getBlock();
        Block head = loc.clone().add(0, 1, 0).getBlock();
        return feet.getType().isSolid() || head.getType().isSolid();
    }

    private static boolean isSafeFloorMaterial(Material mat) {
        if (mat == null || !mat.isSolid()) return false;
        return switch (mat) {
            case LAVA, FIRE, SOUL_FIRE, CAMPFIRE, SOUL_CAMPFIRE, MAGMA_BLOCK, CACTUS, SWEET_BERRY_BUSH, POWDER_SNOW -> false;
            default -> true;
        };
    }

    private static Location findSafeStandingLocation(World world, int x, int preferredY, int z, float yaw, float pitch) {
        int minY = Math.max(world.getMinHeight() + 1, preferredY);
        int maxY = world.getMaxHeight() - 2;
        for (int y = minY; y <= maxY; y++) {
            Block floor = world.getBlockAt(x, y - 1, z);
            Block feet = world.getBlockAt(x, y, z);
            Block head = world.getBlockAt(x, y + 1, z);
            if (isSafeFloorMaterial(floor.getType())
                && !feet.getType().isSolid() && !feet.isLiquid()
                && !head.getType().isSolid() && !head.isLiquid()) {
                return new Location(world, x + 0.5, y, z + 0.5, yaw, pitch);
            }
        }
        int topY = Math.max(world.getMinHeight() + 1, world.getHighestBlockYAt(x, z) + 1);
        return new Location(world, x + 0.5, topY, z + 0.5, yaw, pitch);
    }

    private void reconstructBreachedZone(ActiveBreach breach) {
        reconstructBreachedZone(breach, false);
    }

    private void reconstructBreachedZone(ActiveBreach breach, boolean shutdown) {
        if (breach == null) return;
        hideRaidBossBar(breach);

        World world = null;
        Location center = null;

        // Pass 0a: remove any un-ignited Raid TNT placed inside this zone
        var tntIt = activeRaidTntBlocks.entrySet().iterator();
        while (tntIt.hasNext()) {
            var entry = tntIt.next();
            if (breach.coreKey.equals(entry.getValue())) {
                tntIt.remove();
                String[] parts = entry.getKey().split(":");
                if (parts.length == 4) {
                    World tw = getServer().getWorld(parts[0]);
                    if (tw != null) {
                        try {
                            int tx = Integer.parseInt(parts[1]);
                            int ty = Integer.parseInt(parts[2]);
                            int tz = Integer.parseInt(parts[3]);
                            Block tb = tw.getBlockAt(tx, ty, tz);
                            if (tb.getType() == Material.TNT) {
                                tb.setType(Material.AIR, false);
                            }
                        } catch (NumberFormatException ignored) {}
                    }
                }
            }
        }

        // Pass 0b: remove all temporary blocks/liquids placed or formed during the raid
        for (Location rLoc : breach.raiderPlacedBlocks.values()) {
            if (rLoc == null || rLoc.getWorld() == null) continue;
            if (world == null) world = rLoc.getWorld();
            if (center == null) center = rLoc;
            Block rb = rLoc.getBlock();
            if (PrivateRules.isIndestructibleCoreMaterial(rb.getType().name()) || getPlacedCoreAt(rLoc) != null) {
                continue;
            }
            org.bukkit.block.BlockState rs = rb.getState(false);
            if (rs instanceof org.bukkit.block.Chest cState) {
                cState.getBlockInventory().clear();
            } else if (rs instanceof InventoryHolder holder) {
                holder.getInventory().clear();
            }
            rb.setType(Material.AIR, false);
        }
        breach.raiderPlacedBlocks.clear();
        breach.raiderPlacedBy.clear();

        // Pass 1 & 2: two-pass reconstruction of original blocks
        if (!breach.restoredBlocksByKey.isEmpty()) {
            List<BreachedBlock> sorted = new ArrayList<>(breach.restoredBlocksByKey.values());
            sorted.sort((a, b) -> {
                int pa = BreachRestoreRules.restorePassPriority(
                    a.blockData.getMaterial().name(),
                    a.blockData.getMaterial().isSolid()
                );
                int pb = BreachRestoreRules.restorePassPriority(
                    b.blockData.getMaterial().name(),
                    b.blockData.getMaterial().isSolid()
                );
                if (pa != pb) return Integer.compare(pa, pb);
                int cmpY = Integer.compare(a.location.getBlockY(), b.location.getBlockY());
                if (cmpY != 0) return cmpY;
                if (a.blockData instanceof Bed ba && b.blockData instanceof Bed bb) {
                    int oa = ba.getPart() == Bed.Part.FOOT ? 0 : 1;
                    int ob = bb.getPart() == Bed.Part.FOOT ? 0 : 1;
                    if (oa != ob) return Integer.compare(oa, ob);
                }
                return 0;
            });

            for (BreachedBlock bb : sorted) {
                if (bb.location == null || bb.location.getWorld() == null) continue;
                world = bb.location.getWorld();
                if (center == null) center = bb.location;

                Block current = bb.location.getBlock();
                if (PrivateRules.isIndestructibleCoreMaterial(current.getType().name()) || getPlacedCoreAt(bb.location) != null) {
                    continue;
                }

                current.setBlockData(bb.blockData, false);
                if (bb.signSnapshot != null && current.getState() instanceof org.bukkit.block.Sign restoredSign) {
                    bb.signSnapshot.applyTo(restoredSign);
                    restoredSign.update(true, false);
                }
                if (!shutdown) {
                    world.spawnParticle(Particle.BLOCK, bb.location.clone().add(0.5, 0.5, 0.5), 3, bb.blockData);
                }
            }
        }

        // Pass 2b: return any uncollected container drops back into their restored containers
        if (!breach.trackedDrops.isEmpty()) {
            for (TrackedRaidDrop td : breach.trackedDrops) {
                if (td == null || td.entityUuid == null || td.containerKey == null) continue;
                if (!shutdown && td.dropLocation != null && td.dropLocation.getWorld() != null) {
                    Chunk ch = td.dropLocation.getChunk();
                    if (!ch.isLoaded()) {
                        ch.load();
                    }
                }
                Entity ent = getServer().getEntity(td.entityUuid);
                if (!(ent instanceof org.bukkit.entity.Item dropItem) || !dropItem.isValid() || dropItem.isDead()) {
                    continue;
                }
                ItemStack remaining = dropItem.getItemStack();
                if (remaining == null || remaining.getType().isAir() || remaining.getAmount() <= 0) {
                    dropItem.remove();
                    continue;
                }
                String[] parts = td.containerKey.split(":");
                if (parts.length != 4) continue;
                World cw = getServer().getWorld(parts[0]);
                if (cw == null) continue;
                try {
                    int cx = Integer.parseInt(parts[1]);
                    int cy = Integer.parseInt(parts[2]);
                    int cz = Integer.parseInt(parts[3]);
                    Block cb = cw.getBlockAt(cx, cy, cz);
                    if (world == null) world = cw;
                    if (center == null) center = cb.getLocation();
                    org.bukkit.block.BlockState st = cb.getState(false);
                    if (st instanceof org.bukkit.block.Chest chestState) {
                        var leftover = chestState.getBlockInventory().addItem(remaining.clone());
                        if (leftover.isEmpty()) {
                            dropItem.remove();
                        } else {
                            dropItem.setItemStack(leftover.values().iterator().next());
                        }
                    } else if (st instanceof InventoryHolder holder) {
                        var leftover = holder.getInventory().addItem(remaining.clone());
                        if (leftover.isEmpty()) {
                            dropItem.remove();
                        } else {
                            dropItem.setItemStack(leftover.values().iterator().next());
                        }
                    } else if (st instanceof org.bukkit.block.Jukebox jukebox) {
                        ItemStack existingRec = jukebox.getRecord();
                        if (existingRec == null || existingRec.getType().isAir()) {
                            jukebox.setRecord(remaining.clone());
                            jukebox.update(true, false);
                            dropItem.remove();
                        }
                    }
                } catch (NumberFormatException ignored) {}
            }
            breach.trackedDrops.clear();
        }
        breach.explodedContainerLocations.clear();

        // Pass 3: evacuate raiders outside perimeter and lift any suffocating zone members
        PlacedPrivateBlock pb = getPlacedBlockById(breach.coreKey);
        if (!shutdown) {
            World targetWorld = (pb != null) ? getServer().getWorld(pb.world) : world;
            if (pb != null && targetWorld != null) {
                for (Player p : targetWorld.getPlayers()) {
                    if (!p.isOnline() || p.isDead()) continue;
                    Location ploc = p.getLocation();
                    if (!isInsideAnyClusterCore(ploc.getBlockX(), ploc.getBlockZ(), pb)) {
                        continue;
                    }
                    if (!canAccessZone(p.getUniqueId(), pb)) {
                        int[] outXZ = PrivateRules.nearestOutsidePoint(ploc.getBlockX(), ploc.getBlockZ(), pb.x, pb.z, pb.effectiveRadius(), 2);
                        Location safeOut = findSafeStandingLocation(targetWorld, outXZ[0], ploc.getBlockY(), outXZ[1], ploc.getYaw(), ploc.getPitch());
                        p.teleport(safeOut);
                        p.playSound(safeOut, Sound.ENTITY_ENDERMAN_TELEPORT, 0.8f, 1.1f);
                        p.sendMessage(languages.tr(p,
                            "§e[Рейд] Время рейда вышло — приват восстановлен, вы перенесены за его пределы.",
                            "§e[Raid] Raid expired — base reconstructed and you were moved outside the perimeter."));
                    } else if (isSuffocatingLocation(ploc)) {
                        Location safeUp = findSafeStandingLocation(targetWorld, ploc.getBlockX(), ploc.getBlockY(), ploc.getBlockZ(), ploc.getYaw(), ploc.getPitch());
                        p.teleport(safeUp);
                        p.sendMessage(languages.tr(p,
                            "§e[Рейд] Приват восстановлен — вы подняты из восстановленных блоков.",
                            "§e[Raid] Base reconstructed — you were moved to safe ground."));
                    }
                }
            }

            if (world != null && center != null) {
                world.playSound(center, Sound.BLOCK_BEACON_ACTIVATE, 2.0f, 1.0f);
            } else if (pb != null && targetWorld != null) {
                targetWorld.playSound(new Location(targetWorld, pb.x + 0.5, pb.y + 0.5, pb.z + 0.5), Sound.BLOCK_BEACON_ACTIVATE, 2.0f, 1.0f);
            }
            if (pb != null) {
                Player owner = getServer().getPlayer(pb.ownerUuid);
                if (owner != null && owner.isOnline()) {
                    owner.sendMessage(languages.tr(owner,
                        "§a§l[Рейд] Рейд завершён — все разрушенные блоки привата полностью восстановлены!",
                        "§a§l[Raid] Base breach expired. All blocks have been 100% auto-reconstructed!"));
                }
                for (UUID memberUuid : pb.members) {
                    Player member = getServer().getPlayer(memberUuid);
                    if (member != null && member.isOnline()) {
                        member.sendMessage(languages.tr(member,
                            "§a§l[Рейд] Рейд завершён — все разрушенные блоки привата полностью восстановлены!",
                            "§a§l[Raid] Base breach expired. All blocks have been 100% auto-reconstructed!"));
                    }
                }
            }
        }
    }

    private void openCoreGui(Player player, PlacedPrivateBlock clickedCore) {
        PlacedPrivateBlock core = clickedCore.clusterPrimary != null ? clickedCore.clusterPrimary : clickedCore;
        int chunks = PrivateRules.radiusToChunks(core.radius);
        boolean en = Languages.isEnglish(languages.getPlayerLang(player));
        String title = en
            ? "Core #" + core.blockIndex + " (" + core.clusterCoreCount + "/3 cores, " + chunks + "x" + chunks + " chunks)"
            : "Ядро #" + core.blockIndex + " (" + core.clusterCoreCount + "/3 ядра, " + chunks + "×" + chunks + " чанков)";
        org.bukkit.inventory.Inventory inv = org.bukkit.Bukkit.createInventory(null, 27, Component.text(title));
        activeCoreGuis.put(player.getUniqueId(), core);
        activeGuiClickedCores.put(player.getUniqueId(), clickedCore);
        updateCoreGuiItems(player, inv, core);
        player.openInventory(inv);
    }

    private void updateCoreGuiItems(Player player, org.bukkit.inventory.Inventory inv, PlacedPrivateBlock core) {
        boolean en = player != null && Languages.isEnglish(languages.getPlayerLang(player));
        int size = PrivateRules.radiusToSize(core.radius);
        int chunks = PrivateRules.radiusToChunks(core.radius);
        int cores = core.clusterCoreCount;
        boolean inMap = FuelRules.isInsideRenderedMap(core.world, core.x, core.z);
        int r1 = FuelRules.fuelRadius(cores, 1, inMap), c1 = PrivateRules.radiusToChunks(r1), s1 = PrivateRules.radiusToSize(r1);
        int r2 = FuelRules.fuelRadius(cores, 2, inMap), c2 = PrivateRules.radiusToChunks(r2), s2 = PrivateRules.radiusToSize(r2);
        int r3 = FuelRules.fuelRadius(cores, 3, inMap), c3 = PrivateRules.radiusToChunks(r3), s3 = PrivateRules.radiusToSize(r3);
        int r4 = FuelRules.fuelRadius(cores, 4, inMap), c4 = PrivateRules.radiusToChunks(r4), s4 = PrivateRules.radiusToSize(r4);
        ItemStack info = new ItemStack(Material.LODESTONE);
        ItemMeta im = info.getItemMeta();
        im.displayName(Component.text(en ? "§6§lProtection Core Info" : "§6§lИнформация о ядре привата"));
        im.lore(en ? List.of(
            Component.text("§7Owner: §f" + core.ownerName + " §7| Cores: §e" + cores + "/3 (Shared Fuel)"),
            Component.text(String.format(Locale.ROOT, "§7Active Size: §e%dx%d blocks §7(%dx%d chunks, Full Height)", size, size, chunks, chunks)),
            Component.text("§7Active Tier: §bTier " + core.fuelTier),
            Component.text("§7Total Fuel: " + (core.fuelSeconds > 0 ? "§a" + ExpeditionRules.formatDuration(core.fuelSeconds) : "§c00:00 (Inactive)")),
            Component.text("§7Fuel Queue:"),
            Component.text("  §d• Tier 4: §f" + ExpeditionRules.formatDuration(core.tier4Seconds) + (core.tier4Seconds > 0 ? " §a[ACTIVE]" : "")),
            Component.text("  §c• Tier 3: §f" + ExpeditionRules.formatDuration(core.tier3Seconds) + (core.tier4Seconds == 0 && core.tier3Seconds > 0 ? " §a[ACTIVE]" : "")),
            Component.text("  §b• Tier 2: §f" + ExpeditionRules.formatDuration(core.tier2Seconds) + (core.tier4Seconds == 0 && core.tier3Seconds == 0 && core.tier2Seconds > 0 ? " §a[ACTIVE]" : "")),
            Component.text("  §6• Tier 1: §f" + ExpeditionRules.formatDuration(core.tier1Seconds) + (core.tier4Seconds == 0 && core.tier3Seconds == 0 && core.tier2Seconds == 0 && core.tier1Seconds > 0 ? " §a[ACTIVE]" : "")),
            Component.text("§7Trusted Members: §f" + (core.members.isEmpty() ? "None" : core.members.size() + " players"))
        ) : List.of(
            Component.text("§7Владелец: §f" + core.ownerName + " §7| Ядра: §e" + cores + "/3 (общее топливо)"),
            Component.text(String.format(Locale.ROOT, "§7Размер зоны: §e%d×%d блоков §7(%d×%d чанков, вся высота)", size, size, chunks, chunks)),
            Component.text("§7Активный уровень: §b" + core.fuelTier + " ур."),
            Component.text("§7Всего топлива: " + (core.fuelSeconds > 0 ? "§a" + ExpeditionRules.formatDuration(core.fuelSeconds) : "§c00:00 (неактивно)")),
            Component.text("§7Очередь топлива:"),
            Component.text("  §d• 4 ур.: §f" + ExpeditionRules.formatDuration(core.tier4Seconds) + (core.tier4Seconds > 0 ? " §a[АКТИВНО]" : "")),
            Component.text("  §c• 3 ур.: §f" + ExpeditionRules.formatDuration(core.tier3Seconds) + (core.tier4Seconds == 0 && core.tier3Seconds > 0 ? " §a[АКТИВНО]" : "")),
            Component.text("  §b• 2 ур.: §f" + ExpeditionRules.formatDuration(core.tier2Seconds) + (core.tier4Seconds == 0 && core.tier3Seconds == 0 && core.tier2Seconds > 0 ? " §a[АКТИВНО]" : "")),
            Component.text("  §6• 1 ур.: §f" + ExpeditionRules.formatDuration(core.tier1Seconds) + (core.tier4Seconds == 0 && core.tier3Seconds == 0 && core.tier2Seconds == 0 && core.tier1Seconds > 0 ? " §a[АКТИВНО]" : "")),
            Component.text("§7Участники: §f" + (core.members.isEmpty() ? "Нет" : core.members.size() + " игр."))
        ));
        info.setItemMeta(im);
        inv.setItem(4, info);

        // Tier 1: Ember Shard (Slot 10)
        ItemStack t1 = new ItemStack(Material.RAW_COPPER);
        ItemMeta t1m = t1.getItemMeta();
        t1m.displayName(Component.text(String.format(Locale.ROOT, en ? "§6§lTier 1: Ember Shard (%dx%d Chunks)" : "§6§l1 ур.: Угольный осколок (%d×%d чанк.)", c1, c1)));
        boolean t1Active = core.tier4Seconds == 0 && core.tier3Seconds == 0 && core.tier2Seconds == 0 && core.tier1Seconds > 0;
        t1m.lore(en ? List.of(
            Component.text("§7Queued Time: §f" + ExpeditionRules.formatDuration(core.tier1Seconds) + (t1Active ? " §a[ACTIVE]" : (core.tier1Seconds > 0 ? " §e[QUEUED]" : " §8[EMPTY]"))),
            Component.text("§7Stored Crystals: §e" + (core.tier1Seconds / FuelRules.fuelDuration(1)) + " §7(+" + (core.tier1Seconds % FuelRules.fuelDuration(1)) + "s leftover)"),
            Component.text(""),
            Component.text("§e[Click] §7Withdraw 1 Crystal (-" + FuelRules.fuelHours(1) + "h)"),
            Component.text("§e[Shift-Click] §7Withdraw All Crystals")
        ) : List.of(
            Component.text("§7В очереди: §f" + ExpeditionRules.formatDuration(core.tier1Seconds) + (t1Active ? " §a[АКТИВНО]" : (core.tier1Seconds > 0 ? " §e[В ОЧЕРЕДИ]" : " §8[ПУСТО]"))),
            Component.text("§7Кристаллов: §e" + (core.tier1Seconds / FuelRules.fuelDuration(1)) + " §7(+" + (core.tier1Seconds % FuelRules.fuelDuration(1)) + "с остаток)"),
            Component.text(""),
            Component.text("§e[ЛКМ] §7Забрать 1 кристалл (-" + FuelRules.fuelHours(1) + "ч)"),
            Component.text("§e[Shift-ЛКМ] §7Забрать все кристаллы")
        ));
        t1.setItemMeta(t1m);
        inv.setItem(10, t1);

        // Tier 2: Cobalt Crystal (Slot 11)
        ItemStack t2 = new ItemStack(Material.PRISMARINE_CRYSTALS);
        ItemMeta t2m = t2.getItemMeta();
        t2m.displayName(Component.text(String.format(Locale.ROOT, en ? "§b§lTier 2: Cobalt Crystal (%dx%d Chunks)" : "§b§l2 ур.: Кобальтовый кристалл (%d×%d чанк.)", c2, c2)));
        boolean t2Active = core.tier4Seconds == 0 && core.tier3Seconds == 0 && core.tier2Seconds > 0;
        t2m.lore(en ? List.of(
            Component.text("§7Queued Time: §f" + ExpeditionRules.formatDuration(core.tier2Seconds) + (t2Active ? " §a[ACTIVE]" : (core.tier2Seconds > 0 ? " §e[QUEUED]" : " §8[EMPTY]"))),
            Component.text("§7Stored Crystals: §e" + (core.tier2Seconds / FuelRules.fuelDuration(2)) + " §7(+" + (core.tier2Seconds % FuelRules.fuelDuration(2)) + "s leftover)"),
            Component.text(""),
            Component.text("§e[Click] §7Withdraw 1 Crystal (-" + FuelRules.fuelHours(2) + "h)"),
            Component.text("§e[Shift-Click] §7Withdraw All Crystals")
        ) : List.of(
            Component.text("§7В очереди: §f" + ExpeditionRules.formatDuration(core.tier2Seconds) + (t2Active ? " §a[АКТИВНО]" : (core.tier2Seconds > 0 ? " §e[В ОЧЕРЕДИ]" : " §8[ПУСТО]"))),
            Component.text("§7Кристаллов: §e" + (core.tier2Seconds / FuelRules.fuelDuration(2)) + " §7(+" + (core.tier2Seconds % FuelRules.fuelDuration(2)) + "с остаток)"),
            Component.text(""),
            Component.text("§e[ЛКМ] §7Забрать 1 кристалл (-" + FuelRules.fuelHours(2) + "ч)"),
            Component.text("§e[Shift-ЛКМ] §7Забрать все кристаллы")
        ));
        t2.setItemMeta(t2m);
        inv.setItem(11, t2);

        // Tier 3: Crimson Core (Slot 12)
        ItemStack t3 = new ItemStack(Material.REDSTONE);
        ItemMeta t3m = t3.getItemMeta();
        t3m.displayName(Component.text(String.format(Locale.ROOT, en ? "§c§lTier 3: Crimson Core (%dx%d Chunks)" : "§c§l3 ур.: Багровое ядро (%d×%d чанк.)", c3, c3)));
        boolean t3Active = core.tier4Seconds == 0 && core.tier3Seconds > 0;
        t3m.lore(en ? List.of(
            Component.text("§7Queued Time: §f" + ExpeditionRules.formatDuration(core.tier3Seconds) + (t3Active ? " §a[ACTIVE]" : (core.tier3Seconds > 0 ? " §e[QUEUED]" : " §8[EMPTY]"))),
            Component.text("§7Stored Crystals: §e" + (core.tier3Seconds / FuelRules.fuelDuration(3)) + " §7(+" + (core.tier3Seconds % FuelRules.fuelDuration(3)) + "s leftover)"),
            Component.text(""),
            Component.text("§e[Click] §7Withdraw 1 Crystal (-" + FuelRules.fuelHours(3) + "h)"),
            Component.text("§e[Shift-Click] §7Withdraw All Crystals")
        ) : List.of(
            Component.text("§7В очереди: §f" + ExpeditionRules.formatDuration(core.tier3Seconds) + (t3Active ? " §a[АКТИВНО]" : (core.tier3Seconds > 0 ? " §e[В ОЧЕРЕДИ]" : " §8[ПУСТО]"))),
            Component.text("§7Кристаллов: §e" + (core.tier3Seconds / FuelRules.fuelDuration(3)) + " §7(+" + (core.tier3Seconds % FuelRules.fuelDuration(3)) + "с остаток)"),
            Component.text(""),
            Component.text("§e[ЛКМ] §7Забрать 1 кристалл (-" + FuelRules.fuelHours(3) + "ч)"),
            Component.text("§e[Shift-ЛКМ] §7Забрать все кристаллы")
        ));
        t3.setItemMeta(t3m);
        inv.setItem(12, t3);

        // Tier 4: Astral Void Crystal (Slot 13)
        ItemStack t4 = new ItemStack(Material.ECHO_SHARD);
        ItemMeta t4m = t4.getItemMeta();
        t4m.displayName(Component.text(String.format(Locale.ROOT, en ? "§d§lTier 4: Astral Void Crystal (%dx%d Chunks)" : "§d§l4 ур.: Астральный кристалл (%d×%d чанк.)", c4, c4)));
        boolean t4Active = core.tier4Seconds > 0;
        t4m.lore(en ? List.of(
            Component.text("§7Queued Time: §f" + ExpeditionRules.formatDuration(core.tier4Seconds) + (t4Active ? " §a[ACTIVE]" : (core.tier4Seconds > 0 ? " §e[QUEUED]" : " §8[EMPTY]"))),
            Component.text("§7Stored Crystals: §e" + (core.tier4Seconds / FuelRules.fuelDuration(4)) + " §7(+" + (core.tier4Seconds % FuelRules.fuelDuration(4)) + "s leftover)"),
            Component.text(""),
            Component.text("§e[Click] §7Withdraw 1 Crystal (-" + FuelRules.fuelHours(4) + "h)"),
            Component.text("§e[Shift-Click] §7Withdraw All Crystals")
        ) : List.of(
            Component.text("§7В очереди: §f" + ExpeditionRules.formatDuration(core.tier4Seconds) + (t4Active ? " §a[АКТИВНО]" : (core.tier4Seconds > 0 ? " §e[В ОЧЕРЕДИ]" : " §8[ПУСТО]"))),
            Component.text("§7Кристаллов: §e" + (core.tier4Seconds / FuelRules.fuelDuration(4)) + " §7(+" + (core.tier4Seconds % FuelRules.fuelDuration(4)) + "с остаток)"),
            Component.text(""),
            Component.text("§e[ЛКМ] §7Забрать 1 кристалл (-" + FuelRules.fuelHours(4) + "ч)"),
            Component.text("§e[Shift-ЛКМ] §7Забрать все кристаллы")
        ));
        t4.setItemMeta(t4m);
        inv.setItem(13, t4);

        // Deposit Hopper (Slot 15)
        ItemStack fuelSlot = new ItemStack(Material.HOPPER);
        ItemMeta fm = fuelSlot.getItemMeta();
        fm.displayName(Component.text(en ? "§e§lDeposit Fuel Crystals" : "§e§lПополнить топливо"));
        fm.lore(en ? List.of(
            Component.text("§7• Click with a fuel crystal on your cursor"),
            Component.text("§7• Or click this hopper to use one from inventory"),
            Component.text("§7• Or shift-click any fuel crystal in your inventory"),
            Component.text(""),
            Component.text(String.format(Locale.ROOT, "§7Available Tiers (%d/3 cores):", cores)),
            Component.text(String.format(Locale.ROOT, "§6  - Ember Shard (T1): §7+" + FuelRules.fuelHours(1) + "h (%dx%d chunks / %dx%d)", c1, c1, s1, s1)),
            Component.text(String.format(Locale.ROOT, "§b  - Cobalt Crystal (T2): §7+" + FuelRules.fuelHours(2) + "h (%dx%d chunks / %dx%d)", c2, c2, s2, s2)),
            Component.text(String.format(Locale.ROOT, "§c  - Crimson Core (T3): §7+" + FuelRules.fuelHours(3) + "h (%dx%d chunks / %dx%d)", c3, c3, s3, s3)),
            Component.text(String.format(Locale.ROOT, "§d  - Astral Void Crystal (T4): §7+" + FuelRules.fuelHours(4) + "h (%dx%d chunks / %dx%d)", c4, c4, s4, s4))
        ) : List.of(
            Component.text("§7• Нажмите воронку с кристаллом на курсоре"),
            Component.text("§7• Или нажмите воронку, чтобы взять из инвентаря"),
            Component.text("§7• Или Shift-ЛКМ по кристаллу в инвентаре"),
            Component.text(""),
            Component.text(String.format(Locale.ROOT, "§7Радиусы по уровням (%d/3 ядра):", cores)),
            Component.text(String.format(Locale.ROOT, "§6  - Угольный осколок (1 ур.): §7+" + FuelRules.fuelHours(1) + "ч (%d×%d чанк. / %d×%d)", c1, c1, s1, s1)),
            Component.text(String.format(Locale.ROOT, "§b  - Кобальтовый кристалл (2 ур.): §7+" + FuelRules.fuelHours(2) + "ч (%d×%d чанк. / %d×%d)", c2, c2, s2, s2)),
            Component.text(String.format(Locale.ROOT, "§c  - Багровое ядро (3 ур.): §7+" + FuelRules.fuelHours(3) + "ч (%d×%d чанк. / %d×%d)", c3, c3, s3, s3)),
            Component.text(String.format(Locale.ROOT, "§d  - Астральный кристалл (4 ур.): §7+" + FuelRules.fuelHours(4) + "ч (%d×%d чанк. / %d×%d)", c4, c4, s4, s4))
        ));
        fuelSlot.setItemMeta(fm);
        inv.setItem(15, fuelSlot);

        ItemStack dismantle = new ItemStack(Material.BARRIER);
        ItemMeta dm = dismantle.getItemMeta();
        dm.displayName(Component.text(en ? "§c§lDismantle Core" : "§c§lСнять ядро привата"));
        dm.lore(en ? List.of(
            Component.text("§7Click to safely dismantle this core"),
            Component.text("§7and return it to your inventory.")
        ) : List.of(
            Component.text("§7Нажмите, чтобы безопасно снять ядро"),
            Component.text("§7и вернуть его в инвентарь.")
        ));
        dismantle.setItemMeta(dm);
        inv.setItem(22, dismantle);
    }

    private boolean isInsideAnyClusterCore(int x, int z, PlacedPrivateBlock zonePrimary) {
        if (zonePrimary == null) return false;
        PlacedPrivateBlock primary = zonePrimary.effectivePrimary();
        int effRadius = Math.max(8, primary.radius);
        for (PlacedPrivateBlock cand : placedPrivateBlocks.values()) {
            if (!cand.placed || !cand.world.equals(primary.world)) continue;
            if (cand.effectivePrimary() == primary && PrivateRules.isInside(x, z, cand.x, cand.z, effRadius)) {
                return true;
            }
        }
        return false;
    }

    private void applyFuelDeposit(Player player, PlacedPrivateBlock core, int fuelTier, org.bukkit.inventory.Inventory topInv) {
        PlacedPrivateBlock liveCore = core.effectivePrimary();
        long addedSeconds = FuelRules.fuelDuration(fuelTier);
        long before = liveCore.getTierSeconds(fuelTier);
        liveCore.addFuel(fuelTier, addedSeconds);
        long actualAdded = Math.max(0L, liveCore.getTierSeconds(fuelTier) - before);
        updateOwnedMetaFromBlock(liveCore);
        syncPrivateFuelDeltaAsync(liveCore, fuelTier, actualAdded);
        player.playSound(player.getLocation(), org.bukkit.Sound.BLOCK_BEACON_POWER_SELECT, 1.0f, 1.0f);
        int chunks = PrivateRules.radiusToChunks(liveCore.radius);
        player.sendMessage(String.format(Locale.ROOT,
            languages.tr(player,
                "§a[Приват] Добавлено топливо %d ур. (+%s)! Активный уровень: %d ур. (%d×%d чанков) | Всего осталось: %s",
                "§a[Private] Deposited Tier %d fuel (+%s)! Current active tier: Tier %d (%dx%d chunks) | Total remaining: %s"),
            fuelTier, ExpeditionRules.formatDuration(actualAdded), liveCore.fuelTier, chunks, chunks, ExpeditionRules.formatDuration(liveCore.fuelSeconds)));
        if (topInv != null) {
            updateCoreGuiItems(player, topInv, liveCore);
        }
    }

    @EventHandler(priority = EventPriority.NORMAL, ignoreCancelled = true)
    public void onPrivateBlockBreak(BlockBreakEvent event) {
        Player player = event.getPlayer();
        Block block = event.getBlock();
        if (!isAuthenticated(player)) {
            event.setCancelled(true);
            mining.resyncBlockForClient(player, block);
            return;
        }
        String worldName = block.getWorld().getName();

        if (worldName.equals("mine_world")) {
            int oreTier = FuelRules.oreTier(block.getType().name());
            if (oreTier > 0) {
                int pickaxeTier = mining.getProspectorPickaxeTier(player.getInventory().getItemInMainHand());
                if (!PickaxeRules.canMineTier(pickaxeTier, oreTier)) {
                    event.setCancelled(true);
                    mining.resyncBlockForClient(player, block);
                    boolean en = Languages.isEnglish(languages.getPlayerLang(player));
                    player.sendMessage(en
                        ? "§c[Mine] You need a " + PickaxeRules.pickaxeName(oreTier, true) + " to extract this fuel crystal!"
                        : "§c[Шахта] Для добычи этого кристалла нужна «" + PickaxeRules.pickaxeName(oreTier, false) + "»!");
                    player.playSound(player.getLocation(), org.bukkit.Sound.BLOCK_ANVIL_LAND, 0.5f, 0.5f);
                    return;
                }
                event.setCancelled(true);
                Material orig = block.getType();
                block.setType(Material.BEDROCK);
                block.getWorld().dropItemNaturally(block.getLocation().add(0.5, 0.5, 0.5), customItems.createFuelCrystalItem(oreTier, languages.getPlayerLang(player)));
                block.getWorld().playSound(block.getLocation(), org.bukkit.Sound.BLOCK_AMETHYST_CLUSTER_BREAK, 1.0f, 1.0f);
                long cooldownMs = switch (oreTier) {
                    case 1 -> 30_000L;
                    case 2 -> 60_000L;
                    case 3 -> 90_000L;
                    case 4 -> 120_000L;
                    default -> 30_000L;
                };
                regeneratingNodes.put(block.getLocation(), new RegeneratingOreNode(orig, System.currentTimeMillis() + cooldownMs));
                return;
            }
            if (block.getType() == Material.BEDROCK) {
                event.setCancelled(true);
                mining.resyncBlockForClient(player, block);
                return;
            }
            // Allow breaking to navigate the cavern, but drop no items and give no exp!
            event.setDropItems(false);
            event.setExpToDrop(0);
            return;
        }

        int heldProspectorTier = mining.getProspectorPickaxeTier(player.getInventory().getItemInMainHand());
        if (!PickaxeRules.canUseInWorld(heldProspectorTier, worldName)) {
            event.setCancelled(true);
            mining.resyncBlockForClient(player, block);
            player.sendActionBar(Component.text(languages.tr(player,
                "§c[Шахта] Кирки старателя работают только в измерении шахты (/mine)!",
                "§c[Mine] Prospector pickaxes only work in the Mining Dimension (/mine)!")));
            return;
        }

        PlacedPrivateBlock core = getPlacedCoreAt(block.getLocation());
        if (core != null) {
            if (!core.ownerUuid.equals(player.getUniqueId())) {
                event.setCancelled(true);
                mining.resyncBlockForClient(player, block);
                player.sendMessage(languages.tr(player,
                    "§c[Приват] Только владелец (" + core.ownerName + ") может снять это ядро привата!",
                    "§c[Protected] Only the owner (" + core.ownerName + ") can dismantle this protection core!"));
                return;
            }
            event.setCancelled(true);
            block.setType(Material.AIR);
            dismantlePrivateCore(player, core, block.getLocation());
            return;
        }

        String brokenKey = blockKey(block.getLocation());
        if (block.getType() == Material.TNT && activeRaidTntBlocks.containsKey(brokenKey)) {
            activeRaidTntBlocks.remove(brokenKey);
            event.setDropItems(false);
            if (player.getGameMode() != GameMode.CREATIVE) {
                block.getWorld().dropItemNaturally(
                    block.getLocation().clone().add(0.5, 0.5, 0.5),
                    customItems.createRaidTntItem(1, languages.getPlayerLang(player))
                );
            }
            return;
        }

        PlacedPrivateBlock pb = getProtectingBlock(block.getLocation());
        if (pb != null && !canAccessZone(player.getUniqueId(), pb)) {
            ActiveBreach breach = activeBreaches.get(pb.id);
            String key = blockKey(block.getLocation());
            if (breach != null && breach.raiderPlacedBlocks.containsKey(key)) {
                breach.raiderPlacedBlocks.remove(key);
                breach.raiderPlacedBy.remove(key);
                org.bukkit.block.data.BlockData bData = block.getBlockData();
                if (bData instanceof Door door) {
                    BlockFace pFace = door.getHalf() == Bisected.Half.TOP ? BlockFace.DOWN : BlockFace.UP;
                    Block partner = block.getRelative(pFace);
                    if (partner.getType() == block.getType()) {
                        String pKey = blockKey(partner.getLocation());
                        breach.raiderPlacedBlocks.remove(pKey);
                        breach.raiderPlacedBy.remove(pKey);
                    }
                } else if (bData instanceof Bed bed) {
                    BlockFace pFace = bed.getPart() == Bed.Part.HEAD
                        ? bed.getFacing().getOppositeFace()
                        : bed.getFacing();
                    Block partner = block.getRelative(pFace);
                    if (partner.getType() == block.getType()) {
                        String pKey = blockKey(partner.getLocation());
                        breach.raiderPlacedBlocks.remove(pKey);
                        breach.raiderPlacedBy.remove(pKey);
                    }
                }
                return;
            }
            event.setCancelled(true);
            mining.resyncBlockForClient(player, block);
            if (breach != null) {
                player.sendActionBar(Component.text(languages.tr(player,
                    "§c[Рейд] Можно ломать только блоки, которые вы сами поставили во время рейда!",
                    "§c[Raid] You can only break blocks you placed during the raid!")));
            } else {
                player.sendActionBar(Component.text(languages.tr(player,
                    "§c[Приват] Территория игрока " + pb.ownerName + "!",
                    "§c[Protected] Zone owned by " + pb.ownerName + "!")));
            }
        }
    }

    @EventHandler(priority = EventPriority.NORMAL, ignoreCancelled = true)
    public void onPrivateBlockPlace(BlockPlaceEvent event) {
        Player player = event.getPlayer();
        Block block = event.getBlockPlaced();
        if (!isAuthenticated(player)) {
            event.setCancelled(true);
            mining.resyncBlockNextTick(player, block);
            return;
        }
        String worldName = block.getWorld().getName();

        if (worldName.equals("mine_world")) {
            event.setCancelled(true);
            mining.resyncBlockNextTick(player, block);
            player.sendMessage(languages.tr(player,
                "§c[Шахта] Нельзя ставить блоки в измерении шахты!",
                "§c[Mine] You cannot place blocks in the Mining Dimension!"));
            return;
        }

        ItemStack item = event.getItemInHand();
        if (item != null && item.hasItemMeta()) {
            var pdc = item.getItemMeta().getPersistentDataContainer();
            if (pdc.has(new NamespacedKey(this, "breach_charge"), org.bukkit.persistence.PersistentDataType.BYTE)) {
                event.setCancelled(true);
                mining.resyncBlockNextTick(player, block);
                return;
            }
            int blockIndex = customItems.getProtectionCoreIndex(item);
            if (blockIndex > 0) {
                UUID itemOwner = customItems.getProtectionCoreOwner(item);
                if (itemOwner != null && !itemOwner.equals(player.getUniqueId())) {
                    event.setCancelled(true);
                    mining.resyncBlockNextTick(player, block);
                    item.setAmount(0);
                    player.sendMessage(languages.tr(player,
                        "§c[Приват] Это чужое Ядро привата — оно привязано к владельцу.",
                        "§c[Private] That Protection Core belongs to another player and cannot be placed."));
                    return;
                }

                if (!privateOwnershipLoaded) {
                    event.setCancelled(true);
                    mining.resyncBlockNextTick(player, block);
                    loadAllPlacedPrivateBlocks();
                    player.sendMessage(languages.tr(player,
                        "§e[Приват] Данные приватов загружаются, повторите установку через пару секунд.",
                        "§e[Private] Syncing ownership data, please try placing again in a moment."));
                    return;
                }

                OwnedPrivateMeta ownedMeta = ownedPrivateBlocks.get(player.getUniqueId() + ":" + blockIndex);
                if (ownedMeta == null) {
                    event.setCancelled(true);
                    mining.resyncBlockNextTick(player, block);
                    item.setAmount(0);
                    player.sendMessage(languages.tr(player,
                        "§c[Приват] У вас не куплено Ядро привата #" + blockIndex + "! Купите его через /ps buy.",
                        "§c[Private] You do not own Protection Core #" + blockIndex + "! Purchase one with /ps buy."));
                    return;
                }

                Location loc = block.getLocation();

                PlacedPrivateBlock overlapping = findForeignOverlapAtPlacement(player.getUniqueId(), loc, 8);
                if (overlapping == null) {
                    PlacedPrivateBlock pointOverlap = getProtectingBlock(loc);
                    if (pointOverlap != null && !pointOverlap.ownerUuid.equals(player.getUniqueId())
                            && !isSameClan(player.getUniqueId(), pointOverlap.ownerUuid)) {
                        overlapping = pointOverlap;
                    }
                }
                if (overlapping != null) {
                    event.setCancelled(true);
                    mining.resyncBlockNextTick(player, block);
                    player.sendMessage(languages.tr(player,
                        "§c[Приват] Нельзя ставить ядро так близко к привату игрока " + overlapping.ownerName + " (зоны пересекаются)!",
                        "§c[Private] You cannot place a core whose protection zone overlaps " + overlapping.ownerName + "'s territory!"));
                    return;
                }

                PlacedPrivateBlock alreadyPlaced = getPlacedBlockByUserAndIndex(player.getUniqueId(), blockIndex);
                if (alreadyPlaced != null && alreadyPlaced.placed) {
                    World oldW = getServer().getWorld(alreadyPlaced.world);
                    if (oldW != null && oldW.getBlockAt(alreadyPlaced.x, alreadyPlaced.y, alreadyPlaced.z).getType() == Material.LODESTONE) {
                        event.setCancelled(true);
                        mining.resyncBlockNextTick(player, block);
                        player.sendMessage(String.format(Locale.ROOT,
                            languages.tr(player,
                                "§c[Приват] Ваше Ядро привата #%d уже стоит в %s (%d, %d, %d)! Сначала снимите его.",
                                "§c[Private] Your Protection Core #%d is already placed at %s (%d, %d, %d)! Dismantle it first before placing another."),
                            blockIndex, alreadyPlaced.world, alreadyPlaced.x, alreadyPlaced.y, alreadyPlaced.z));
                        return;
                    } else {
                        placedPrivateBlocks.remove(alreadyPlaced.world + ":" + alreadyPlaced.x + ":" + alreadyPlaced.y + ":" + alreadyPlaced.z);
                    }
                }

                PlacedPrivateBlock pb = new PlacedPrivateBlock(
                    ownedMeta.id(),
                    player.getUniqueId(),
                    player.getName(),
                    blockIndex,
                    loc.getWorld().getName(),
                    loc.getBlockX(),
                    loc.getBlockY(),
                    loc.getBlockZ(),
                    true,
                    Math.max(8, ownedMeta.radius()),
                    0L,
                    ownedMeta.fuelTier(),
                    ownedMeta.t1(),
                    ownedMeta.t2(),
                    ownedMeta.t3(),
                    ownedMeta.t4(),
                    ownedMeta.members()
                );
                pb.mutationGen.incrementAndGet();
                placedPrivateBlocks.put(blockKey(loc), pb);
                List<PlacedPrivateBlock> changed = recomputePrivateClusters();
                for (PlacedPrivateBlock other : changed) {
                    other.mutationGen.incrementAndGet();
                    updateOwnedMetaFromBlock(other);
                }
                updateOwnedMetaFromBlock(pb);
                syncPrivatePlacementAsync(pb, "place");
                questLog.questProgress(player, "starter_private", 8, 1);
                block.getWorld().spawnParticle(Particle.TOTEM_OF_UNDYING, loc.clone().add(0.5, 0.5, 0.5), 25);
                player.playSound(loc, org.bukkit.Sound.BLOCK_BEACON_ACTIVATE, 1.0f, 1.0f);
                if (pb.clusterCoreCount > 1 && pb.clusterPrimary != null) {
                    int chunks = PrivateRules.radiusToChunks(pb.clusterPrimary.radius);
                    player.sendMessage(String.format(Locale.ROOT,
                        languages.tr(player,
                            "§a[Приват] Ядро привата #%d объединено (%d/3 ядра)! Общая зона расширена до %d×%d чанков.",
                            "§a[Private] Linked Protection Core #%d (%d/3 cores)! Shared zone expanded to %dx%d chunks."),
                        blockIndex, pb.clusterCoreCount, chunks, chunks));
                } else {
                    player.sendMessage(languages.tr(player,
                        "§6[Приват] Ядро привата установлено!",
                        "§6[Private] Protection core placed!"));
                    player.sendMessage(languages.tr(player,
                        "§eНажмите ПКМ по ядру, чтобы заправить топливные кристаллы и расширить зону.",
                        "§eRight-click the core to deposit fuel crystals and expand your zone."));
                }
                return;
            }
        }

        PlacedPrivateBlock pb = getProtectingBlock(block.getLocation());
        if (customItems.isRaidTnt(item)) {
            boolean inZone = pb != null;
            boolean isMember = pb != null && canAccessZone(player.getUniqueId(), pb);
            boolean underRaid = pb != null && activeBreaches.containsKey(pb.id);
            if (!PrivateRules.canPlaceRaidTnt(inZone, isMember, underRaid)) {
                event.setCancelled(true);
                mining.resyncBlockNextTick(player, block);
                if (!inZone) {
                    player.sendMessage(languages.tr(player,
                        "§c[Рейд] Рейдовый динамит можно ставить только в чужом привате во время рейда!",
                        "§c[Raid] Raid TNT can only be placed inside an enemy private zone during a raid!"));
                } else if (isMember) {
                    player.sendMessage(languages.tr(player,
                        "§c[Рейд] Нельзя ставить Рейдовый динамит в своём или союзном привате!",
                        "§c[Raid] You cannot place Raid TNT inside your own or allied territory!"));
                } else {
                    player.sendMessage(languages.tr(player,
                        "§c[Рейд] Сначала начните рейд с помощью Пробивного заряда!",
                        "§c[Raid] Start the raid with a Breach Charge first!"));
                }
                return;
            }
            org.bukkit.block.BlockState replacedState = event.getBlockReplacedState();
            if (replacedState != null) {
                Material replacedType = replacedState.getType();
                if (!replacedType.isAir() && replacedType != Material.CAVE_AIR && replacedType != Material.VOID_AIR
                        && !isProtectedContainerOrCoreMaterial(replacedType)) {
                    ActiveBreach tntBreach = activeBreaches.get(pb.id);
                    if (tntBreach != null) {
                        tntBreach.recordIfAbsent(blockKey(block.getLocation()),
                            new BreachedBlock(block.getLocation().clone(), replacedState.getBlockData().clone()));
                    }
                }
            }
            activeRaidTntBlocks.put(blockKey(block.getLocation()), pb.id);
            return;
        }

        if (pb != null && !canAccessZone(player.getUniqueId(), pb)) {
            ActiveBreach breach = activeBreaches.get(pb.id);
            if (breach != null) {
                if (block.getType() == Material.TNT) {
                    event.setCancelled(true);
                    mining.resyncBlockNextTick(player, block);
                    player.sendMessage(languages.tr(player,
                        "§c[Рейд] Для рейда используйте Рейдовый динамит (/raid)!",
                        "§c[Raid] Use Raid TNT (/raid) during a raid!"));
                    return;
                }
                if (PrivateRules.canStrangerPlaceRaidBlock(block.getType().name())) {
                    String key = blockKey(block.getLocation());
                    org.bukkit.block.BlockState replacedState = event.getBlockReplacedState();
                    if (replacedState != null) {
                        Material replacedType = replacedState.getType();
                        if (!replacedType.isAir() && replacedType != Material.CAVE_AIR && replacedType != Material.VOID_AIR
                                && getPlacedCoreAt(block.getLocation()) == null
                                && !PrivateRules.isIndestructibleCoreMaterial(replacedType.name())
                                && !PrivateRules.isRaidLootContainer(replacedType.name())) {
                            breach.recordIfAbsent(key, new BreachedBlock(block.getLocation().clone(), replacedState.getBlockData().clone()));
                        }
                    }
                    breach.raiderPlacedBlocks.put(key, block.getLocation().clone());
                    breach.raiderPlacedBy.put(key, player.getUniqueId());
                    org.bukkit.block.data.BlockData placedData = block.getBlockData();
                    if (placedData instanceof Door || BreachRestoreRules.isTwoBlockTall(block.getType().name())) {
                        Block partner = block.getRelative(BlockFace.UP);
                        if (partner.getType() == block.getType()) {
                            String pKey = blockKey(partner.getLocation());
                            breach.raiderPlacedBlocks.put(pKey, partner.getLocation().clone());
                            breach.raiderPlacedBy.put(pKey, player.getUniqueId());
                        }
                    } else if (placedData instanceof Bed bed) {
                        BlockFace pFace = bed.getPart() == Bed.Part.HEAD
                            ? bed.getFacing().getOppositeFace()
                            : bed.getFacing();
                        Block partner = block.getRelative(pFace);
                        if (partner.getType() == block.getType()) {
                            String pKey = blockKey(partner.getLocation());
                            breach.raiderPlacedBlocks.put(pKey, partner.getLocation().clone());
                            breach.raiderPlacedBy.put(pKey, player.getUniqueId());
                        }
                    }
                    return;
                }
                event.setCancelled(true);
                mining.resyncBlockNextTick(player, block);
                player.sendActionBar(Component.text(languages.tr(player,
                    "§c[Рейд] Этот блок нельзя ставить во время рейда!",
                    "§c[Raid] This block cannot be placed during a raid!")));
                return;
            }
            event.setCancelled(true);
            mining.resyncBlockNextTick(player, block);
            player.sendActionBar(Component.text(languages.tr(player,
                "§c[Приват] Территория игрока " + pb.ownerName + "! Строить нельзя без рейда.",
                "§c[Protected] Zone owned by " + pb.ownerName + "! Cannot build or place blocks without a raid.")));
        }
    }

    @EventHandler(priority = EventPriority.NORMAL, ignoreCancelled = true)
    public void onPrivateFarmlandTrample(PlayerInteractEvent event) {
        if (event.getAction() != org.bukkit.event.block.Action.PHYSICAL) return;
        Block block = event.getClickedBlock();
        if (block == null || block.getType() != Material.FARMLAND) return;
        if (getProtectingBlock(block.getLocation()) != null) {
            event.setCancelled(true);
        }
    }

    @EventHandler(priority = EventPriority.NORMAL, ignoreCancelled = true)
    public void onPrivateEntityFarmlandTrample(EntityInteractEvent event) {
        Block block = event.getBlock();
        if (block.getType() != Material.FARMLAND) return;
        if (getProtectingBlock(block.getLocation()) != null) {
            event.setCancelled(true);
        }
    }

    @EventHandler(priority = EventPriority.NORMAL, ignoreCancelled = true)
    public void onPrivateEntityChangeBlock(EntityChangeBlockEvent event) {
        Block block = event.getBlock();
        if (getPlacedCoreAt(block.getLocation()) != null) {
            event.setCancelled(true);
            return;
        }
        PlacedPrivateBlock pb = getProtectingBlock(block.getLocation());
        if (pb == null) return;
        if (block.getType() == Material.FARMLAND && event.getTo() == Material.DIRT) {
            event.setCancelled(true);
            return;
        }
        if (block.getType() == Material.TNT && activeRaidTntBlocks.containsKey(blockKey(block.getLocation()))) {
            return;
        }
        Entity entity = event.getEntity();
        if (entity instanceof Player player) {
            if (!isAuthenticated(player) || !canAccessZone(player.getUniqueId(), pb)) {
                event.setCancelled(true);
            }
            return;
        }
        if (entity instanceof Projectile proj) {
            if (!(proj.getShooter() instanceof Player shooter) || !canAccessZone(shooter.getUniqueId(), pb)) {
                event.setCancelled(true);
            }
            return;
        }
        if (entity instanceof org.bukkit.entity.Enderman
                || entity instanceof org.bukkit.entity.Wither
                || entity instanceof org.bukkit.entity.WitherSkull
                || entity instanceof org.bukkit.entity.Ravager
                || entity instanceof org.bukkit.entity.Silverfish) {
            event.setCancelled(true);
        }
    }

    @EventHandler(priority = EventPriority.HIGHEST, ignoreCancelled = true)
    public void onPrivateTntPrime(TNTPrimeEvent event) {
        String key = blockKey(event.getBlock().getLocation());
        String zoneId = activeRaidTntBlocks.remove(key);
        if (zoneId == null) return;
        event.setCancelled(true);
        Location tntLoc = event.getBlock().getLocation().clone().add(0.5, 0.0, 0.5);
        event.getBlock().setType(Material.AIR);
        TNTPrimed primed = event.getBlock().getWorld().spawn(tntLoc, TNTPrimed.class);
        if (event.getPrimingEntity() != null) {
            primed.setSource(event.getPrimingEntity());
        }
        primed.setFuseTicks(event.getCause() == TNTPrimeEvent.PrimeCause.EXPLOSION ? 15 : 80);
        primed.getPersistentDataContainer().set(raidTntKey, org.bukkit.persistence.PersistentDataType.BYTE, (byte) 1);
        primed.getPersistentDataContainer().set(breachZoneKey, org.bukkit.persistence.PersistentDataType.STRING, zoneId);
        event.getBlock().getWorld().playSound(tntLoc, Sound.ENTITY_TNT_PRIMED, 1.0f, 1.0f);
    }

    @EventHandler(priority = EventPriority.NORMAL, ignoreCancelled = true)
    public void onPrivateInteract(PlayerInteractEvent event) {
        if (event.getAction() != org.bukkit.event.block.Action.RIGHT_CLICK_BLOCK) return;
        Block block = event.getClickedBlock();
        if (block == null) return;
        Player player = event.getPlayer();
        if (!isAuthenticated(player)) {
            event.setCancelled(true);
            return;
        }

        if (block.getType() == Material.TNT && activeRaidTntBlocks.containsKey(blockKey(block.getLocation()))) {
            ItemStack tool = event.getHand() != null ? player.getInventory().getItem(event.getHand()) : null;
            if (tool != null && (tool.getType() == Material.FLINT_AND_STEEL || tool.getType() == Material.FIRE_CHARGE)) {
                String zoneId = activeRaidTntBlocks.remove(blockKey(block.getLocation()));
                Location tntLoc = block.getLocation().clone().add(0.5, 0.0, 0.5);
                block.setType(Material.AIR);
                TNTPrimed primed = (TNTPrimed) block.getWorld().spawn(tntLoc, TNTPrimed.class);
                primed.setSource(player);
                primed.setFuseTicks(80);
                primed.getPersistentDataContainer().set(raidTntKey, org.bukkit.persistence.PersistentDataType.BYTE, (byte) 1);
                if (zoneId != null) {
                    primed.getPersistentDataContainer().set(breachZoneKey, org.bukkit.persistence.PersistentDataType.STRING, zoneId);
                }
                block.getWorld().playSound(tntLoc, Sound.ENTITY_TNT_PRIMED, 1.0f, 1.0f);
                if (tool.getType() == Material.FLINT_AND_STEEL) {
                    Damageable dmg = (Damageable) tool.getItemMeta();
                    if (dmg != null) {
                        dmg.setDamage(dmg.getDamage() + 1);
                        tool.setItemMeta(dmg);
                    }
                } else {
                    tool.setAmount(tool.getAmount() - 1);
                }
                event.setCancelled(true);
                return;
            }
        }

        if (event.getHand() != org.bukkit.inventory.EquipmentSlot.HAND) return;

        ItemStack heldCheck = player.getInventory().getItemInMainHand();
        if (heldCheck != null) {
            String matName = heldCheck.getType().name();
            if (matName.endsWith("MINECART") || matName.endsWith("_BOAT") || matName.endsWith("_RAFT")) {
                PlacedPrivateBlock vehiclePb = getProtectingBlock(block.getRelative(event.getBlockFace()).getLocation());
                if (vehiclePb == null) vehiclePb = getProtectingBlock(block.getLocation());
                if (vehiclePb != null && !canAccessZone(player.getUniqueId(), vehiclePb)) {
                    event.setCancelled(true);
                    player.sendActionBar(Component.text(languages.tr(player,
                        "§c[Приват] Нельзя ставить транспорт в чужом привате!",
                        "§c[Protected] You cannot place vehicles inside someone else's territory!")));
                    return;
                }
            }
        }

        ItemStack hand = player.getInventory().getItemInMainHand();
        if (hand != null && hand.hasItemMeta()) {
            var pdc = hand.getItemMeta().getPersistentDataContainer();
            if (pdc.has(new NamespacedKey(this, "breach_charge"), org.bukkit.persistence.PersistentDataType.BYTE)) {
                event.setCancelled(true);
                PlacedPrivateBlock targetZone = getProtectingBlock(block.getLocation());
                if (targetZone == null || targetZone.effectiveFuelSeconds() <= 0) {
                    player.sendMessage(languages.tr(player,
                        "§c[Рейд] Пробивной заряд можно ставить только в активном чужом привате!",
                        "§c[Raid] Breach Charges can only be armed inside an active enemy territory!"));
                    return;
                }
                if (canAccessZone(player.getUniqueId(), targetZone)) {
                    player.sendMessage(languages.tr(player,
                        "§c[Рейд] Нельзя начать рейд на свой или союзный приват!",
                        "§c[Raid] You cannot raid your own or allied territory!"));
                    return;
                }
                if (activeBreaches.containsKey(targetZone.id)) {
                    player.sendMessage(languages.tr(player,
                        "§c[Рейд] Этот приват уже под рейдом!",
                        "§c[Raid] This zone is already breached!"));
                    return;
                }
                boolean alreadyPrimed = primedCharges.stream().anyMatch(pc -> pc.zoneId.equals(targetZone.id));
                if (alreadyPrimed) {
                    player.sendMessage(languages.tr(player,
                        "§c[Рейд] На этом привате уже тикает Пробивной заряд!",
                        "§c[Raid] A breach charge is already ticking on this zone!"));
                    return;
                }

                hand.setAmount(hand.getAmount() - 1);
                Location armLoc = block.getLocation().clone().add(0.5, 0.5, 0.5);
                primedCharges.add(new PrimedCharge(targetZone.id, armLoc, player.getUniqueId(), player.getName(), RaidRules.FUSE_SECONDS));
                block.getWorld().playSound(armLoc, Sound.ENTITY_TNT_PRIMED, 1.0f, 1.0f);
                player.sendMessage(languages.tr(player,
                    "§c§l[Рейд] Пробивной заряд установлен! Взрыв через " + RaidRules.FUSE_SECONDS + " сек. Отойдите!",
                    "§c§l[Raid] Breach Charge armed! Detonation in " + RaidRules.FUSE_SECONDS + " seconds! Stand back!"));

                Player owner = getServer().getPlayer(targetZone.ownerUuid);
                if (owner != null && owner.isOnline()) {
                    owner.sendMessage(String.format(Locale.ROOT,
                        languages.tr(owner,
                            "§4§l[ТРЕВОГА РЕЙДА] §cВаш приват (%d, %d, %d) штурмует %s! 10 секунд до прорыва!",
                            "§4§l[RAID ALERT] §cYour base at (%d, %d, %d) is being breached by %s! 10 seconds until breach!"),
                        targetZone.x, targetZone.y, targetZone.z, player.getName()));
                    owner.playSound(owner.getLocation(), Sound.ENTITY_WITHER_SPAWN, 1.0f, 0.5f);
                }
                for (UUID memberUuid : targetZone.members) {
                    Player member = getServer().getPlayer(memberUuid);
                    if (member != null && member.isOnline()) {
                        member.sendMessage(String.format(Locale.ROOT,
                            languages.tr(member,
                                "§4§l[ТРЕВОГА РЕЙДА] §cПриват вашего отряда (%d, %d, %d) штурмует %s! 10 секунд до прорыва!",
                                "§4§l[RAID ALERT] §cYour team base at (%d, %d, %d) is being breached by %s! 10 seconds until breach!"),
                            targetZone.x, targetZone.y, targetZone.z, player.getName()));
                    }
                }
                return;
            }
        }

        PlacedPrivateBlock core = getPlacedCoreAt(block.getLocation());
        if (core != null) {
            event.setCancelled(true);
            PlacedPrivateBlock displayCore = core.clusterPrimary != null ? core.clusterPrimary : core;
            if (core.ownerUuid.equals(player.getUniqueId())) {
                openCoreGui(player, core);
            } else {
                int size = PrivateRules.radiusToSize(displayCore.radius);
                int chunks = PrivateRules.radiusToChunks(displayCore.radius);
                boolean en = Languages.isEnglish(languages.getPlayerLang(player));
                player.sendMessage(String.format(Locale.ROOT,
                    en ? "§6[Protected] §7Owner: §f%s §7| Size: §e%dx%d blocks (%dx%d chunks, %d/3 cores, Full Height) §7| Protection: %s"
                       : "§6[Приват] §7Владелец: §f%s §7| Размер: §e%d×%d бл. (%d×%d чанков, %d/3 ядра, вся высота) §7| Статус: %s",
                    displayCore.ownerName, size, size, chunks, chunks, displayCore.clusterCoreCount,
                    displayCore.fuelSeconds > 0
                        ? (en ? "§aActive" : "§aАктивен")
                        : (en ? "§cDormant (No Fuel)" : "§cНеактивен (нет топлива)")));
            }
            return;
        }

        Material type = block.getType();
        String typeName = type.name();
        if (PrivateRules.isProtectedInteractable(typeName)) {
            PlacedPrivateBlock pb = getProtectingBlock(block.getLocation());
            if (pb != null && !canAccessZone(player.getUniqueId(), pb)) {
                boolean underRaid = activeBreaches.containsKey(pb.id);
                if (!PrivateRules.canStrangerInteract(typeName, underRaid)) {
                    event.setCancelled(true);
                    if (!underRaid && PrivateRules.canOpenInRaid(typeName)) {
                        player.sendActionBar(Component.text(languages.tr(player,
                            "§c[Приват] Сундуки закрыты! Начните рейд с помощью Пробивного заряда, чтобы их открыть.",
                            "§c[Protected] Containers are locked! Arm a Breach Charge to raid them.")));
                    } else {
                        player.sendActionBar(Component.text(languages.tr(player,
                            "§c[Приват] Нельзя использовать этот блок в чужом привате!",
                            "§c[Protected] You cannot use this block inside someone else's territory!")));
                    }
                }
            }
        }
    }

    @EventHandler
    public void onPrivateGuiClick(InventoryClickEvent event) {
        if (!(event.getWhoClicked() instanceof Player player)) return;
        PlacedPrivateBlock core = activeCoreGuis.get(player.getUniqueId());
        if (core == null) return;

        var clickedInv = event.getClickedInventory();
        var topInv = event.getView().getTopInventory();
        var bottomInv = event.getView().getBottomInventory();

        if (clickedInv == bottomInv) {
            if (event.isShiftClick()) {
                ItemStack item = event.getCurrentItem();
                int fuelTier = customItems.getFuelCrystalTier(item);
                if (fuelTier > 0) {
                    event.setCancelled(true);
                    PlacedPrivateBlock liveCore = core.effectivePrimary();
                    if (!liveCore.canDepositCrystal(fuelTier)) {
                        player.sendMessage(languages.tr(player,
                            "§c[Приват] Бак топлива Tier " + fuelTier + " уже заполнен до максимума (" + FuelRules.maxStoredFuel() / 3600L + "ч)!",
                            "§c[Private] Tier " + fuelTier + " fuel tank is already at maximum capacity (" + FuelRules.maxStoredFuel() / 3600L + "h)!"));
                        player.playSound(player.getLocation(), Sound.BLOCK_NOTE_BLOCK_BASS, 1.0f, 0.5f);
                        return;
                    }
                    item.setAmount(item.getAmount() - 1);
                    applyFuelDeposit(player, liveCore, fuelTier, topInv);
                    return;
                }
            }
            return;
        }

        if (clickedInv == topInv) {
            event.setCancelled(true);
            int slot = event.getSlot();
            PlacedPrivateBlock liveCore = core.effectivePrimary();

            if (slot >= 10 && slot <= 13) {
                int tier = slot - 9; // 10 -> 1, 11 -> 2, 12 -> 3, 13 -> 4
                long duration = FuelRules.fuelDuration(tier);
                long currentSeconds = liveCore.getTierSeconds(tier);
                if (currentSeconds < duration) {
                    player.sendMessage(languages.tr(player,
                        "§c[Приват] Недостаточно топлива " + tier + " ур., чтобы забрать кристалл (нужно " + ExpeditionRules.formatDuration(duration) + ").",
                        "§c[Private] Not enough Tier " + tier + " fuel to withdraw a crystal (requires " + ExpeditionRules.formatDuration(duration) + ")."));
                    player.playSound(player.getLocation(), org.bukkit.Sound.BLOCK_NOTE_BLOCK_BASS, 1.0f, 0.5f);
                    return;
                }

                int count = event.isShiftClick() ? (int)(currentSeconds / duration) : 1;
                if (liveCore.withdrawFuel(tier, count)) {
                    updateOwnedMetaFromBlock(liveCore);
                    syncPrivateFuelDeltaAsync(liveCore, tier, -(duration * count));
                    String lang = languages.getPlayerLang(player);
                    for (int i = 0; i < count; i++) {
                        var leftovers = player.getInventory().addItem(customItems.createFuelCrystalItem(tier, lang));
                        for (ItemStack leftover : leftovers.values()) {
                            player.getWorld().dropItemNaturally(player.getLocation(), leftover);
                        }
                    }
                    player.playSound(player.getLocation(), org.bukkit.Sound.ENTITY_ITEM_PICKUP, 1.0f, 1.2f);
                    player.sendMessage(String.format(Locale.ROOT,
                        languages.tr(player,
                            "§a[Приват] Выдано кристаллов %2$d ур.: %1$d шт.! Осталось этого уровня: %4$s",
                            "§a[Private] Withdrew %d Tier %d crystal%s! Remaining tier fuel: %s"),
                        count, tier, (count > 1 ? "s" : ""), ExpeditionRules.formatDuration(liveCore.getTierSeconds(tier))));
                    updateCoreGuiItems(player, topInv, liveCore);
                }
                return;
            }

            if (slot == 15) {
                ItemStack cursor = event.getCursor();
                int fuelTier = customItems.getFuelCrystalTier(cursor);
                if (fuelTier > 0) {
                    if (!liveCore.canDepositCrystal(fuelTier)) {
                        player.sendMessage(languages.tr(player,
                            "§c[Приват] Бак топлива Tier " + fuelTier + " уже заполнен до максимума (" + FuelRules.maxStoredFuel() / 3600L + "ч)!",
                            "§c[Private] Tier " + fuelTier + " fuel tank is already at maximum capacity (" + FuelRules.maxStoredFuel() / 3600L + "h)!"));
                        player.playSound(player.getLocation(), Sound.BLOCK_NOTE_BLOCK_BASS, 1.0f, 0.5f);
                        return;
                    }
                    cursor.setAmount(cursor.getAmount() - 1);
                    applyFuelDeposit(player, liveCore, fuelTier, topInv);
                    return;
                }

                var inv = player.getInventory();
                boolean foundFullOnly = false;
                for (int i = 0; i < inv.getSize(); i++) {
                    ItemStack it = inv.getItem(i);
                    int itTier = customItems.getFuelCrystalTier(it);
                    if (itTier > 0) {
                        if (!liveCore.canDepositCrystal(itTier)) {
                            foundFullOnly = true;
                            continue;
                        }
                        it.setAmount(it.getAmount() - 1);
                        applyFuelDeposit(player, liveCore, itTier, topInv);
                        return;
                    }
                }
                if (foundFullOnly) {
                    player.sendMessage(languages.tr(player,
                        "§c[Приват] Все найденные кристаллы относятся к тирам, которые уже заполнены до " + FuelRules.maxStoredFuel() / 3600L + "ч!",
                        "§c[Private] Available crystals belong to tiers already at the " + FuelRules.maxStoredFuel() / 3600L + "h cap!"));
                    player.playSound(player.getLocation(), Sound.BLOCK_NOTE_BLOCK_BASS, 1.0f, 0.5f);
                    return;
                }

                player.sendMessage(languages.tr(player,
                    "§e[Приват] Возьмите топливный кристалл (Угольный, Кобальтовый, Багровый, Астральный) или держите его в инвентаре и нажмите на воронку!",
                    "§e[Private] Pick up a fuel crystal (Ember, Cobalt, Crimson, Void) or have one in inventory, then click the hopper!"));
                player.playSound(player.getLocation(), org.bukkit.Sound.BLOCK_NOTE_BLOCK_BASS, 1.0f, 0.5f);
            } else if (slot == 22) {
                PlacedPrivateBlock clicked = activeGuiClickedCores.getOrDefault(player.getUniqueId(), liveCore);
                player.closeInventory();
                Location loc = new Location(getServer().getWorld(clicked.world), clicked.x, clicked.y, clicked.z);
                if (loc.getBlock().getType() == Material.LODESTONE) {
                    loc.getBlock().setType(Material.AIR);
                }
                dismantlePrivateCore(player, clicked, loc);
            }
        }
    }

    @EventHandler
    public void onPrivateGuiDrag(org.bukkit.event.inventory.InventoryDragEvent event) {
        if (!(event.getWhoClicked() instanceof Player player)) return;
        PlacedPrivateBlock core = activeCoreGuis.get(player.getUniqueId());
        if (core == null) return;
        for (int rawSlot : event.getRawSlots()) {
            if (rawSlot < 27) {
                event.setCancelled(true);
                return;
            }
        }
    }

    @EventHandler(priority = EventPriority.NORMAL, ignoreCancelled = true)
    public void onPrivateBucketFill(PlayerBucketFillEvent event) {
        Player player = event.getPlayer();
        if (!isAuthenticated(player)) {
            event.setCancelled(true);
            return;
        }
        Block targetBlock = event.getBlock();
        PlacedPrivateBlock pb = getProtectingBlock(targetBlock.getLocation());
        if (pb != null && !canAccessZone(player.getUniqueId(), pb)) {
            ActiveBreach breach = activeBreaches.get(pb.id);
            if (breach == null) {
                event.setCancelled(true);
                player.sendActionBar(Component.text(languages.tr(player,
                    "§c[Приват] Территория игрока " + pb.ownerName + "!",
                    "§c[Protected] Zone owned by " + pb.ownerName + "!")));
                return;
            }
            if (getPlacedCoreAt(targetBlock.getLocation()) != null) {
                event.setCancelled(true);
                return;
            }
            String targetKey = blockKey(targetBlock.getLocation());
            if (breach.raiderPlacedBlocks.containsKey(targetKey)) {
                if (targetBlock.isLiquid() || targetBlock.getType() == Material.POWDER_SNOW) {
                    breach.raiderPlacedBlocks.remove(targetKey);
                    breach.raiderPlacedBy.remove(targetKey);
                }
            } else if (!targetBlock.getType().isAir()) {
                breach.recordIfAbsent(targetKey, new BreachedBlock(targetBlock.getLocation().clone(), targetBlock.getBlockData().clone()));
            }
        }
    }

    private boolean sameOwnerOrClan(PlacedPrivateBlock a, PlacedPrivateBlock b) {
        if (a == null || b == null) return false;
        return a.ownerUuid.equals(b.ownerUuid) || isSameClan(a.ownerUuid, b.ownerUuid);
    }

    @EventHandler(priority = EventPriority.NORMAL, ignoreCancelled = true)
    public void onPrivateLiquidFlow(BlockFromToEvent event) {
        Block src = event.getBlock();
        Block dst = event.getToBlock();
        Location toLoc = dst.getLocation();
        if (getPlacedCoreAt(toLoc) != null) {
            event.setCancelled(true);
            return;
        }
        PlacedPrivateBlock dstPb = getProtectingBlock(toLoc);
        if (dstPb == null) return;
        ActiveBreach breach = activeBreaches.get(dstPb.id);
        if (breach != null && src.isLiquid()) {
            Material dstType = dst.getType();
            if (PrivateRules.isIndestructibleCoreMaterial(dstType.name())
                    || PrivateRules.isRaidLootContainer(dstType.name())) {
                event.setCancelled(true);
                return;
            }
            String dstKey = blockKey(toLoc);
            if (!dstType.isAir() && dstType != Material.CAVE_AIR && dstType != Material.VOID_AIR
                    && !breach.raiderPlacedBlocks.containsKey(dstKey)) {
                breach.recordIfAbsent(dstKey, new BreachedBlock(toLoc.clone(), dst.getBlockData().clone()));
            }
            breach.raiderPlacedBlocks.put(dstKey, toLoc.clone());
            return;
        }
        PlacedPrivateBlock srcPb = getProtectingBlock(src.getLocation());
        if (srcPb == null || !sameOwnerOrClan(srcPb, dstPb)) {
            event.setCancelled(true);
        }
    }

    @EventHandler(priority = EventPriority.MONITOR, ignoreCancelled = true)
    public void onPrivateBlockForm(org.bukkit.event.block.BlockFormEvent event) {
        Block b = event.getBlock();
        PlacedPrivateBlock pb = getProtectingBlock(b.getLocation());
        if (pb == null) return;
        ActiveBreach breach = activeBreaches.get(pb.id);
        if (breach == null) return;
        if (getPlacedCoreAt(b.getLocation()) != null
                || PrivateRules.isIndestructibleCoreMaterial(b.getType().name())) {
            return;
        }
        String key = blockKey(b.getLocation());
        Material curType = b.getType();
        if (!curType.isAir() && curType != Material.CAVE_AIR && curType != Material.VOID_AIR
                && !breach.raiderPlacedBlocks.containsKey(key)) {
            breach.recordIfAbsent(key, new BreachedBlock(b.getLocation().clone(), b.getBlockData().clone()));
        }
        breach.raiderPlacedBlocks.put(key, b.getLocation().clone());
    }

    @EventHandler(priority = EventPriority.NORMAL, ignoreCancelled = true)
    public void onPrivateBlockBurn(BlockBurnEvent event) {
        Location loc = event.getBlock().getLocation();
        if (getPlacedCoreAt(loc) != null || getProtectingBlock(loc) != null) {
            event.setCancelled(true);
        }
    }

    @EventHandler(priority = EventPriority.NORMAL, ignoreCancelled = true)
    public void onPrivateBlockIgnite(BlockIgniteEvent event) {
        Location loc = event.getBlock().getLocation();
        if (getPlacedCoreAt(loc) != null) {
            event.setCancelled(true);
            return;
        }
        PlacedPrivateBlock dstPb = getProtectingBlock(loc);
        if (dstPb == null) return;
        if (event.getPlayer() != null) {
            if (!isAuthenticated(event.getPlayer()) || !canAccessZone(event.getPlayer().getUniqueId(), dstPb)) {
                event.setCancelled(true);
            }
            return;
        }
        if (event.getIgnitingEntity() instanceof Player p) {
            if (!isAuthenticated(p) || !canAccessZone(p.getUniqueId(), dstPb)) {
                event.setCancelled(true);
            }
            return;
        }
        if (event.getIgnitingEntity() instanceof Projectile proj && proj.getShooter() instanceof Player p) {
            if (!isAuthenticated(p) || !canAccessZone(p.getUniqueId(), dstPb)) {
                event.setCancelled(true);
            }
            return;
        }
        if (event.getCause() != BlockIgniteEvent.IgniteCause.SPREAD
                && event.getCause() != BlockIgniteEvent.IgniteCause.LAVA
                && event.getCause() != BlockIgniteEvent.IgniteCause.LIGHTNING
                && event.getIgnitingBlock() != null
                && sameOwnerOrClan(getProtectingBlock(event.getIgnitingBlock().getLocation()), dstPb)) {
            return;
        }
        event.setCancelled(true);
    }

    @EventHandler(priority = EventPriority.NORMAL, ignoreCancelled = true)
    public void onPrivateDispense(BlockDispenseEvent event) {
        if (event.getBlock().getBlockData() instanceof Directional dir) {
            Block target = event.getBlock().getRelative(dir.getFacing());
            PlacedPrivateBlock dstPb = getProtectingBlock(target.getLocation());
            if (dstPb == null) return;
            PlacedPrivateBlock srcPb = getProtectingBlock(event.getBlock().getLocation());
            if (srcPb == null || !sameOwnerOrClan(srcPb, dstPb)) {
                event.setCancelled(true);
            }
        }
    }

    @EventHandler(priority = EventPriority.NORMAL, ignoreCancelled = true)
    public void onPrivateHopperMove(InventoryMoveItemEvent event) {
        Location srcLoc = event.getSource().getLocation();
        if (srcLoc == null || srcLoc.getWorld() == null) return;
        PlacedPrivateBlock srcPb = getProtectingBlock(srcLoc);
        if (srcPb == null) return;
        Location dstLoc = event.getDestination().getLocation();
        PlacedPrivateBlock dstPb = (dstLoc != null && dstLoc.getWorld() != null) ? getProtectingBlock(dstLoc) : null;
        if (dstPb == null || !sameOwnerOrClan(srcPb, dstPb)) {
            event.setCancelled(true);
        }
    }

    @EventHandler(priority = EventPriority.HIGHEST, ignoreCancelled = true)
    public void onProtectionCoreEntityInteractGuard(PlayerInteractEntityEvent event) {
        Entity target = event.getRightClicked();
        if (target instanceof ItemFrame || target instanceof ArmorStand || target instanceof org.bukkit.entity.Allay) {
            ItemStack item = event.getPlayer().getInventory().getItem(event.getHand());
            if (customItems.isProtectionCoreItem(item)) {
                event.setCancelled(true);
                event.getPlayer().sendActionBar(Component.text(languages.tr(event.getPlayer(),
                    "§c[Приват] Ядро привата нельзя помещать в рамки или на стойки.",
                    "§c[Private] Protection Cores cannot be placed into item frames or armor stands.")));
            }
        }
    }

    private UUID resolveCreeperTrigger(Creeper creeper) {
        if (creeper.getTarget() instanceof Player p) {
            return p.getUniqueId();
        }

        try {
            if (creeperTriggerKey != null) {
                var pdc = creeper.getPersistentDataContainer();
                if (pdc.has(creeperTriggerKey, org.bukkit.persistence.PersistentDataType.STRING)) {
                    String stored = pdc.get(creeperTriggerKey, org.bukkit.persistence.PersistentDataType.STRING);
                    if (stored != null && !stored.isBlank()) {
                        return UUID.fromString(stored);
                    }
                }
            }
        } catch (Exception ignored) {}

        double closestDistSq = 49.0;
        UUID nearest = null;
        for (Player p : creeper.getWorld().getPlayers()) {
            if (!p.isOnline() || p.isDead()) continue;
            double dSq = p.getLocation().distanceSquared(creeper.getLocation());
            if (dSq <= closestDistSq) {
                closestDistSq = dSq;
                nearest = p.getUniqueId();
            }
        }
        return nearest;
    }

    @EventHandler(priority = EventPriority.MONITOR, ignoreCancelled = true)
    public void onCreeperTarget(EntityTargetLivingEntityEvent event) {
        if (event.getEntity() instanceof Creeper creeper && creeperTriggerKey != null) {
            if (event.getTarget() instanceof Player player) {
                creeper.getPersistentDataContainer().set(creeperTriggerKey, org.bukkit.persistence.PersistentDataType.STRING, player.getUniqueId().toString());
            }
        }
    }

    @EventHandler(priority = EventPriority.MONITOR, ignoreCancelled = true)
    public void onCreeperDamage(EntityDamageByEntityEvent event) {
        if (event.getEntity() instanceof Creeper creeper && creeperTriggerKey != null) {
            Player damager = null;
            if (event.getDamager() instanceof Player p) {
                damager = p;
            } else if (event.getDamager() instanceof Projectile proj && proj.getShooter() instanceof Player p) {
                damager = p;
            }
            if (damager != null) {
                creeper.getPersistentDataContainer().set(creeperTriggerKey, org.bukkit.persistence.PersistentDataType.STRING, damager.getUniqueId().toString());
            }
        }
    }

    @EventHandler(priority = EventPriority.MONITOR, ignoreCancelled = true)
    public void onCreeperIgnite(PlayerInteractEntityEvent event) {
        if (event.getRightClicked() instanceof Creeper creeper && creeperTriggerKey != null) {
            ItemStack item = event.getPlayer().getInventory().getItem(event.getHand());
            if (item != null && (item.getType() == Material.FLINT_AND_STEEL || item.getType() == Material.FIRE_CHARGE)) {
                creeper.getPersistentDataContainer().set(creeperTriggerKey, org.bukkit.persistence.PersistentDataType.STRING, event.getPlayer().getUniqueId().toString());
            }
        }
    }

    @EventHandler(priority = EventPriority.NORMAL)
    public void onPrivateEntityExplode(EntityExplodeEvent event) {
        if (event.getLocation().getWorld().getName().equals("mine_world")) {
            event.blockList().clear();
            return;
        }

        event.blockList().removeIf(b -> getPlacedCoreAt(b.getLocation()) != null);

        if (event.getEntity() instanceof Creeper creeper) {
            UUID triggerUuid = resolveCreeperTrigger(creeper);

            event.blockList().removeIf(b -> {
                PlacedPrivateBlock pb = getProtectingBlock(b.getLocation());
                if (pb == null) return false;

                boolean canDamage = triggerUuid != null && canAccessZone(triggerUuid, pb);
                return !canDamage;
            });
            return;
        }

        if (event.getEntity() instanceof TNTPrimed tnt) {
            boolean isRaidTnt = tnt.getPersistentDataContainer().has(raidTntKey, org.bukkit.persistence.PersistentDataType.BYTE);
            if (!isRaidTnt) {
                // Plain TNT never damages private zones and never chain-ignites Raid TNT
                event.blockList().removeIf(b -> getProtectingBlock(b.getLocation()) != null
                    || activeRaidTntBlocks.containsKey(blockKey(b.getLocation())));
                return;
            }

            Set<Block> targets = new java.util.LinkedHashSet<>(event.blockList());
            Block centerBlock = event.getLocation().getBlock();
            boolean inLiquid = tnt.isInWater() || centerBlock.isLiquid();
            if (!inLiquid) {
                for (BlockFace face : new BlockFace[] { BlockFace.UP, BlockFace.DOWN, BlockFace.NORTH, BlockFace.SOUTH, BlockFace.EAST, BlockFace.WEST }) {
                    if (centerBlock.getRelative(face).isLiquid()) {
                        inLiquid = true;
                        break;
                    }
                }
            }
            for (int dx = -3; dx <= 3; dx++) {
                for (int dy = -3; dy <= 3; dy++) {
                    for (int dz = -3; dz <= 3; dz++) {
                        int distSq = dx * dx + dy * dy + dz * dz;
                        if (distSq > 9) continue;
                        Block cand = centerBlock.getRelative(dx, dy, dz);
                        if (cand.getType().isAir() || cand.isLiquid()) continue;
                        String candKey = blockKey(cand.getLocation());
                        if (activeRaidTntBlocks.containsKey(candKey)) {
                            targets.add(cand);
                            continue;
                        }
                        PlacedPrivateBlock candPb = getProtectingBlock(cand.getLocation());
                        if (candPb == null || !activeBreaches.containsKey(candPb.id)) continue;
                        String candMat = cand.getType().name();
                        if (inLiquid || ((PrivateRules.isHighBlastRaidBreakable(candMat) || PrivateRules.isRaidLootContainer(candMat)) && distSq <= 5)) {
                            targets.add(cand);
                        }
                    }
                }
            }

            // Trigger chain reaction on adjacent placed Raid TNT blocks
            for (Block b : new ArrayList<>(targets)) {
                String key = blockKey(b.getLocation());
                if (activeRaidTntBlocks.containsKey(key)) {
                    String chainZone = activeRaidTntBlocks.remove(key);
                    targets.remove(b);
                    event.blockList().remove(b);
                    Location chainLoc = b.getLocation().clone().add(0.5, 0.0, 0.5);
                    clearRaidBlock(b);
                    TNTPrimed chainTnt = (TNTPrimed) b.getWorld().spawn(chainLoc, TNTPrimed.class);
                    chainTnt.setFuseTicks(15);
                    chainTnt.getPersistentDataContainer().set(raidTntKey, org.bukkit.persistence.PersistentDataType.BYTE, (byte) 1);
                    if (chainZone != null) {
                        chainTnt.getPersistentDataContainer().set(breachZoneKey, org.bukkit.persistence.PersistentDataType.STRING, chainZone);
                    }
                }
            }

            boolean damagedProtectedZone = false;
            for (Block b : targets) {
                PlacedPrivateBlock pb = getProtectingBlock(b.getLocation());
                if (pb == null) continue;

                event.blockList().remove(b);
                if (b.isLiquid() || getPlacedCoreAt(b.getLocation()) != null) continue;

                ActiveBreach targetBreach = activeBreaches.get(pb.id);
                if (targetBreach == null) continue;

                String matName = b.getType().name();
                if (PrivateRules.isRaidLootContainer(matName)) {
                    explodeRaidContainer(targetBreach, b);
                    damagedProtectedZone = true;
                } else if (PrivateRules.canTntDamageBlock(matName, false, true, true)) {
                    recordBreachedBlockWithPartners(targetBreach, b, true, false);
                    damagedProtectedZone = true;
                }
            }
            if (damagedProtectedZone) {
                event.setYield(0.0f);
            }
            return;
        }

        event.blockList().removeIf(b -> getProtectingBlock(b.getLocation()) != null
            || activeRaidTntBlocks.containsKey(blockKey(b.getLocation())));
    }

    @EventHandler(priority = EventPriority.NORMAL)
    public void onPrivateBlockExplode(BlockExplodeEvent event) {
        if (event.getBlock().getWorld().getName().equals("mine_world")) {
            event.blockList().clear();
            return;
        }
        event.blockList().removeIf(b -> getPlacedCoreAt(b.getLocation()) != null || getProtectingBlock(b.getLocation()) != null);
    }

    @EventHandler(priority = EventPriority.NORMAL, ignoreCancelled = true)
    public void onPrivateHangingBreakByEntity(HangingBreakByEntityEvent event) {
        PlacedPrivateBlock pb = getProtectingBlock(event.getEntity().getLocation());
        if (pb == null) return;

        Player actor = null;
        if (event.getRemover() instanceof Player p) {
            actor = p;
        } else if (event.getRemover() instanceof Projectile proj && proj.getShooter() instanceof Player p) {
            actor = p;
        }
        if (actor != null) {
            if (!isAuthenticated(actor) || !canAccessZone(actor.getUniqueId(), pb)) {
                event.setCancelled(true);
            }
            return;
        }
        if (event.getRemover() instanceof Creeper creeper) {
            UUID trigger = resolveCreeperTrigger(creeper);
            if (trigger == null || !canAccessZone(trigger, pb)) {
                event.setCancelled(true);
            }
        } else if (event.getRemover() instanceof TNTPrimed tnt) {
            UUID source = (tnt.getSource() instanceof Player p) ? p.getUniqueId() : null;
            if (source == null || !canAccessZone(source, pb)) {
                event.setCancelled(true);
            }
        }
    }

    @EventHandler(priority = EventPriority.NORMAL, ignoreCancelled = true)
    public void onPrivateArmorStandDamage(EntityDamageByEntityEvent event) {
        if (event.getEntity() instanceof ArmorStand || event.getEntity() instanceof ItemFrame) {
            PlacedPrivateBlock pb = getProtectingBlock(event.getEntity().getLocation());
            if (pb == null) return;

            Player actor = null;
            if (event.getDamager() instanceof Player p) {
                actor = p;
            } else if (event.getDamager() instanceof Projectile proj && proj.getShooter() instanceof Player p) {
                actor = p;
            }
            if (actor != null) {
                if (!isAuthenticated(actor) || !canAccessZone(actor.getUniqueId(), pb)) {
                    event.setCancelled(true);
                }
                return;
            }
            if (event.getDamager() instanceof Creeper creeper) {
                UUID trigger = resolveCreeperTrigger(creeper);
                if (trigger == null || !canAccessZone(trigger, pb)) {
                    event.setCancelled(true);
                }
            } else if (event.getDamager() instanceof TNTPrimed tnt) {
                UUID source = (tnt.getSource() instanceof Player p) ? p.getUniqueId() : null;
                if (source == null || !canAccessZone(source, pb)) {
                    event.setCancelled(true);
                }
            }
        }
    }

    @EventHandler(priority = EventPriority.NORMAL, ignoreCancelled = true)
    public void onPrivatePistonExtend(org.bukkit.event.block.BlockPistonExtendEvent event) {
        PlacedPrivateBlock originPb = getProtectingBlock(event.getBlock().getLocation());
        for (Block b : event.getBlocks()) {
            if (getPlacedCoreAt(b.getLocation()) != null) {
                event.setCancelled(true);
                return;
            }
            PlacedPrivateBlock srcPb = getProtectingBlock(b.getLocation());
            PlacedPrivateBlock dstPb = getProtectingBlock(b.getRelative(event.getDirection()).getLocation());
            if ((dstPb != null && (originPb == null || !dstPb.id.equals(originPb.id)))
                || (srcPb != null && (originPb == null || !srcPb.id.equals(originPb.id)))) {
                event.setCancelled(true);
                return;
            }
        }
        PlacedPrivateBlock headDst = getProtectingBlock(event.getBlock().getRelative(event.getDirection()).getLocation());
        if (headDst != null && (originPb == null || !headDst.id.equals(originPb.id))) {
            event.setCancelled(true);
        }
    }

    @EventHandler(priority = EventPriority.NORMAL, ignoreCancelled = true)
    public void onPrivatePistonRetract(org.bukkit.event.block.BlockPistonRetractEvent event) {
        PlacedPrivateBlock originPb = getProtectingBlock(event.getBlock().getLocation());
        for (Block b : event.getBlocks()) {
            if (getPlacedCoreAt(b.getLocation()) != null) {
                event.setCancelled(true);
                return;
            }
            PlacedPrivateBlock srcPb = getProtectingBlock(b.getLocation());
            PlacedPrivateBlock dstPb = getProtectingBlock(b.getRelative(event.getDirection()).getLocation());
            if ((dstPb != null && (originPb == null || !dstPb.id.equals(originPb.id)))
                || (srcPb != null && (originPb == null || !srcPb.id.equals(originPb.id)))) {
                event.setCancelled(true);
                return;
            }
        }
    }

    @EventHandler
    public void onPrivateGuiClose(org.bukkit.event.inventory.InventoryCloseEvent event) {
        activeCoreGuis.remove(event.getPlayer().getUniqueId());
        activeGuiClickedCores.remove(event.getPlayer().getUniqueId());
    }

    // --- Live Web & In-Game Chat Integration ---

    private final java.util.concurrent.ConcurrentLinkedQueue<ChatSyncItem> outgoingChatQueue = new java.util.concurrent.ConcurrentLinkedQueue<>();
    private final java.util.concurrent.ConcurrentLinkedQueue<DmSyncItem> outgoingDmQueue = new java.util.concurrent.ConcurrentLinkedQueue<>();
    final Map<UUID, String> lastDmPartner = new ConcurrentHashMap<>();
    volatile List<String> cachedOnlineAuthUuids = List.of();

    /** Chat waiting while the panel is down. Enough for a long outage, still bounded. */
    private static final int CHAT_QUEUE_LIMIT = 5000;

    private void tellCommand(Player player, String[] args) {
        if (args.length < 2) {
            player.sendMessage(languages.tr(player,
                "§b[ЛС] §7Использование: §f/tell <игрок> <сообщение> §7(или §f/msg§7, §f/w§7)",
                "§b[DM] §7Usage: §f/tell <player> <message> §7(or §f/msg§7, §f/w§7)"));
            return;
        }
        String targetName = args[0].trim();
        String message = String.join(" ", java.util.Arrays.copyOfRange(args, 1, args.length)).trim();
        dispatchPrivateMessage(player, targetName, message);
    }

    private void replyCommand(Player player, String[] args) {
        if (args.length < 1) {
            player.sendMessage(languages.tr(player,
                "§b[ЛС] §7Использование: §f/r <сообщение>",
                "§b[DM] §7Usage: §f/r <message>"));
            return;
        }
        String partner = lastDmPartner.get(player.getUniqueId());
        if (partner == null || partner.isBlank()) {
            player.sendMessage(languages.tr(player,
                "§c[ЛС] Вам ещё никто не писал личных сообщений.",
                "§c[DM] Nobody has sent you a direct message yet."));
            return;
        }
        String message = String.join(" ", args).trim();
        dispatchPrivateMessage(player, partner, message);
    }

    private Component replyHintButton(Player player) {
        return Component.text(languages.tr(player, " [Ответить]", " [Reply]"), NamedTextColor.YELLOW, TextDecoration.BOLD)
                .clickEvent(ClickEvent.suggestCommand("/r "))
                .hoverEvent(HoverEvent.showText(Component.text(
                    languages.tr(player, "Нажмите, чтобы ответить через /r", "Click to reply via /r"),
                    NamedTextColor.AQUA
                )));
    }

    private void dispatchPrivateMessage(Player sender, String targetName, String rawText) {
        String cleanText = DmRules.sanitizeMessage(rawText);
        if (!DmRules.isValidMessage(cleanText)) {
            if (cleanText.isEmpty()) {
                sender.sendMessage(languages.tr(sender,
                    "§c[ЛС] Сообщение не может быть пустым.",
                    "§c[DM] Message cannot be empty."));
            } else {
                sender.sendMessage(languages.tr(sender,
                    "§c[ЛС] Сообщение слишком длинное (макс. 256 символов).",
                    "§c[DM] Message is too long (max 256 chars)."));
            }
            return;
        }
        if (targetName.isEmpty() || targetName.length() > 64) {
            sender.sendMessage(languages.tr(sender,
                "§c[ЛС] Укажите корректное имя получателя.",
                "§c[DM] Please specify a valid recipient name."));
            return;
        }
        if (!DmRules.isValidTarget(sender.getName(), targetName)) {
            sender.sendMessage(languages.tr(sender,
                "§c[ЛС] Нельзя отправить сообщение самому себе.",
                "§c[DM] You cannot send a direct message to yourself."));
            return;
        }

        Player target = getServer().getPlayerExact(targetName);
        if (target == null) {
            for (Player online : getServer().getOnlinePlayers()) {
                if (online.getName().equalsIgnoreCase(targetName)) {
                    target = online;
                    break;
                }
            }
        }

        String resolvedRecipient = target != null ? target.getName() : targetName;
        if (target != null && isAuthenticated(target)) {
            Component toRecipient = Component.text("[", NamedTextColor.DARK_GRAY)
                .append(Component.text(languages.tr(target, "ЛС", "DM"), NamedTextColor.AQUA))
                .append(Component.text("] ", NamedTextColor.DARK_GRAY))
                .append(Component.text(sender.getName(), NamedTextColor.WHITE))
                .append(Component.text(languages.tr(target, " → Вы: ", " → You: "), NamedTextColor.GRAY))
                .append(Component.text(cleanText, NamedTextColor.AQUA))
                .append(replyHintButton(target));
            target.sendMessage(toRecipient);
            target.playSound(target.getLocation(), Sound.ENTITY_EXPERIENCE_ORB_PICKUP, 0.5f, 1.4f);
            lastDmPartner.put(target.getUniqueId(), sender.getName());

            Component toSender = Component.text("[", NamedTextColor.DARK_GRAY)
                .append(Component.text(languages.tr(sender, "ЛС", "DM"), NamedTextColor.AQUA))
                .append(Component.text("] ", NamedTextColor.DARK_GRAY))
                .append(Component.text(languages.tr(sender, "Вы → ", "You → ") + resolvedRecipient + ": ", NamedTextColor.GRAY))
                .append(Component.text(cleanText, NamedTextColor.WHITE));
            sender.sendMessage(toSender);
        } else {
            Component toSender = Component.text("[", NamedTextColor.DARK_GRAY)
                .append(Component.text(languages.tr(sender, "ЛС · Сайт", "DM · Web"), NamedTextColor.AQUA))
                .append(Component.text("] ", NamedTextColor.DARK_GRAY))
                .append(Component.text(languages.tr(sender, "Вы → ", "You → ") + resolvedRecipient + ": ", NamedTextColor.GRAY))
                .append(Component.text(cleanText, NamedTextColor.WHITE));
            sender.sendMessage(toSender);
        }

        lastDmPartner.put(sender.getUniqueId(), resolvedRecipient);
        if (outgoingDmQueue.size() < CHAT_QUEUE_LIMIT) {
            outgoingDmQueue.add(new DmSyncItem(UUID.randomUUID().toString(), sender.getName(), sender.getUniqueId().toString(), resolvedRecipient, cleanText));
        }
    }

    @EventHandler(priority = EventPriority.MONITOR, ignoreCancelled = true)
    public void onPlayerChat(io.papermc.paper.event.player.AsyncChatEvent event) {
        if (event.getPlayer() == null) return;
        String text = net.kyori.adventure.text.serializer.plain.PlainTextComponentSerializer.plainText().serialize(event.message()).trim();
        if (text.isEmpty() || text.length() > 256) return;
        String username = event.getPlayer().getName();
        String uuid = event.getPlayer().getUniqueId().toString();
        if (outgoingChatQueue.size() < CHAT_QUEUE_LIMIT) {
            outgoingChatQueue.add(new ChatSyncItem(UUID.randomUUID().toString(), username, uuid, text));
        }
    }

    private void syncChat() {
        if (internalBase == null || internalBase.isBlank() || serviceToken == null || serviceToken.isBlank()) return;
        List<ChatSyncItem> batch = new ArrayList<>();
        ChatSyncItem item;
        while (batch.size() < 50 && (item = outgoingChatQueue.poll()) != null) {
            batch.add(item);
        }
        List<DmSyncItem> dmBatch = new ArrayList<>();
        DmSyncItem dmItem;
        while (dmBatch.size() < 50 && (dmItem = outgoingDmQueue.poll()) != null) {
            dmBatch.add(dmItem);
        }

        com.google.gson.JsonObject root = new com.google.gson.JsonObject();
        com.google.gson.JsonArray incomingArr = new com.google.gson.JsonArray();
        for (ChatSyncItem c : batch) {
            com.google.gson.JsonObject obj = new com.google.gson.JsonObject();
            obj.addProperty("id", c.id());
            obj.addProperty("sender_name", c.senderName());
            obj.addProperty("uuid", c.uuid());
            obj.addProperty("text", c.text());
            incomingArr.add(obj);
        }
        root.add("incoming", incomingArr);

        com.google.gson.JsonArray onlineArr = new com.google.gson.JsonArray();
        for (String u : cachedOnlineAuthUuids) {
            onlineArr.add(u);
        }
        root.add("online_uuids", onlineArr);

        com.google.gson.JsonArray dmArr = new com.google.gson.JsonArray();
        for (DmSyncItem d : dmBatch) {
            com.google.gson.JsonObject obj = new com.google.gson.JsonObject();
            obj.addProperty("id", d.id());
            obj.addProperty("sender_name", d.senderName());
            obj.addProperty("sender_uuid", d.senderUuid());
            obj.addProperty("recipient_name", d.recipientName());
            obj.addProperty("text", d.text());
            dmArr.add(obj);
        }
        root.add("incoming_dms", dmArr);

        try {
            HttpResponse<String> response = post(internalBase + "/chat/sync", root.toString(), requestTimeout);
            if (response != null && response.statusCode() == 200) {
                com.google.gson.JsonObject resObj = com.google.gson.JsonParser.parseString(response.body()).getAsJsonObject();
                com.google.gson.JsonArray outgoingArr = resObj.has("outgoing") && resObj.get("outgoing").isJsonArray()
                    ? resObj.getAsJsonArray("outgoing") : new com.google.gson.JsonArray();
                com.google.gson.JsonArray outgoingDmsArr = resObj.has("outgoing_dms") && resObj.get("outgoing_dms").isJsonArray()
                    ? resObj.getAsJsonArray("outgoing_dms") : new com.google.gson.JsonArray();

                if (outgoingArr.size() > 0 || outgoingDmsArr.size() > 0) {
                    getServer().getScheduler().runTask(this, () -> {
                        for (com.google.gson.JsonElement el : outgoingArr) {
                            com.google.gson.JsonObject m = el.getAsJsonObject();
                            String senderName = m.get("sender_name").getAsString().replace("§", "").trim();
                            String text = m.get("text").getAsString().replace("§", "");
                            String src = (m.has("source") && !m.get("source").isJsonNull())
                                ? m.get("source").getAsString().trim().toLowerCase(Locale.ROOT)
                                : "";
                            String senderLower = senderName.toLowerCase(Locale.ROOT);
                            String badge = "Web";
                            net.kyori.adventure.text.format.TextColor badgeColor = NamedTextColor.AQUA;
                            if (senderLower.startsWith("[discord]") || "discord".equals(src)) {
                                badge = "Discord";
                                badgeColor = net.kyori.adventure.text.format.TextColor.color(0x5865F2);
                                if (senderLower.startsWith("[discord]")) {
                                    senderName = senderName.substring("[discord]".length()).trim();
                                }
                            } else if (senderLower.startsWith("[telegram]") || senderLower.startsWith("[tg]") || "telegram".equals(src)) {
                                badge = "Telegram";
                                badgeColor = net.kyori.adventure.text.format.TextColor.color(0x2AABEE);
                                if (senderLower.startsWith("[telegram]")) {
                                    senderName = senderName.substring("[telegram]".length()).trim();
                                } else if (senderLower.startsWith("[tg]")) {
                                    senderName = senderName.substring("[tg]".length()).trim();
                                }
                            }
                            Component comp = Component.text("[", NamedTextColor.DARK_GRAY)
                                .append(Component.text(badge, badgeColor))
                                .append(Component.text("] ", NamedTextColor.DARK_GRAY))
                                .append(Component.text(senderName, NamedTextColor.WHITE))
                                .append(Component.text(": ", NamedTextColor.GRAY))
                                .append(Component.text(text, NamedTextColor.WHITE));
                            getServer().broadcast(comp);
                        }

                        for (com.google.gson.JsonElement el : outgoingDmsArr) {
                            com.google.gson.JsonObject m = el.getAsJsonObject();
                            String senderName = m.get("sender_name").getAsString().replace("§", "").trim();
                            String text = m.get("text").getAsString().replace("§", "");
                            String src = (m.has("source") && !m.get("source").isJsonNull())
                                ? m.get("source").getAsString().trim().toLowerCase(Locale.ROOT)
                                : "";
                            String senderLower = senderName.toLowerCase(Locale.ROOT);
                            String dmBadge = "Web";
                            net.kyori.adventure.text.format.TextColor dmColor = NamedTextColor.AQUA;
                            if (senderLower.startsWith("[discord]") || "discord".equals(src)) {
                                dmBadge = "Discord";
                                dmColor = net.kyori.adventure.text.format.TextColor.color(0x5865F2);
                                if (senderLower.startsWith("[discord]")) {
                                    senderName = senderName.substring("[discord]".length()).trim();
                                }
                            } else if (senderLower.startsWith("[telegram]") || senderLower.startsWith("[tg]") || "telegram".equals(src)) {
                                dmBadge = "Telegram";
                                dmColor = net.kyori.adventure.text.format.TextColor.color(0x2AABEE);
                                if (senderLower.startsWith("[telegram]")) {
                                    senderName = senderName.substring("[telegram]".length()).trim();
                                } else if (senderLower.startsWith("[tg]")) {
                                    senderName = senderName.substring("[tg]".length()).trim();
                                }
                            }
                            com.google.gson.JsonArray recips = m.getAsJsonArray("recipient_uuids");
                            if (recips == null) continue;
                            for (com.google.gson.JsonElement rEl : recips) {
                                try {
                                    UUID recipUuid = UUID.fromString(rEl.getAsString());
                                    Player target = getServer().getPlayer(recipUuid);
                                    if (target != null && target.isOnline() && isAuthenticated(target)) {
                                        Component comp = Component.text("[", NamedTextColor.DARK_GRAY)
                                            .append(Component.text(languages.tr(target, "ЛС · " + dmBadge, "DM · " + dmBadge), dmColor))
                                            .append(Component.text("] ", NamedTextColor.DARK_GRAY))
                                            .append(Component.text(senderName, NamedTextColor.WHITE))
                                            .append(Component.text(languages.tr(target, " → Вы: ", " → You: "), NamedTextColor.GRAY))
                                            .append(Component.text(text, NamedTextColor.AQUA))
                                            .append(replyHintButton(target));
                                        target.sendMessage(comp);
                                        target.playSound(target.getLocation(), Sound.ENTITY_EXPERIENCE_ORB_PICKUP, 0.5f, 1.4f);
                                        lastDmPartner.put(recipUuid, senderName);
                                    }
                                } catch (IllegalArgumentException ignored) {}
                            }
                        }
                    });
                }
            } else {
                // Repeating is safe: the panel stores each id once.
                outgoingChatQueue.addAll(batch);
                outgoingDmQueue.addAll(dmBatch);
            }
        } catch (Exception e) {
            outgoingChatQueue.addAll(batch);
            outgoingDmQueue.addAll(dmBatch);
        }
    }

    private final ConcurrentLinkedQueue<String> adminConsoleLogQueue = new ConcurrentLinkedQueue<>();
    private final ConcurrentLinkedQueue<CommandResult> completedCommandsQueue = new ConcurrentLinkedQueue<>();
    private final Map<String, MuteInfo> activeMutes = new ConcurrentHashMap<>();
    private final Set<String> syncedMuteNames = ConcurrentHashMap.newKeySet();
    final Set<String> syncedBanNames = ConcurrentHashMap.newKeySet();
    private Handler adminLogHandler;
    private org.apache.logging.log4j.core.Appender adminLog4jAppender;
    private final List<String> commandOutputStream = new ArrayList<>();
    private volatile Thread commandOutputThread;
    private volatile boolean adminSyncStartedLogged;
    /** Actions already taken from the panel but not confirmed to it yet. The panel repeats
     *  an action until it is confirmed, so an id in here must not run a second time. */
    private final Set<String> receivedAdminActions = ConcurrentHashMap.newKeySet();
    private volatile String lastAdminSyncWarning = "";
    private volatile long lastAdminSyncWarningAt;

    /**
     * Nothing else reports a failing console/metrics sync: the dashboard simply stays
     * empty, so the operator cannot tell a dead panel from a rejected payload. Log the
     * reason, but at most once a minute per distinct reason so a down panel cannot
     * flood the server log.
     */
    private void warnAdminSync(String detail) {
        long now = System.currentTimeMillis();
        if (detail.equals(lastAdminSyncWarning) && now - lastAdminSyncWarningAt < 60_000L) return;
        lastAdminSyncWarning = detail;
        lastAdminSyncWarningAt = now;
        getLogger().warning("[Admin] Console and metrics sync failed: " + detail);
    }

    private void setupAdminLogCapture() {
        // Paper and its forks log through Log4j2. A handler on the JUL root logger only
        // ever sees what plugins log through java.util.logging, so the terminal showed
        // almost nothing; attach to Log4j2 instead, which carries the whole server
        // stream. The JUL handler stays as the fallback for a server without Log4j.
        if (!attachServerLogCapture()) {
            attachJulLogCapture();
        }
    }

    void queueAdminLog(String line) {
        if (line == null) return;
        String cleaned = stripAnsi(line).strip();
        if (cleaned.isEmpty()) return;
        while (adminConsoleLogQueue.size() >= 500) {
            adminConsoleLogQueue.poll();
        }
        adminConsoleLogQueue.offer(cleaned);
        maybeForwardGrimAlert(cleaned);
        maybeForwardMinerTrackAlert(cleaned);
    }

    private void maybeForwardGrimAlert(String line) {
        if (line == null || antiCheatAlertUrl.isBlank()) return;
        String lower = line.toLowerCase(Locale.ROOT);
        if (!(lower.contains("grim") && (lower.contains("failed ") || lower.contains("flagged ")))) {
            return;
        }
        // Ignore LinkBridge's own log echo and server startup errors/stacktraces.
        if (lower.contains("[anticheat]")
                || lower.contains("[error]")
                || lower.contains("exception")
                || lower.contains("brigadier")
                || lower.contains(".jar//")) {
            return;
        }
        String clean = line.replaceAll("§[0-9a-fk-orA-FK-OR]", "").trim();
        if (clean.length() > 220) clean = clean.substring(0, 220);
        // Extract player name heuristically from "Grim » <player> failed <check> (x<vl>) ..."
        java.util.regex.Matcher m = java.util.regex.Pattern
            .compile("([A-Za-z0-9_.]{2,17})\\s+(?:failed|flagged)\\s+([A-Za-z0-9_.-]+)(?:\\s*\\(?[x×]?(\\d+)\\)?)?", java.util.regex.Pattern.CASE_INSENSITIVE)
            .matcher(clean);
        if (!m.find()) {
            return;
        }
        String player = m.group(1);
        String check = m.group(2);
        int vl = 0;
        if (m.group(3) != null) {
            try { vl = Integer.parseInt(m.group(3)); } catch (NumberFormatException ignored) {}
        }
        reportAntiCheatAlertAsync(player, check, clean, "flag", vl);
    }

    private void maybeForwardMinerTrackAlert(String line) {
        if (line == null || antiCheatAlertUrl.isBlank()) return;
        String lower = line.toLowerCase(Locale.ROOT);
        if (lower.contains("[anticheat]")) return;
        if (!(lower.contains("minertrack")
                || lower.contains("x-ray проверку")
                || lower.contains("использование x-ray"))) {
            return;
        }
        String clean = line.replaceAll("§[0-9a-fk-orA-FK-OR]", "").trim();
        if (clean.length() > 220) clean = clean.substring(0, 220);
        java.util.regex.Matcher kickMatcher = java.util.regex.Pattern
            .compile("([A-Za-z0-9_.]{2,17})\\s+(?:был исключён|was kicked).*?x-ray", java.util.regex.Pattern.CASE_INSENSITIVE | java.util.regex.Pattern.UNICODE_CASE)
            .matcher(clean);
        if (kickMatcher.find()) {
            reportAntiCheatAlertAsync(kickMatcher.group(1), "MinerTrack/X-Ray", clean, "kick", 0);
            return;
        }
        java.util.regex.Matcher flagMatcher = java.util.regex.Pattern
            .compile("([A-Za-z0-9_.]{2,17})\\s+(?:не прошёл|failed)\\s+x-ray.*?vl[:\\s]*(\\d+)", java.util.regex.Pattern.CASE_INSENSITIVE | java.util.regex.Pattern.UNICODE_CASE)
            .matcher(clean);
        if (flagMatcher.find()) {
            int vl = 0;
            try { vl = Integer.parseInt(flagMatcher.group(2)); } catch (NumberFormatException ignored) {}
            reportAntiCheatAlertAsync(flagMatcher.group(1), "MinerTrack/X-Ray", clean, "flag", vl);
        }
    }

    void reportAntiCheatAlertAsync(String username, String checkName, String detail, String action, int vl) {
        if (antiCheatAlertUrl.isBlank() || serviceToken.isBlank() || serviceToken.contains("${")) {
            return;
        }
        String key = (username + ":" + checkName + ":" + action).toLowerCase(Locale.ROOT);
        long now = System.currentTimeMillis();
        // Always send kicks immediately; throttle repeated flags per player+check to 1 every 4s.
        if (!"kick".equalsIgnoreCase(action)) {
            Long last = antiCheatAlertCooldown.get(key);
            if (last != null && now - last < 4_000L) {
                return;
            }
            antiCheatAlertCooldown.put(key, now);
            if (antiCheatAlertCooldown.size() > 500) {
                antiCheatAlertCooldown.entrySet().removeIf(e -> now - e.getValue() > 30_000L);
            }
        }
        var body = new com.google.gson.JsonObject();
        body.addProperty("username", username);
        body.addProperty("check_name", checkName);
        body.addProperty("detail", detail == null ? "" : detail);
        body.addProperty("action", action == null ? "flag" : action);
        body.addProperty("vl", Math.max(0, vl));
        String payload = body.toString();
        getServer().getScheduler().runTaskAsynchronously(this, () -> post(antiCheatAlertUrl, payload, requestTimeout));
    }

    private static final java.util.regex.Pattern ANSI_ESCAPE =
        java.util.regex.Pattern.compile("\u001B\\[[;\\d]*m");

    /** The terminal renders plain text, so colour codes would only show up as noise. */
    private static String stripAnsi(String text) {
        return ANSI_ESCAPE.matcher(text).replaceAll("");
    }

    /**
     * Copies the server's own Log4j2 stream into the web console terminal. Everything
     * is guarded: a missing or unreadable logging backend must leave the game running
     * and simply fall back to the JUL handler.
     */
    private boolean attachServerLogCapture() {
        try {
            org.apache.logging.log4j.core.LoggerContext context =
                (org.apache.logging.log4j.core.LoggerContext) org.apache.logging.log4j.LogManager.getContext(false);
            org.apache.logging.log4j.core.config.Configuration config = context.getConfiguration();
            AdminConsoleAppender appender = new AdminConsoleAppender(this);
            appender.start();
            config.addAppender(appender);
            config.getRootLogger().addAppender(appender, org.apache.logging.log4j.Level.ALL, null);
            context.updateLoggers();
            adminLog4jAppender = appender;
            return true;
        } catch (Throwable error) {
            getLogger().warning("Could not attach the server log stream: " + error);
            return false;
        }
    }

    /** Lines a running dashboard command prints, collected on its own thread. */
    void captureCommandOutput(String message) {
        if (commandOutputThread != Thread.currentThread()) return;
        synchronized (commandOutputStream) {
            commandOutputStream.add(stripAnsi(message));
        }
    }

    private void attachJulLogCapture() {
        try {
            adminLogHandler = new Handler() {
                @Override
                public void publish(LogRecord record) {
                    if (record == null || record.getMessage() == null) return;
                    String msg = record.getMessage();
                    if (record.getParameters() != null && record.getParameters().length > 0 && msg.contains("{0}")) {
                        try {
                            msg = java.text.MessageFormat.format(msg, record.getParameters());
                        } catch (Exception ignored) {}
                    }
                    String level = record.getLevel() != null ? record.getLevel().getName() : "INFO";
                    queueAdminLog("[" + level + "] " + msg);
                    captureCommandOutput(msg);
                }

                @Override
                public void flush() {}

                @Override
                public void close() throws SecurityException {}
            };
            java.util.logging.Logger.getLogger("").addHandler(adminLogHandler);
        } catch (Exception e) {
            getLogger().warning("Could not attach admin console log handler: " + e.getMessage());
        }
    }

    private final Map<UUID, Long> lastChatMessageAt = new ConcurrentHashMap<>();
    private final Map<UUID, java.util.Deque<Long>> chatRecentMessages = new ConcurrentHashMap<>();
    private final Map<UUID, Integer> chatSpamStrikes = new ConcurrentHashMap<>();

    @EventHandler(priority = EventPriority.LOWEST)
    public void onPlayerChatModeration(io.papermc.paper.event.player.AsyncChatEvent event) {
        if (event.getPlayer() == null) return;
        Player player = event.getPlayer();
        if (staffMode.isStaffCharacter(player)) {
            if (vanishedStaff.contains(player.getUniqueId())) {
                event.setCancelled(true);
                player.sendMessage(languages.tr(player,
                    "§c[Staff] Вы находитесь в /vanish — чат заблокирован, чтобы не раскрыться. Используйте /vanish для выхода.",
                    "§c[Staff] Chat is blocked while in /vanish. Use /vanish to unhide first."));
                return;
            }
            boolean isAdm = "admin".equalsIgnoreCase(staffRanks.get(player.getUniqueId()));
            Component badge = net.kyori.adventure.text.minimessage.MiniMessage.miniMessage().deserialize(
                isAdm ? "<color:#ef4444><bold>[Admin]</bold></color> " : "<color:#38bdf8><bold>[Moder]</bold></color> "
            );
            event.renderer((source, sourceDisplayName, message, viewer) ->
                badge.append(sourceDisplayName)
                    .append(Component.text(": ", net.kyori.adventure.text.format.NamedTextColor.GRAY))
                    .append(message)
            );
            return;
        }
        String nameKey = player.getName().toLowerCase(Locale.ROOT);
        MuteInfo mute = activeMutes.get(nameKey);
        if (mute != null) {
            if (mute.expiresAt() > 0 && System.currentTimeMillis() > mute.expiresAt()) {
                activeMutes.remove(nameKey);
            } else {
                event.setCancelled(true);
                boolean en = Languages.isEnglish(languages.getPlayerLang(player));
                String timeLeft = mute.expiresAt() > 0
                    ? formatMuteDuration(mute.expiresAt() - System.currentTimeMillis(), en)
                    : (en ? "Permanent" : "Навсегда");
                player.sendMessage(Component.text(en
                    ? "§c[Moderation] You are muted (" + timeLeft + "). Reason: §f" + mute.reason()
                    : "§c[Модерация] Вы в муте (" + timeLeft + "). Причина: §f" + mute.reason()));
                return;
            }
        }
        if (syncedMuteNames.contains(nameKey)) {
            event.setCancelled(true);
            player.sendMessage(Component.text(languages.tr(player,
                "§c[Модерация] Вы сейчас в муте и не можете писать в чат.",
                "§c[Moderation] You are currently muted.")));
            return;
        }
        // --- Chat anti-spam: 1 msg / 2s + max 5 msgs / 12s (kick -> 5m -> 10m -> 20m...) ---
        {
            UUID uuid = player.getUniqueId();
            long now = System.currentTimeMillis();
            boolean en = Languages.isEnglish(languages.getPlayerLang(player));
            java.util.Deque<Long> recent = chatRecentMessages.computeIfAbsent(uuid, k -> new java.util.ArrayDeque<>());
            boolean burstViolation;
            long lastMs;
            synchronized (recent) {
                while (!recent.isEmpty() && now - recent.peekFirst() > 12_000L) {
                    recent.pollFirst();
                }
                lastMs = lastChatMessageAt.getOrDefault(uuid, 0L);
                recent.addLast(now);
                burstViolation = recent.size() >= 5;
                if (burstViolation) {
                    recent.clear();
                }
            }
            if (burstViolation) {
                event.setCancelled(true);
                int strikes = chatSpamStrikes.merge(uuid, 1, Integer::sum);
                if (strikes == 1) {
                    getServer().getScheduler().runTask(this, () -> {
                        if (player.isOnline()) {
                            player.kick(Component.text(en
                                ? "Spam detected (5+ messages in 12s). Next violation will result in a mute."
                                : "Обнаружен спам (5 сообщений за 12 сек). При повторе будет выдан мут."));
                        }
                    });
                } else {
                    long mult = 1L << Math.min(strikes - 2, 8);
                    long muteMs = Math.min(5L * 60_000L * mult, 24L * 60L * 60_000L);
                    String reason = en ? "Chat spam (auto-mute)" : "Спам в чате (автомут)";
                    activeMutes.put(nameKey, new MuteInfo(player.getName(), reason, now + muteMs));
                    String dur = formatMuteDuration(muteMs, en);
                    player.sendMessage(Component.text(en
                        ? "§c[Anti-Spam] You have been muted for §e" + dur + " §cfor repeated spam."
                        : "§c[Антиспам] Вы получили мут на §e" + dur + " §cза повторный спам."));
                }
                return;
            }
            if (lastMs > 0L && now - lastMs < 2_000L) {
                event.setCancelled(true);
                double waitSec = Math.max(0.1, (2_000L - (now - lastMs)) / 1000.0);
                String waitStr = String.format(Locale.ROOT, "%.1f", waitSec);
                hud.sendHudActionBar(player, AB_PRIO_DENY, 2000L, en
                    ? "§e[Chat] §7Slow mode: 1 message every 2s (wait " + waitStr + "s)"
                    : "§e[Чат] §7Лимит: 1 сообщение раз в 2 сек (ещё " + waitStr + "с)");
                return;
            }
            lastChatMessageAt.put(uuid, now);
        }
    }

    private static String formatMuteDuration(long millis) {
        return formatMuteDuration(millis, true);
    }

    private static String formatMuteDuration(long millis, boolean en) {
        if (millis <= 0) return en ? "0s" : "0с";
        long seconds = millis / 1000;
        long h = seconds / 3600;
        long m = (seconds % 3600) / 60;
        long s = seconds % 60;
        if (en) {
            if (h > 0) return String.format(Locale.ROOT, "%dh %dm %ds", h, m, s);
            if (m > 0) return String.format(Locale.ROOT, "%dm %ds", m, s);
            return String.format(Locale.ROOT, "%ds", s);
        }
        if (h > 0) return String.format(Locale.ROOT, "%dч %dм %dс", h, m, s);
        if (m > 0) return String.format(Locale.ROOT, "%dм %dс", m, s);
        return String.format(Locale.ROOT, "%dс", s);
    }

    private void syncAdmin() {
        if (internalBase == null || internalBase.isBlank() || serviceToken == null || serviceToken.isBlank()) {
            warnAdminSync("the panel address or service token is not configured");
            return;
        }
        if (!adminSyncStartedLogged) {
            adminSyncStartedLogged = true;
            getLogger().info("[Admin] Console and metrics sync started.");
        }

        // Collect TPS. The panel's dashboard draws the classic three windows, so send
        // those however many samples this fork exposes (Purpur reports four).
        double[] tpsArr = org.bukkit.Bukkit.getTPS();
        com.google.gson.JsonArray tpsJson = new com.google.gson.JsonArray();
        for (int i = 0; i < Math.min(3, tpsArr.length); i++) {
            tpsJson.add(Math.round(tpsArr[i] * 100.0) / 100.0);
        }

        // Collect RAM
        Runtime rt = Runtime.getRuntime();
        long totalMb = rt.totalMemory() / (1024 * 1024);
        long freeMb = rt.freeMemory() / (1024 * 1024);
        long maxMb = rt.maxMemory() / (1024 * 1024);
        long usedMb = Math.max(0, totalMb - freeMb);

        // Collect online players
        com.google.gson.JsonArray playersJson = new com.google.gson.JsonArray();
        for (Player p : getServer().getOnlinePlayers()) {
            Location loc = p.getLocation();
            com.google.gson.JsonObject pObj = new com.google.gson.JsonObject();
            pObj.addProperty("uuid", p.getUniqueId().toString());
            pObj.addProperty("username", p.getName());
            pObj.addProperty("ping", p.getPing());
            pObj.addProperty("world", loc.getWorld() != null ? loc.getWorld().getName() : "world");
            pObj.addProperty("x", loc.getBlockX());
            pObj.addProperty("y", loc.getBlockY());
            pObj.addProperty("z", loc.getBlockZ());
            pObj.addProperty("health", Math.round(p.getHealth() * 10.0) / 10.0);
            String pLower = p.getName().toLowerCase(Locale.ROOT);
            pObj.addProperty("is_muted", activeMutes.containsKey(pLower) || syncedMuteNames.contains(pLower));
            boolean isSleeping = p.isSleeping();
            pObj.addProperty("is_sleeping", isSleeping);
            String playerStatus = isSleeping ? "sleeping" : (p.isDead() || p.getHealth() <= 0.0 ? "dead" : "in_game");
            pObj.addProperty("status", playerStatus);
            pObj.addProperty("is_vanished", vanishedStaff.contains(p.getUniqueId()));
            pObj.addProperty("is_staff_char", staffMode.isStaffCharacter(p));
            playersJson.add(pObj);
        }

        // Drain console logs
        List<String> logBatch = new ArrayList<>();
        String logLine;
        while (logBatch.size() < 100 && (logLine = adminConsoleLogQueue.poll()) != null) {
            logBatch.add(logLine);
        }
        com.google.gson.JsonArray logsJson = new com.google.gson.JsonArray();
        for (String l : logBatch) {
            logsJson.add(l);
        }

        // Drain command results
        List<CommandResult> resultBatch = new ArrayList<>();
        CommandResult cr;
        while (resultBatch.size() < 25 && (cr = completedCommandsQueue.poll()) != null) {
            resultBatch.add(cr);
        }
        com.google.gson.JsonArray resultsJson = new com.google.gson.JsonArray();
        for (CommandResult r : resultBatch) {
            com.google.gson.JsonObject rObj = new com.google.gson.JsonObject();
            rObj.addProperty("request_id", r.requestId());
            rObj.addProperty("success", r.success());
            com.google.gson.JsonArray outArr = new com.google.gson.JsonArray();
            for (String out : r.output()) {
                outArr.add(out);
            }
            rObj.add("output", outArr);
            resultsJson.add(rObj);
        }

        com.google.gson.JsonObject root = new com.google.gson.JsonObject();
        root.add("tps", tpsJson);
        root.addProperty("ram_used_mb", usedMb);
        root.addProperty("ram_total_mb", totalMb);
        root.addProperty("ram_max_mb", maxMb);
        root.addProperty("server_version", getServer().getName() + " " + getServer().getMinecraftVersion());
        root.add("online_players", playersJson);
        root.add("console_logs", logsJson);
        root.add("command_results", resultsJson);
        List<String> confirming = List.copyOf(receivedAdminActions);
        com.google.gson.JsonArray receivedJson = new com.google.gson.JsonArray();
        confirming.forEach(receivedJson::add);
        root.add("received_ids", receivedJson);

        try {
            HttpResponse<String> response = post(internalBase + "/admin/sync", root.toString(), requestTimeout);
            if (response != null && response.statusCode() == 200) {
                com.google.gson.JsonObject resObj = com.google.gson.JsonParser.parseString(response.body()).getAsJsonObject();
                if (resObj.has("active_mutes") && resObj.get("active_mutes").isJsonArray()) {
                    Set<String> nextMutes = new HashSet<>();
                    for (com.google.gson.JsonElement el : resObj.getAsJsonArray("active_mutes")) {
                        nextMutes.add(el.getAsString().toLowerCase(Locale.ROOT));
                    }
                    syncedMuteNames.retainAll(nextMutes);
                    syncedMuteNames.addAll(nextMutes);
                }
                if (resObj.has("active_bans") && resObj.get("active_bans").isJsonArray()) {
                    Set<String> nextBans = new HashSet<>();
                    for (com.google.gson.JsonElement el : resObj.getAsJsonArray("active_bans")) {
                        nextBans.add(el.getAsString().toLowerCase(Locale.ROOT));
                    }
                    syncedBanNames.retainAll(nextBans);
                    syncedBanNames.addAll(nextBans);
                }
                if (resObj.has("player_prefixes") && resObj.get("player_prefixes").isJsonArray()) {
                    Map<String, PlayerPrefixInfo> nextPrefixes = new HashMap<>();
                    for (com.google.gson.JsonElement el : resObj.getAsJsonArray("player_prefixes")) {
                        if (!el.isJsonObject()) continue;
                        com.google.gson.JsonObject obj = el.getAsJsonObject();
                        String u = obj.has("username") ? obj.get("username").getAsString().toLowerCase(Locale.ROOT) : "";
                        String pfx = obj.has("prefix") ? obj.get("prefix").getAsString() : "";
                        String clr = obj.has("color") ? obj.get("color").getAsString() : "#38bdf8";
                        int prio = obj.has("priority") ? obj.get("priority").getAsInt() : 100;
                        if (!u.isEmpty() && !pfx.isEmpty()) {
                            nextPrefixes.put(u, new PlayerPrefixInfo(pfx, clr, prio));
                        }
                    }
                    playerPrefixes.keySet().retainAll(nextPrefixes.keySet());
                    playerPrefixes.putAll(nextPrefixes);
                }
                if (resObj.has("staff_characters") && resObj.get("staff_characters").isJsonArray()) {
                    Map<UUID, String> nextStaff = new HashMap<>();
                    for (com.google.gson.JsonElement el : resObj.getAsJsonArray("staff_characters")) {
                        if (!el.isJsonObject()) continue;
                        com.google.gson.JsonObject obj = el.getAsJsonObject();
                        if (!obj.has("uuid") || !obj.has("rank")) continue;
                        try {
                            UUID u = UUID.fromString(obj.get("uuid").getAsString().trim());
                            String rank = obj.get("rank").getAsString().trim().toLowerCase(Locale.ROOT);
                            if (rank.equals("admin") || rank.equals("moderator")) {
                                nextStaff.put(u, rank);
                            }
                        } catch (IllegalArgumentException ignored) {}
                    }
                    getServer().getScheduler().runTask(this, () -> staffMode.applySyncedStaffCharacters(nextStaff));
                }
                if (resObj.has("pending_commands") || resObj.has("pending_moderations")) {
                    com.google.gson.JsonArray commandsArr = resObj.has("pending_commands") ? resObj.getAsJsonArray("pending_commands") : new com.google.gson.JsonArray();
                    com.google.gson.JsonArray moderationsArr = resObj.has("pending_moderations") ? resObj.getAsJsonArray("pending_moderations") : new com.google.gson.JsonArray();

                    commandsArr.asList().removeIf(el -> !receivedAdminActions.add(el.getAsJsonObject().get("request_id").getAsString()));
                    moderationsArr.asList().removeIf(el -> !receivedAdminActions.add(el.getAsJsonObject().get("id").getAsString()));
                    // Confirmed by this accepted request: the panel no longer repeats them.
                    receivedAdminActions.removeAll(confirming);

                    if (commandsArr.size() > 0 || moderationsArr.size() > 0) {
                        getServer().getScheduler().runTask(this, () -> {
                            for (com.google.gson.JsonElement el : commandsArr) {
                                com.google.gson.JsonObject cmdObj = el.getAsJsonObject();
                                String reqId = cmdObj.get("request_id").getAsString();
                                String cmd = cmdObj.get("command").getAsString();
                                executeConsoleCommand(reqId, cmd);
                            }
                            for (com.google.gson.JsonElement el : moderationsArr) {
                                com.google.gson.JsonObject modObj = el.getAsJsonObject();
                                String modId = modObj.get("id").getAsString();
                                String action = modObj.get("action").getAsString();
                                String targetUser = modObj.get("target_username").getAsString();
                                String targetUuid = modObj.has("target_uuid") && !modObj.get("target_uuid").isJsonNull() ? modObj.get("target_uuid").getAsString() : null;
                                String reason = modObj.has("reason") ? modObj.get("reason").getAsString() : "";
                                Long durSec = modObj.has("duration_seconds") && !modObj.get("duration_seconds").isJsonNull() ? modObj.get("duration_seconds").getAsLong() : null;
                                executeModerationAction(modId, action, targetUuid, targetUser, reason, durSec);
                            }
                        });
                    }
                }
            } else {
                String detail = response == null
                    ? "the panel could not be reached"
                    : "the panel answered HTTP " + response.statusCode()
                        + (response.body() == null || response.body().isBlank() ? "" : ": " + abbreviate(response.body()))
                        // A rejected payload is only diagnosable next to what was sent.
                        + (response.statusCode() == 400 ? " | sent " + abbreviate(root.toString()) : "");
                warnAdminSync(detail);
                for (CommandResult r : resultBatch) {
                    completedCommandsQueue.offer(r);
                }
            }
        } catch (Exception e) {
            warnAdminSync("the payload could not be built or sent: " + e);
            for (CommandResult r : resultBatch) {
                completedCommandsQueue.offer(r);
            }
        }
    }

    private static String abbreviate(String text) {
        String single = text.replace('\n', ' ').strip();
        return single.length() <= 200 ? single : single.substring(0, 200) + "…";
    }

    /**
     * Runs a command the dashboard queued and collects what it printed. The console
     * sender is used as it is: a hand-made CommandSender breaks Bukkit's vanilla
     * wrappers ("Unhandled exception executing … in VanillaCommandWrapper") and
     * missed most output. Everything the command prints reaches the server log, and
     * the log capture keeps the lines emitted on this thread while it runs.
     */
    private void executeConsoleCommand(String requestId, String commandLine) {
        List<String> output = new ArrayList<>();
        if (ConsoleGuardRules.isOpGrantCommand(commandLine)) {
            output.add("Operator commands are disabled on this server.");
            completedCommandsQueue.offer(new CommandResult(requestId, output, false));
            return;
        }
        synchronized (commandOutputStream) {
            commandOutputStream.clear();
        }
        commandOutputThread = Thread.currentThread();
        boolean success;
        trustedConsoleDispatch = true;
        try {
            success = getServer().dispatchCommand(getServer().getConsoleSender(), commandLine);
        } catch (Exception e) {
            output.add("Error executing command: " + e);
            completedCommandsQueue.offer(new CommandResult(requestId, output, false));
            return;
        } finally {
            trustedConsoleDispatch = false;
            commandOutputThread = null;
        }
        synchronized (commandOutputStream) {
            output.addAll(commandOutputStream);
            commandOutputStream.clear();
        }
        if (output.isEmpty()) {
            output.add(success ? "Command executed." : "Command unknown or failed.");
        }
        completedCommandsQueue.offer(new CommandResult(requestId, output, success));
    }

    private void executeModerationAction(String id, String action, String targetUuid, String targetUsername, String reason, Long durationSeconds) {
        if (action == null || targetUsername == null) return;
        String cleanName = targetUsername.trim();
        String lowerName = cleanName.toLowerCase(Locale.ROOT);

        switch (action.toLowerCase(Locale.ROOT)) {
            case "kick" -> {
                Player p = getServer().getPlayerExact(cleanName);
                if (p != null && p.isOnline()) {
                    boolean en = Languages.isEnglish(languages.getPlayerLang(p));
                    String fallback = en ? "Kicked by administrator" : "Кикнут администратором";
                    p.kick(Component.text((en ? "§cKicked by Administrator:\n§f" : "§cКикнут администратором:\n§f") + (reason.isBlank() ? fallback : reason)));
                }
            }
            case "ban" -> {
                Date expires = (durationSeconds != null && durationSeconds > 0)
                    ? new Date(System.currentTimeMillis() + durationSeconds * 1000L)
                    : null;
                try {
                    getServer().getBanList(org.bukkit.BanList.Type.NAME).addBan(cleanName, reason, expires, "WebAdmin");
                } catch (Throwable t) {
                    trustedConsoleDispatch = true;
                    try {
                        getServer().dispatchCommand(getServer().getConsoleSender(), "ban " + cleanName + " " + reason);
                    } finally {
                        trustedConsoleDispatch = false;
                    }
                }
                Player p = getServer().getPlayerExact(cleanName);
                if (p != null && p.isOnline()) {
                    boolean en = Languages.isEnglish(languages.getPlayerLang(p));
                    String expStr = en
                        ? (expires != null ? " until " + expires : " permanently")
                        : (expires != null ? " до " + expires : " навсегда");
                    String fallback = en ? "Banned by administrator" : "Забанен администратором";
                    p.kick(Component.text((en ? "§cYou are banned" : "§cВы заблокированы") + expStr + "!\n§f" + (en ? "Reason: " : "Причина: ") + (reason.isBlank() ? fallback : reason)));
                }
            }
            case "unban" -> {
                try {
                    getServer().getBanList(org.bukkit.BanList.Type.NAME).pardon(cleanName);
                } catch (Throwable t) {
                    trustedConsoleDispatch = true;
                    try {
                        getServer().dispatchCommand(getServer().getConsoleSender(), "pardon " + cleanName);
                    } finally {
                        trustedConsoleDispatch = false;
                    }
                }
            }
            case "mute" -> {
                long expiresAt = (durationSeconds != null && durationSeconds > 0)
                    ? System.currentTimeMillis() + durationSeconds * 1000L
                    : 0L;
                activeMutes.put(lowerName, new MuteInfo(cleanName, reason, expiresAt));
                Player p = getServer().getPlayerExact(cleanName);
                if (p != null && p.isOnline()) {
                    boolean en = Languages.isEnglish(languages.getPlayerLang(p));
                    String durStr = en
                        ? (expiresAt > 0 ? (" for " + durationSeconds + "s") : " permanently")
                        : (expiresAt > 0 ? (" на " + durationSeconds + "с") : " навсегда");
                    p.sendMessage(Component.text((en ? "§c[Muted] You have been muted" : "§c[Мут] Вам выдан мут") + durStr + ". " + (en ? "Reason: §f" : "Причина: §f") + reason));
                }
            }
            case "unmute" -> {
                activeMutes.remove(lowerName);
                Player p = getServer().getPlayerExact(cleanName);
                if (p != null && p.isOnline()) {
                    p.sendMessage(Component.text(languages.tr(p,
                        "§a[Мут снят] Вы снова можете писать в чат.",
                        "§a[Unmuted] You have been unmuted.")));
                }
            }
        }
    }

    private final Map<UUID, UUID> playerToClanId = new ConcurrentHashMap<>();
    private final Map<UUID, ClanCacheEntry> clansById = new ConcurrentHashMap<>();
    private final Map<String, UUID> clanTagToId = new ConcurrentHashMap<>();

    public boolean isSameClan(UUID u1, UUID u2) {
        if (u1 == null || u2 == null) return false;
        UUID c1 = playerToClanId.get(u1);
        UUID c2 = playerToClanId.get(u2);
        return c1 != null && c1.equals(c2);
    }

    public boolean canAccessZone(UUID playerUuid, PlacedPrivateBlock pb) {
        if (pb == null) return true;
        PlacedPrivateBlock primary = pb.effectivePrimary();
        if (PrivateRules.canAccess(playerUuid, primary.ownerUuid, primary.members)) return true;
        for (PlacedPrivateBlock cand : placedPrivateBlocks.values()) {
            if (cand.placed && cand.effectivePrimary() == primary
                    && PrivateRules.canAccess(playerUuid, cand.ownerUuid, cand.members)) {
                return true;
            }
        }
        return isSameClan(playerUuid, primary.ownerUuid);
    }

    private void syncClans() {
        if (internalBase == null || internalBase.isBlank() || serviceToken == null || serviceToken.isBlank()) return;
        try {
            HttpResponse<String> resp = get(internalBase + "/clans/sync", requestTimeout);
            if (resp != null && resp.statusCode() == 200) {
                com.google.gson.JsonArray arr = com.google.gson.JsonParser.parseString(resp.body()).getAsJsonArray();
                Map<UUID, UUID> newPlayerClan = new HashMap<>();
                Map<UUID, ClanCacheEntry> newClans = new HashMap<>();
                Map<String, UUID> newTagToId = new HashMap<>();

                for (com.google.gson.JsonElement el : arr) {
                    com.google.gson.JsonObject c = el.getAsJsonObject();
                    UUID clanId = UUID.fromString(c.get("id").getAsString());
                    String tag = c.get("tag").getAsString();
                    String name = c.get("name").getAsString();
                    UUID leaderUuid = UUID.fromString(c.get("leader_uuid").getAsString());
                    long coins = c.get("coins").getAsLong();

                    ClanHome home = null;
                    if (c.has("home") && !c.get("home").isJsonNull()) {
                        var h = c.getAsJsonObject("home");
                        home = new ClanHome(
                            h.get("world").getAsString(),
                            h.get("x").getAsDouble(),
                            h.get("y").getAsDouble(),
                            h.get("z").getAsDouble(),
                            h.get("yaw").getAsFloat(),
                            h.get("pitch").getAsFloat()
                        );
                    }

                    Set<UUID> members = new HashSet<>();
                    if (c.has("members")) {
                        for (var m : c.getAsJsonArray("members")) {
                            UUID mUuid = UUID.fromString(m.getAsJsonObject().get("uuid").getAsString());
                            members.add(mUuid);
                            newPlayerClan.put(mUuid, clanId);
                        }
                    }

                    Set<String> allies = new HashSet<>();
                    if (c.has("allies")) {
                        for (var a : c.getAsJsonArray("allies")) allies.add(a.getAsString());
                    }
                    Set<String> truces = new HashSet<>();
                    if (c.has("truces")) {
                        for (var t : c.getAsJsonArray("truces")) truces.add(t.getAsString());
                    }
                    Set<String> wars = new HashSet<>();
                    if (c.has("wars")) {
                        for (var w : c.getAsJsonArray("wars")) wars.add(w.getAsString());
                    }

                    ClanCacheEntry entry = new ClanCacheEntry(
                        clanId, tag, name, leaderUuid, coins, home, members, allies, truces, wars
                    );
                    newClans.put(clanId, entry);
                    newTagToId.put(tag.toUpperCase(Locale.ROOT), clanId);
                }

                playerToClanId.clear();
                playerToClanId.putAll(newPlayerClan);
                clansById.clear();
                clansById.putAll(newClans);
                clanTagToId.clear();
                clanTagToId.putAll(newTagToId);
            }
        } catch (Exception e) {
            getLogger().warning("[Clan] Failed to sync clans: " + e.getMessage());
        }
    }

    private void handleClanCommand(Player player, String[] args) {
        boolean en = Languages.isEnglish(languages.getPlayerLang(player));
        if (args.length == 0 || args[0].equalsIgnoreCase("help")) {
            if (en) {
                player.sendMessage("§6§l==== [Clan & Factions Commands] ====");
                player.sendMessage("§e/clan create <tag> <name> §7- Create a new clan");
                player.sendMessage("§e/clan invite <player> §7- Invite an ally to your clan");
                player.sendMessage("§e/clan join <tag> §7- Accept an invitation and join a clan");
                player.sendMessage("§e/clan leave §7- Leave your current clan");
                player.sendMessage("§e/clan sethome §7- Set your clan's home point");
                player.sendMessage("§e/clan home §7- Teleport to your clan home");
                player.sendMessage("§e/clan bank [deposit|withdraw <amount>] §7- Clan treasury");
                player.sendMessage("§e/clan info [tag] §7- View clan members, allies and status");
                player.sendMessage("§e/clan ally|enemy|neutral <tag> §7- Set diplomatic relations");
                player.sendMessage("§e/clan disband §7- Disband your clan (Leader only)");
            } else {
                player.sendMessage("§6§l==== [Команды кланов] ====");
                player.sendMessage("§e/clan create <тег> <название> §7— Создать новый клан");
                player.sendMessage("§e/clan invite <игрок> §7— Пригласить игрока в клан");
                player.sendMessage("§e/clan join <тег> §7— Принять приглашение в клан");
                player.sendMessage("§e/clan leave §7— Покинуть текущий клан");
                player.sendMessage("§e/clan sethome §7— Установить точку дома клана");
                player.sendMessage("§e/clan home §7— Телепортироваться на базу клана");
                player.sendMessage("§e/clan bank [deposit|withdraw <сумма>] §7— Казна клана");
                player.sendMessage("§e/clan info [тег] §7— Участники, союзники и статус клана");
                player.sendMessage("§e/clan ally|enemy|neutral <тег> §7— Дипломатические отношения");
                player.sendMessage("§e/clan disband §7— Распустить клан (только лидер)");
            }
            return;
        }

        String sub = args[0].toLowerCase(Locale.ROOT);
        UUID playerUuid = player.getUniqueId();
        String playerName = player.getName();

        switch (sub) {
            case "create" -> {
                if (args.length < 3) {
                    player.sendMessage(en ? "§c[Clan] Usage: /clan create <TAG> <Name>" : "§c[Клан] Использование: /clan create <ТЕГ> <Название>");
                    return;
                }
                String tag = args[1].toUpperCase(Locale.ROOT);
                StringBuilder nameB = new StringBuilder();
                for (int i = 2; i < args.length; i++) {
                    if (i > 2) nameB.append(" ");
                    nameB.append(args[i]);
                }
                String name = nameB.toString();

                var body = new com.google.gson.JsonObject();
                body.addProperty("action", "create");
                body.addProperty("player_uuid", playerUuid.toString());
                body.addProperty("player_username", playerName);
                body.addProperty("tag", tag);
                body.addProperty("name", name);

                getServer().getScheduler().runTaskAsynchronously(this, () -> {
                    var resp = post(internalBase + "/clans/action", body.toString(), requestTimeout);
                    handleClanActionResponse(player, resp);
                    syncClans();
                });
            }

            case "invite" -> {
                if (args.length < 2) {
                    player.sendMessage(en ? "§c[Clan] Usage: /clan invite <player>" : "§c[Клан] Использование: /clan invite <игрок>");
                    return;
                }
                String target = args[1];
                var body = new com.google.gson.JsonObject();
                body.addProperty("action", "invite");
                body.addProperty("player_uuid", playerUuid.toString());
                body.addProperty("player_username", playerName);
                body.addProperty("target_username", target);

                getServer().getScheduler().runTaskAsynchronously(this, () -> {
                    var resp = post(internalBase + "/clans/action", body.toString(), requestTimeout);
                    handleClanActionResponse(player, resp);

                    boolean ok = false;
                    if (resp != null && resp.statusCode() == 200) {
                        try {
                            var json = com.google.gson.JsonParser.parseString(resp.body()).getAsJsonObject();
                            ok = json.has("success") && json.get("success").getAsBoolean();
                        } catch (Exception ignored) {}
                    }
                    if (!ok) return;

                    getServer().getScheduler().runTask(this, () -> {
                        Player targetPlayer = getServer().getPlayerExact(target);
                        if (targetPlayer != null && targetPlayer.isOnline()) {
                            UUID clanId = playerToClanId.get(playerUuid);
                            ClanCacheEntry c = clanId != null ? clansById.get(clanId) : null;
                            String tag = c != null ? c.tag() : "clan";
                            targetPlayer.sendMessage(Component.text(
                                String.format(Locale.ROOT,
                                    languages.tr(targetPlayer,
                                        "§6[Клан] §eВас пригласили в клан §b[%s]§e! Напишите §a/clan join %s§e или примите на сайте.",
                                        "§6[Clan] §eYou were invited to join §b[%s]§e! Type §a/clan join %s§e or accept on the website."),
                                    tag, tag)
                            ));
                            targetPlayer.playSound(targetPlayer.getLocation(), Sound.ENTITY_EXPERIENCE_ORB_PICKUP, 1.0f, 1.0f);
                        }
                    });
                });
            }

            case "join", "accept" -> {
                if (args.length < 2) {
                    player.sendMessage(en ? "§c[Clan] Usage: /clan join <TAG>" : "§c[Клан] Использование: /clan join <ТЕГ>");
                    return;
                }
                String tag = args[1].toUpperCase(Locale.ROOT);
                var body = new com.google.gson.JsonObject();
                body.addProperty("action", "join");
                body.addProperty("player_uuid", playerUuid.toString());
                body.addProperty("player_username", playerName);
                body.addProperty("target_tag", tag);

                getServer().getScheduler().runTaskAsynchronously(this, () -> {
                    var resp = post(internalBase + "/clans/action", body.toString(), requestTimeout);
                    handleClanActionResponse(player, resp);
                    syncClans();
                });
            }

            case "leave" -> {
                var body = new com.google.gson.JsonObject();
                body.addProperty("action", "leave");
                body.addProperty("player_uuid", playerUuid.toString());
                body.addProperty("player_username", playerName);

                getServer().getScheduler().runTaskAsynchronously(this, () -> {
                    var resp = post(internalBase + "/clans/action", body.toString(), requestTimeout);
                    handleClanActionResponse(player, resp);
                    syncClans();
                });
            }

            case "sethome" -> {
                Location loc = player.getLocation();
                if ("mine_world".equals(loc.getWorld().getName())) {
                    player.sendMessage(en ? "§c[Clan] You cannot set a clan home inside the Mining Dimension." : "§c[Клан] Нельзя устанавливать точку дома клана в измерении шахты.");
                    return;
                }
                var body = new com.google.gson.JsonObject();
                body.addProperty("action", "sethome");
                body.addProperty("player_uuid", playerUuid.toString());
                body.addProperty("player_username", playerName);
                body.addProperty("home_world", loc.getWorld().getName());
                body.addProperty("home_x", loc.getX());
                body.addProperty("home_y", loc.getY());
                body.addProperty("home_z", loc.getZ());
                body.addProperty("home_yaw", loc.getYaw());
                body.addProperty("home_pitch", loc.getPitch());

                getServer().getScheduler().runTaskAsynchronously(this, () -> {
                    var resp = post(internalBase + "/clans/action", body.toString(), requestTimeout);
                    handleClanActionResponse(player, resp);
                    syncClans();
                });
            }

            case "home" -> {
                if ("mine_world".equals(player.getWorld().getName())) {
                    player.sendMessage(en ? "§c[Clan] You cannot use /clan home inside the Mining Dimension. Leave first or use /mine leave." : "§c[Клан] Нельзя использовать /clan home в шахте. Сначала выйдите (/mine leave).");
                    return;
                }
                if (pvpCombat.isInPvpCombat(player)) {
                    player.sendMessage(en
                        ? "§c[Clan] You cannot teleport to clan home while in PvP combat!"
                        : "§c[Клан] Нельзя телепортироваться на базу клана в режиме PvP!");
                    return;
                }
                long lastCombat = lastCombatMillis.getOrDefault(playerUuid, 0L);
                long now = System.currentTimeMillis();
                if (now - lastCombat < 10_000L) {
                    long waitSec = (10_000L - (now - lastCombat) + 999) / 1000;
                    player.sendMessage(en
                        ? "§c[Clan] You cannot teleport to clan home while in combat! Wait " + waitSec + "s."
                        : "§c[Клан] Нельзя телепортироваться на базу клана во время боя! Подождите " + waitSec + " с.");
                    return;
                }
                if (activeTeleportWarmups.containsKey(playerUuid)) {
                    player.sendMessage(en ? "§e[Clan] You already have an active teleport warmup in progress." : "§e[Клан] У вас уже идёт отсчёт телепортации.");
                    return;
                }
                UUID clanId = playerToClanId.get(playerUuid);
                if (clanId == null) {
                    player.sendMessage(en ? "§c[Clan] You are not in a clan." : "§c[Клан] Вы не состоите в клане.");
                    return;
                }
                ClanCacheEntry clan = clansById.get(clanId);
                if (clan == null || clan.home() == null) {
                    player.sendMessage(en ? "§c[Clan] Your clan has not set a home point yet! Leaders can use /clan sethome." : "§c[Клан] Точка дома клана ещё не задана! Лидер может поставить её через /clan sethome.");
                    return;
                }
                ClanHome h = clan.home();
                if ("mine_world".equals(h.world())) {
                    player.sendMessage(en ? "§c[Clan] Invalid clan home world." : "§c[Клан] Некорректный мир точки дома клана.");
                    return;
                }
                World w = getServer().getWorld(h.world());
                if (w == null) {
                    player.sendMessage(en ? "§c[Clan] Home world is currently unavailable." : "§c[Клан] Мир базы клана сейчас недоступен.");
                    return;
                }
                Location targetLoc = new Location(w, h.x(), h.y(), h.z(), h.yaw(), h.pitch());
                player.sendMessage(en ? "§a[Clan] Teleporting to clan home..." : "§a[Клан] Телепортация на базу клана...");
                player.teleport(targetLoc);
                player.playSound(targetLoc, Sound.ITEM_CHORUS_FRUIT_TELEPORT, 1.0f, 1.0f);
                player.spawnParticle(Particle.PORTAL, targetLoc.clone().add(0, 1, 0), 30);
            }

            case "bank", "bal", "balance" -> {
                UUID clanId = playerToClanId.get(playerUuid);
                if (clanId == null) {
                    player.sendMessage(en ? "§c[Clan] You are not in a clan." : "§c[Клан] Вы не состоите в клане.");
                    return;
                }
                if (args.length >= 3 && (args[1].equalsIgnoreCase("deposit") || args[1].equalsIgnoreCase("withdraw"))) {
                    boolean isDeposit = args[1].equalsIgnoreCase("deposit");
                    long amount;
                    try {
                        amount = Long.parseLong(args[2].trim());
                    } catch (NumberFormatException e) {
                        player.sendMessage(en ? "§c[Clan] Please enter a valid number of coins." : "§c[Клан] Введите корректное число монет.");
                        return;
                    }
                    var body = new com.google.gson.JsonObject();
                    body.addProperty("action", isDeposit ? "deposit" : "withdraw");
                    body.addProperty("player_uuid", playerUuid.toString());
                    body.addProperty("player_username", playerName);
                    body.addProperty("amount", amount);

                    getServer().getScheduler().runTaskAsynchronously(this, () -> {
                        var resp = post(internalBase + "/clans/action", body.toString(), requestTimeout);
                        handleClanActionResponse(player, resp);
                        syncClans();
                    });
                    return;
                }
                ClanCacheEntry clan = clansById.get(clanId);
                if (clan != null) {
                    player.sendMessage(String.format(Locale.ROOT,
                        en ? "§6[Clan Bank] §eClan §b[%s] §eTreasury: §6%s coins§e. Use §a/clan bank deposit <amt> §eor §a/clan bank withdraw <amt>§e."
                           : "§6[Казна клана] §eКлан §b[%s]§e: §6%s монет§e. Используйте §a/clan bank deposit <сумма> §eили §a/clan bank withdraw <сумма>§e.",
                        clan.tag(), String.format(Locale.ROOT, "%,d", clan.coins())));
                } else {
                    player.sendMessage(en ? "§c[Clan] Clan information is refreshing, try again in a moment." : "§c[Клан] Данные клана обновляются, попробуйте через секунду.");
                }
            }

            case "info" -> {
                UUID targetClanId = null;
                if (args.length >= 2) {
                    targetClanId = clanTagToId.get(args[1].toUpperCase(Locale.ROOT));
                } else {
                    targetClanId = playerToClanId.get(playerUuid);
                }
                if (targetClanId == null) {
                    player.sendMessage(en ? "§c[Clan] Clan not found." : "§c[Клан] Клан не найден.");
                    return;
                }
                ClanCacheEntry clan = clansById.get(targetClanId);
                if (clan == null) {
                    player.sendMessage(en ? "§c[Clan] Clan not found." : "§c[Клан] Клан не найден.");
                    return;
                }
                player.sendMessage(String.format(Locale.ROOT, en ? "§6§l==== [Clan: [%s] %s] ====" : "§6§l==== [Клан: [%s] %s] ====", clan.tag(), clan.name()));
                player.sendMessage(String.format(Locale.ROOT,
                    en ? "§7Members: §f%d §7| Treasury: §6%s coins" : "§7Участников: §f%d §7| Казна: §6%s монет",
                    clan.members().size(), String.format(Locale.ROOT, "%,d", clan.coins())));
                player.sendMessage(String.format(Locale.ROOT,
                    en ? "§7Home: %s" : "§7Дом клана: %s",
                    clan.home() != null ? (en ? "§aSet" : "§aУстановлен") : (en ? "§cNone" : "§cНе задан")));
                if (!clan.allies().isEmpty()) player.sendMessage((en ? "§aAllies: §f" : "§aСоюзники: §f") + String.join(", ", clan.allies()));
                if (!clan.wars().isEmpty()) player.sendMessage((en ? "§cWars: §f" : "§cВойны: §f") + String.join(", ", clan.wars()));
                if (!clan.truces().isEmpty()) player.sendMessage((en ? "§bTruces: §f" : "§bПеремирия: §f") + String.join(", ", clan.truces()));
            }

            case "ally", "enemy", "war", "neutral", "truce" -> {
                if (args.length < 2) {
                    player.sendMessage(en ? "§c[Clan] Usage: /clan " + sub + " <TAG>" : "§c[Клан] Использование: /clan " + sub + " <ТЕГ>");
                    return;
                }
                String relStatus = (sub.equals("enemy") || sub.equals("war")) ? "war" : sub;
                String targetTag = args[1].toUpperCase(Locale.ROOT);

                var body = new com.google.gson.JsonObject();
                body.addProperty("action", "relation");
                body.addProperty("player_uuid", playerUuid.toString());
                body.addProperty("player_username", playerName);
                body.addProperty("target_tag", targetTag);
                body.addProperty("status", relStatus);

                getServer().getScheduler().runTaskAsynchronously(this, () -> {
                    var resp = post(internalBase + "/clans/action", body.toString(), requestTimeout);
                    handleClanActionResponse(player, resp);
                    syncClans();
                });
            }

            case "disband" -> {
                var body = new com.google.gson.JsonObject();
                body.addProperty("action", "disband");
                body.addProperty("player_uuid", playerUuid.toString());
                body.addProperty("player_username", playerName);

                getServer().getScheduler().runTaskAsynchronously(this, () -> {
                    var resp = post(internalBase + "/clans/action", body.toString(), requestTimeout);
                    handleClanActionResponse(player, resp);
                    syncClans();
                });
            }

            default -> player.sendMessage(en ? "§c[Clan] Unknown subcommand. Type §e/clan help§c." : "§c[Клан] Неизвестная подкоманда. Введите §e/clan help§c.");
        }
    }

    private void handleClanActionResponse(Player player, HttpResponse<String> resp) {
        if (resp != null && resp.statusCode() == 200) {
            try {
                var json = com.google.gson.JsonParser.parseString(resp.body()).getAsJsonObject();
                boolean success = json.has("success") && json.get("success").getAsBoolean();
                String msg = json.has("message") ? json.get("message").getAsString() : "";
                getServer().getScheduler().runTask(this, () -> {
                    if (!player.isOnline()) return;
                    player.sendMessage((success ? "§a" : "§c") + msg);
                    if (success) player.playSound(player.getLocation(), Sound.ENTITY_EXPERIENCE_ORB_PICKUP, 1.0f, 1.0f);
                });
            } catch (Exception e) {
                getServer().getScheduler().runTask(this, () -> {
                    if (player.isOnline()) player.sendMessage(languages.tr(player, "§c[Клан] Ошибка разбора ответа сервера.", "§c[Clan] Error parsing server response."));
                });
            }
        } else {
            getServer().getScheduler().runTask(this, () -> {
                if (player.isOnline()) player.sendMessage(languages.tr(player, "§c[Клан] Не удалось связаться с сервером.", "§c[Clan] Failed to communicate with server."));
            });
        }
    }

    private void reportTerritoryAlertAsync(UUID uuid, String kind, String title, String message, int blockIndex, String world, int x, int y, int z, String actor) {
        if (internalBase == null || internalBase.isBlank() || serviceToken == null || serviceToken.isBlank()) return;
        var body = new com.google.gson.JsonObject();
        body.addProperty("uuid", uuid.toString());
        body.addProperty("kind", kind);
        body.addProperty("title", title);
        body.addProperty("message", message);
        body.addProperty("block_index", blockIndex);
        body.addProperty("world", world);
        body.addProperty("x", x);
        body.addProperty("y", y);
        body.addProperty("z", z);
        if (actor != null && !actor.isBlank()) {
            body.addProperty("actor", actor.replace("§", "").trim());
        }
        getServer().getScheduler().runTaskAsynchronously(this, () -> {
            try {
                post(internalBase + "/territory/alert", body.toString(), requestTimeout);
            } catch (Exception e) {
                getLogger().warning("Failed to report territory alert: " + e.getMessage());
            }
        });
    }
}
