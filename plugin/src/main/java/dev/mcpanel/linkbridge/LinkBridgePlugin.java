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
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Locale;
import java.util.Map;
import java.util.Set;
import java.util.UUID;
import java.util.concurrent.ConcurrentHashMap;
import java.util.concurrent.CopyOnWriteArrayList;
import java.util.logging.Handler;
import org.bukkit.Sound;
import org.bukkit.Location;
import org.bukkit.NamespacedKey;
import org.bukkit.World;
import org.bukkit.block.data.type.Bed;
import org.bukkit.command.Command;
import org.bukkit.command.CommandExecutor;
import org.bukkit.command.CommandSender;
import org.bukkit.entity.Player;
import org.bukkit.event.Listener;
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
    final WebMap webMap = new WebMap(this);
    final SpawnArea spawnArea = new SpawnArea(this);
    final Teleports teleports = new Teleports(this);
    final Holograms holograms = new Holograms(this);
    final WinterVillage winterVillage = new WinterVillage(this);
    final Chat chat = new Chat(this);
    final AdminConsole adminConsole = new AdminConsole(this);
    final Clans clans = new Clans(this);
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
    final GameProgress gameProgress = new GameProgress(this);
    final Languages languages = new Languages(this);
    final HelpMenu helpMenu = new HelpMenu(this);
    final ServerMenu serverMenu = new ServerMenu(this);
    final MineOres mineOres = new MineOres(this);
    final HeadMoney headMoney = new HeadMoney(this);
    final MineLandings mineLandings = new MineLandings(this);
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
    String antiCheatAlertUrl = "";
    String authResetsPendingUrl = "";
    String authResetsAckUrl = "";
    long reportCooldownMillis;
    boolean spawnProtectionEnabled = false;
    boolean spawnPvpArenaEnabled = false;
    int spawnArenaMinX, spawnArenaMaxX, spawnArenaMinY, spawnArenaMaxY, spawnArenaMinZ, spawnArenaMaxZ;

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
        if (getCommand("cc") != null) {
            getCommand("cc").setExecutor(this);
            getCommand("cc").setTabCompleter((sender, command, alias, args) -> List.of());
        }
        if (getCommand("balance") != null) {
            getCommand("balance").setExecutor(this);
            getCommand("balance").setTabCompleter((sender, command, alias, args) -> List.of());
        }
        if (getCommand("crack") != null) {
            getCommand("crack").setExecutor(this);
            getCommand("crack").setTabCompleter((sender, command, alias, args) -> {
                if (args.length != 1) return List.of();
                String prefix = args[0].toLowerCase(java.util.Locale.ROOT);
                java.util.List<String> names = new java.util.ArrayList<>();
                Player viewer = sender instanceof Player p ? p : null;
                for (Player online : getServer().getOnlinePlayers()) {
                    if (viewer != null && !staffMode.mayKnowOnline(viewer, online)) continue;
                    String name = online.getName();
                    if (name.toLowerCase(java.util.Locale.ROOT).startsWith(prefix)) {
                        names.add(name);
                    }
                }
                return names;
            });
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
                            && staffMode.mayKnowOnline(player, online)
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
        if (getCommand("help") != null) {
            getCommand("help").setTabCompleter((sender, command, alias, args) -> args.length == 1
                ? HelpMenu.topicIds().stream().filter(topic -> topic.startsWith(args[0].toLowerCase(Locale.ROOT))).toList()
                : List.of());
        }
        getServer().getPluginManager().registerEvents(this, this);
        getServer().getPluginManager().registerEvents(spawnArea, this);
        getServer().getPluginManager().registerEvents(chat, this);
        getServer().getPluginManager().registerEvents(adminConsole, this);
        getServer().getPluginManager().registerEvents(raids, this);
        getServer().getPluginManager().registerEvents(privateGuard, this);
        getServer().getPluginManager().registerEvents(questLog, this);
        getServer().getPluginManager().registerEvents(menus, this);
        getServer().getPluginManager().registerEvents(economy, this);
        getServer().getPluginManager().registerEvents(mining, this);
        getServer().getPluginManager().registerEvents(mineOres, this);
        getServer().getPluginManager().registerEvents(headMoney, this);
        getServer().getPluginManager().registerEvents(bankMenu, this);
        getServer().getPluginManager().registerEvents(marketMenu, this);
        getServer().getPluginManager().registerEvents(mailbox, this);
        getServer().getPluginManager().registerEvents(accounts, this);
        getServer().getPluginManager().registerEvents(statistics, this);
        getServer().getPluginManager().registerEvents(pvpCombat, this);
        getServer().getPluginManager().registerEvents(staffMode, this);
        getServer().getPluginManager().registerEvents(new EndPortalGuard(this), this);
        getServer().getScheduler().runTaskTimerAsynchronously(this, this::syncSkins, 40L, 100L);
        getServer().getScheduler().runTaskTimerAsynchronously(this, clans::syncClans, 50L, 200L);

        economy.initializeEconomy();
        economy.initializeEconomyServices();
        shopPurchases.loadPendingPurchases();
        privateBlocks.initializePrivateAndMining();
        spawnArea.setupOverworldBorder();
        winterVillage.buildWinterVillageSpawnIfNeeded();
        spawnArea.setSpawnToHighestPointIfNeeded();
        spawnArea.startSpawnWeatherTask();
        teleports.startShrekMouthPortalTask();
        holograms.spawnLocalizedHolograms();
        spawnArea.disableLocatorBarInAllWorlds();
        pvpCombat.enforceOpAllowlist();
        webMap.initBlueMapIntegration();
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
            .runTaskTimerAsynchronously(this, chat::syncChat, 20L, 20L);
        getServer().getScheduler()
            .runTaskTimerAsynchronously(this, reportCommands::pollReportNotifications, 300L, 300L);
        getServer().getScheduler()
            .runTaskTimerAsynchronously(this, accounts::pollAuthPasswordResets, 100L, 100L);
        adminConsole.setupAdminLogCapture();
        mining.loadDestroyedPickaxes();
        scoreboardOffKey = new NamespacedKey(this, "scoreboard_off");
        actionBarOffKey = new NamespacedKey(this, "actionbar_off");
        playerLangKey = new NamespacedKey(this, "player_lang");
        staffActiveKey = new NamespacedKey(this, "staff_active");
        staffDemoteResetKey = new NamespacedKey(this, "staff_demote_reset");
        getServer().getScheduler().runTaskTimerAsynchronously(this, this::refreshServerRules, 1L, 20L * 60L);
        getServer().getScheduler()
            .runTaskTimerAsynchronously(this, adminConsole::syncAdmin, 25L, 25L);
        getServer().getScheduler()
            .runTaskTimer(this, hud::updateTabList, 10L, 20L);
        getServer().getScheduler()
            .runTaskTimer(this, hud::animatePrefixes, 15L, 4L);
        getServer().getScheduler()
            .runTaskTimerAsynchronously(this, gameProgress::sync, 200L, 400L);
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
        holograms.removeLocalizedHolograms();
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

        if (command.getName().equalsIgnoreCase("cc")) {
            clans.sendClanChat(player, String.join(" ", args));
            return true;
        }
        if (command.getName().equalsIgnoreCase("crack")) {
            if (args.length < 1 || args[0].isBlank()) {
                hud.notice(player, languages.tr(player,
                    "§eИспользование: §f/crack <игрок>",
                    "§eUsage: §f/crack <player>"));
                return true;
            }
            long now = System.currentTimeMillis();
            long next = crackCooldownUntil.getOrDefault(player.getUniqueId(), 0L);
            if (now < next) {
                long secs = Math.max(1L, (next - now + 999L) / 1000L);
                hud.notice(player, languages.tr(player,
                    "§eПодождите §f" + secs + " с§e перед повторным /crack.",
                    "§eWait §f" + secs + "s§e before using /crack again."));
                return true;
            }
            Player target = getServer().getPlayerExact(args[0]);
            if (target == null || !target.isOnline() || !staffMode.mayKnowOnline(player, target)) {
                hud.notice(player, languages.tr(player,
                    "§cИгрок §f" + args[0] + "§c не в сети.",
                    "§cPlayer §f" + args[0] + "§c is not online."));
                return true;
            }
            crackCooldownUntil.put(player.getUniqueId(), now + CRACK_COOLDOWN_MS);
            String actorName = player.getName();
            String targetName = target.getName();
            for (Player viewer : getServer().getOnlinePlayers()) {
                viewer.sendMessage(languages.tr(viewer,
                    "§e" + actorName + " §fпощекотал яйца §e" + targetName + "§f!",
                    "§e" + actorName + " §fcracked §e" + targetName + "'s §fballs!"));
            }
            return true;
        }
        if (command.getName().equalsIgnoreCase("rtp")) {
            if (!teleports.checkCombatAndCooldown(player, rtpCooldownUntil, RTP_COOLDOWN_MS, "RTP")) {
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
                hud.notice(player, languages.tr(player, "§c[RTP] Основной мир не найден.", "§c[RTP] Overworld not found."));
                return true;
            }
            boolean far = args.length >= 1 && args[0].equalsIgnoreCase("far");
            final org.bukkit.World targetWorld = overworld;
            teleports.startTeleportWarmup(player, far ? "RTP Far" : "RTP", () -> {
                rtpCooldownUntil.put(player.getUniqueId(), System.currentTimeMillis() + RTP_COOLDOWN_MS);
                if (far) {
                    hud.notice(player, languages.tr(player, "§b[RTP] §7Ищу безопасную точку за пределами карты (1100–4800 блоков)...", "§b[RTP] §7Searching for a safe spot outside the map (1100-4800 blocks)..."));
                    teleports.teleportRandom(player, targetWorld, 1100.0, 4800.0, 10);
                } else {
                    hud.notice(player, languages.tr(player, "§b[RTP] §7Ищу безопасную точку в пределах карты (200–950 блоков)...", "§b[RTP] §7Searching for a safe spot inside the map (200-950 blocks)..."));
                    teleports.teleportRandom(player, targetWorld, 200.0, 950.0, 10);
                }
            });
            return true;
        }
        if (command.getName().equalsIgnoreCase("spawn")) {
            if (!teleports.checkCombatAndCooldown(player, spawnBedCooldownUntil, 60_000L, languages.tr(player, "Спавн/Кровать", "Spawn/Bed"))) {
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
                hud.notice(player, languages.tr(player, "§c[Спавн] Мир спавна не найден.", "§c[Spawn] Spawn world not found."));
                return true;
            }
            org.bukkit.Location spawn = overworld.getSpawnLocation().clone();
            spawn.setX(spawn.getBlockX() + 0.5);
            spawn.setZ(spawn.getBlockZ() + 0.5);
            teleports.startTeleportWarmup(player, languages.tr(player, "спавн", "spawn"), () -> {
                org.bukkit.Location origin = player.getLocation().clone();
                boolean canReturn = origin.getWorld() != null
                    && !spawnArea.isInSpawnZone(origin.getWorld(), origin.getBlockX(), origin.getBlockZ())
                    && !"mine_world".equals(origin.getWorld().getName());
                spawnBedCooldownUntil.put(player.getUniqueId(), System.currentTimeMillis() + 60_000L);
                player.teleport(spawn);
                if (canReturn) {
                    spawnBackLocations.put(player.getUniqueId(), origin);
                }
                player.playSound(spawn, org.bukkit.Sound.ENTITY_ENDERMAN_TELEPORT, 0.8f, 1.1f);
                hud.notice(player, canReturn
                    ? languages.tr(player,
                        "§b[Спавн] §7Вы на спавне. Вернуться обратно: §f/back",
                        "§b[Spawn] §7You are at spawn. Go back with §f/back")
                    : languages.tr(player, "§b[Спавн] §7Вы телепортированы на спавн.", "§b[Spawn] §7Teleported to spawn."));
            });
            return true;
        }
        if (command.getName().equalsIgnoreCase("back")) {
            UUID backId = player.getUniqueId();
            if (pvpCombat.isInPvpCombat(player)) {
                hud.notice(player, languages.tr(player,
                    "§c[Назад] §7Нельзя телепортироваться в режиме PvP!",
                    "§c[Back] §7You cannot teleport while in PvP combat!"));
                return true;
            }
            if (!spawnArea.isInSpawnZone(player.getWorld(), player.getLocation().getBlockX(), player.getLocation().getBlockZ())) {
                spawnBackLocations.remove(backId);
                hud.notice(player, languages.tr(player,
                    "§e[Назад] §7Команда /back работает только пока вы на спавне после /spawn.",
                    "§e[Back] §7/back only works while you are still at spawn after /spawn."));
                return true;
            }
            org.bukkit.Location saved = spawnBackLocations.get(backId);
            if (saved == null || saved.getWorld() == null) {
                spawnBackLocations.remove(backId);
                hud.notice(player, languages.tr(player,
                    "§e[Назад] §7Некуда возвращаться — сначала используйте /spawn из мира.",
                    "§e[Back] §7No previous location saved — use /spawn from outside spawn first."));
                return true;
            }
            final org.bukkit.Location backTarget = saved.clone();
            teleports.startTeleportWarmup(player, languages.tr(player, "прежнюю точку", "previous location"), () -> {
                if (!player.isOnline() || pvpCombat.isInPvpCombat(player)) {
                    return;
                }
                if (!spawnArea.isInSpawnZone(player.getWorld(), player.getLocation().getBlockX(), player.getLocation().getBlockZ())) {
                    spawnBackLocations.remove(backId);
                    hud.notice(player, languages.tr(player,
                        "§e[Назад] §7Вы покинули спавн — возврат отменён.",
                        "§e[Back] §7You left spawn — return cancelled."));
                    return;
                }
                spawnBackLocations.remove(backId);
                player.teleport(backTarget);
                player.playSound(backTarget, org.bukkit.Sound.ENTITY_ENDERMAN_TELEPORT, 0.8f, 1.0f);
                hud.notice(player, languages.tr(player,
                    "§a[Назад] §7Вы вернулись на прежнюю точку.",
                    "§a[Back] §7Returned to your previous location."));
            });
            return true;
        }
        if (command.getName().equalsIgnoreCase("bed")) {
            if (!teleports.checkCombatAndCooldown(player, spawnBedCooldownUntil, 60_000L, languages.tr(player, "Спавн/Кровать", "Spawn/Bed"))) {
                return true;
            }
            org.bukkit.Location respawn = player.getRespawnLocation();
            if (respawn == null || respawn.getWorld() == null) {
                hud.notice(player, languages.tr(player,
                    "§e[Кровать] §7Точки возрождения нет: поспите в кровати или зарядите якорь.",
                    "§e[Bed] §7No respawn point: sleep in a bed or charge a respawn anchor."));
                return true;
            }
            org.bukkit.Location target = respawn.clone();
            teleports.startTeleportWarmup(player, languages.tr(player, "кровать", "bed"), () -> {
                spawnBedCooldownUntil.put(player.getUniqueId(), System.currentTimeMillis() + 60_000L);
                player.teleport(target);
                player.playSound(target, org.bukkit.Sound.ENTITY_ENDERMAN_TELEPORT, 0.8f, 1.0f);
                hud.notice(player, languages.tr(player, "§a[Кровать] §7Вы телепортированы к точке возрождения.", "§a[Bed] §7Teleported to your respawn point."));
            });
            return true;
        }
        if (command.getName().equalsIgnoreCase("help")) {
            helpMenu.helpCommand(player, args);
            return true;
        }
        if (command.getName().equalsIgnoreCase("menu")) {
            serverMenu.open(player);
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
                hud.notice(player, languages.tr(player, "§e[Услуги] Подождите пару секунд и повторите.", "[Economy] Wait a few seconds and try again."));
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
                hud.notice(player, languages.tr(player, "§e[Квесты] Подождите пару секунд и повторите.", "[Quests] Wait a few seconds and try again."));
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
            chat.tellCommand(player, args);
            return true;
        }
        if (command.getName().equalsIgnoreCase("reply")) {
            chat.replyCommand(player, args);
            return true;
        }
        if (command.getName().equalsIgnoreCase("sell")) {
            if (!accounts.allowAttempt(player.getUniqueId())) {
                hud.notice(player, languages.tr(player, "§e[Маркет] Подождите пару секунд и повторите.", "[Market] Wait a few seconds and try again."));
                return true;
            }
            marketMenu.sellCommand(player, args);
            return true;
        }
        if (command.getName().equalsIgnoreCase("market") || command.getName().equalsIgnoreCase("ah")) {
            if (!accounts.allowAttempt(player.getUniqueId())) {
                hud.notice(player, languages.tr(player, "§e[Маркет] Подождите пару секунд и повторите.", "[Market] Wait a few seconds and try again."));
                return true;
            }
            marketMenu.marketCommand(player, args);
            return true;
        }
        if (command.getName().equalsIgnoreCase("ps") || command.getName().equalsIgnoreCase("private") || command.getName().equalsIgnoreCase("protection")) {
            if (!accounts.allowAttempt(player.getUniqueId())) {
                hud.notice(player, languages.tr(player, "§e[Приват] Подождите пару секунд и повторите.", "[Private] Wait a few seconds and try again."));
                return true;
            }
            privateCommands.psCommand(player, args);
            return true;
        }
        if (command.getName().equalsIgnoreCase("home")) {
            if (!accounts.allowAttempt(player.getUniqueId())) {
                hud.notice(player, languages.tr(player, "§e[Приват] Подождите пару секунд и повторите.", "[Private] Wait a few seconds and try again."));
                return true;
            }
            String targetIndex = (args.length >= 1) ? args[0] : "1";
            privateCommands.psCommand(player, new String[]{"tp", targetIndex});
            return true;
        }
        if (command.getName().equalsIgnoreCase("mine")) {
            if (!accounts.allowAttempt(player.getUniqueId())) {
                hud.notice(player, languages.tr(player, "§e[Шахта] Подождите пару секунд и повторите.", "[Mine] Wait a few seconds and try again."));
                return true;
            }
            mining.mineCommand(player, args);
            return true;
        }
        if (command.getName().equalsIgnoreCase("minershop")) {
            if (!accounts.allowAttempt(player.getUniqueId())) {
                hud.notice(player, languages.tr(player, "§e[Шахта] Подождите пару секунд и повторите.", "[Miners] Wait a few seconds and try again."));
                return true;
            }
            mining.minershopCommand(player, args);
            return true;
        }
        if (command.getName().equalsIgnoreCase("raid")) {
            if (!accounts.allowAttempt(player.getUniqueId())) {
                hud.notice(player, languages.tr(player, "§e[Рейд] Подождите пару секунд и повторите.", "[Raid] Wait a few seconds and try again."));
                return true;
            }
            raidShop.raidCommand(player, args);
            return true;
        }
        if (command.getName().equalsIgnoreCase("mail")) {
            if (!accounts.allowAttempt(player.getUniqueId())) {
                hud.notice(player, languages.tr(player, "§e[Почта] Подождите пару секунд и повторите.", "[Mail] Wait a few seconds and try again."));
                return true;
            }
            mailbox.handleMailCommand(player, args);
            return true;
        }
        if (command.getName().equalsIgnoreCase("clan") || command.getName().equalsIgnoreCase("f") || command.getName().equalsIgnoreCase("faction") || command.getName().equalsIgnoreCase("clans")) {
            if (!accounts.allowAttempt(player.getUniqueId())) {
                hud.notice(player, languages.tr(player, "§e[Кланы] Подождите пару секунд и повторите.", "[Clan] Wait a few seconds and try again."));
                return true;
            }
            clans.handleClanCommand(player, args);
            return true;
        }
        if (command.getName().equalsIgnoreCase("bank") || command.getName().equalsIgnoreCase("ebank") || command.getName().equalsIgnoreCase("webbank")) {
            if (!accounts.allowAttempt(player.getUniqueId())) {
                hud.notice(player, languages.tr(player, "§e[Веб-банк] Подождите пару секунд и повторите.", "[Bank] Wait a few seconds and try again."));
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
            hud.notice(player, languages.tr(player,
                "§e[Привязка] Слишком много попыток. Подождите пару секунд и повторите.",
                PREFIX + "Too many attempts. Wait a few seconds and try again."));
            return true;
        }

        String uuidText = uuid.toString();
        String username = player.getName();

        hud.notice(player, languages.tr(player,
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
    final java.util.Map<java.util.UUID, Long> shrekPortalCooldowns =
            new java.util.concurrent.ConcurrentHashMap<>();
    private static final long CRACK_COOLDOWN_MS = 5_000L;
    private final java.util.Map<java.util.UUID, Long> crackCooldownUntil =
            new java.util.concurrent.ConcurrentHashMap<>();

    /** Shared by /rtp, /rtp far, and the Shrek mouth portal. */
    static final long RTP_COOLDOWN_MS = 10 * 60_000L;
    final java.util.Map<java.util.UUID, Long> rtpCooldownUntil =
            new java.util.concurrent.ConcurrentHashMap<>();
    private final java.util.Map<java.util.UUID, Long> spawnBedCooldownUntil =
            new java.util.concurrent.ConcurrentHashMap<>();
    final java.util.Map<java.util.UUID, org.bukkit.Location> spawnBackLocations =
            new java.util.concurrent.ConcurrentHashMap<>();
    final java.util.Map<java.util.UUID, org.bukkit.scheduler.BukkitTask> activeWarmups =
            new java.util.concurrent.ConcurrentHashMap<>();
    final Map<String, PlayerPrefixInfo> playerPrefixes = new ConcurrentHashMap<>();
    NamespacedKey scoreboardOffKey;
    NamespacedKey actionBarOffKey;
    final Set<UUID> actionBarDisabled = ConcurrentHashMap.newKeySet();
    final Map<UUID, ActionBarEntry> activeActionBars = new ConcurrentHashMap<>();
    static final int AB_PRIO_ZONE = 2;
    static final int AB_PRIO_DENY = 3;
    static final int AB_PRIO_CRITICAL = 4;
    NamespacedKey playerLangKey;
    final Map<UUID, String> playerLanguage = new ConcurrentHashMap<>();
    final Map<UUID, org.bukkit.scoreboard.Scoreboard> playerScoreboards = new ConcurrentHashMap<>();
    final Map<UUID, Long> cachedBalances = new ConcurrentHashMap<>();
    final Set<UUID> scoreboardDisabled = ConcurrentHashMap.newKeySet();
    final Map<UUID, String> lastDmPartner = new ConcurrentHashMap<>();
    volatile List<String> cachedOnlineAuthUuids = List.of();
    final Set<String> syncedBanNames = ConcurrentHashMap.newKeySet();
    Handler adminLogHandler;
    org.apache.logging.log4j.core.Appender adminLog4jAppender;

}
