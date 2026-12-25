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
import org.bukkit.Sound;
import org.bukkit.Location;
import org.bukkit.Material;
import org.bukkit.NamespacedKey;
import org.bukkit.Particle;
import org.bukkit.World;
import org.bukkit.block.Block;
import org.bukkit.block.data.type.Bed;
import org.bukkit.command.Command;
import org.bukkit.command.CommandExecutor;
import org.bukkit.command.CommandSender;
import org.bukkit.event.player.PlayerInteractEvent;
import org.bukkit.entity.Player;
import org.bukkit.entity.Projectile;
import org.bukkit.event.EventHandler;
import org.bukkit.event.EventPriority;
import org.bukkit.event.Listener;
import org.bukkit.event.block.BlockBreakEvent;
import org.bukkit.event.block.BlockBurnEvent;
import org.bukkit.event.block.BlockExplodeEvent;
import org.bukkit.event.block.BlockFromToEvent;
import org.bukkit.event.block.BlockIgniteEvent;
import org.bukkit.event.block.BlockPlaceEvent;
import org.bukkit.event.entity.EntityDamageByEntityEvent;
import org.bukkit.event.entity.EntityDamageEvent;
import org.bukkit.event.entity.EntityExplodeEvent;
import org.bukkit.event.entity.PlayerDeathEvent;
import org.bukkit.event.player.PlayerBucketEmptyEvent;
import org.bukkit.event.player.PlayerBucketFillEvent;
import org.bukkit.event.player.PlayerMoveEvent;
import org.bukkit.event.player.PlayerQuitEvent;
import org.bukkit.event.world.WorldLoadEvent;
import org.bukkit.plugin.java.JavaPlugin;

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
    final PrivateBlocks privateBlocks = new PrivateBlocks(this);
    final PrivateCommands privateCommands = new PrivateCommands(this);
    final Raids raids = new Raids(this);
    final CoreMenu coreMenu = new CoreMenu(this);
    final PrivateGuard privateGuard = new PrivateGuard(this);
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
        getServer().getPluginManager().registerEvents(raids, this);
        getServer().getPluginManager().registerEvents(privateGuard, this);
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
        privateBlocks.initializePrivateAndMining();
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
            raids.reconstructBreachedZone(breach, true);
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
            privateCommands.psCommand(player, args);
            return true;
        }
        if (command.getName().equalsIgnoreCase("home")) {
            if (!accounts.allowAttempt(player.getUniqueId())) {
                player.sendMessage(languages.tr(player, "§e[Приват] Подождите пару секунд и повторите.", "[Private] Wait a few seconds and try again."));
                return true;
            }
            String targetIndex = (args.length >= 1) ? args[0] : "1";
            privateCommands.psCommand(player, new String[]{"tp", targetIndex});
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
    final Map<String, PlacedPrivateBlock> placedPrivateBlocks = new ConcurrentHashMap<>();
    final Map<String, OwnedPrivateMeta> ownedPrivateBlocks = new ConcurrentHashMap<>();
    volatile boolean privateOwnershipLoaded = false;
    final Map<UUID, Long> activeMineExpeditions = new ConcurrentHashMap<>();
    final Map<UUID, Location> mineReturnLocations = new ConcurrentHashMap<>();
    final Map<UUID, net.kyori.adventure.bossbar.BossBar> expeditionBossBars = new ConcurrentHashMap<>();
    final Map<Location, RegeneratingOreNode> regeneratingNodes = new ConcurrentHashMap<>();
    final Map<UUID, PlacedPrivateBlock> activeCoreGuis = new ConcurrentHashMap<>();
    final Map<UUID, PlacedPrivateBlock> activeGuiClickedCores = new ConcurrentHashMap<>();
    final Map<String, ActiveBreach> activeBreaches = new ConcurrentHashMap<>();
    final List<PrimedCharge> primedCharges = new CopyOnWriteArrayList<>();
    NamespacedKey creeperTriggerKey;
    NamespacedKey raidTntKey;
    NamespacedKey breachZoneKey;
    final Map<String, String> activeRaidTntBlocks = new ConcurrentHashMap<>();
    final Map<UUID, org.bukkit.scheduler.BukkitTask> activeTeleportWarmups = new ConcurrentHashMap<>();
    final Map<UUID, Long> teleportCooldowns = new ConcurrentHashMap<>();
    final Map<UUID, Long> lastCombatMillis = new ConcurrentHashMap<>();

    volatile boolean pluginShuttingDown = false;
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
                boolean inPrivate = privateBlocks.getProtectingBlock(dest) != null;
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
            PlacedPrivateBlock nowZone = privateBlocks.getProtectingBlock(to);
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

    void cancelTeleportWarmup(Player player, String reason) {
        org.bukkit.scheduler.BukkitTask task = activeTeleportWarmups.remove(player.getUniqueId());
        if (task != null) {
            task.cancel();
            player.sendMessage(languages.tr(player, "§c[Приват] ", "§c[Private] ") + reason);
            player.playSound(player.getLocation(), Sound.ENTITY_ITEM_BREAK, 1.0f, 0.8f);
        }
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
}
