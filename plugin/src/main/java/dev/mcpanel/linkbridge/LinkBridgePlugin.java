package dev.mcpanel.linkbridge;

import fr.xephi.authme.api.v3.AuthMeApi;
import fr.xephi.authme.events.LoginEvent;
import fr.xephi.authme.events.RegisterEvent;
import java.io.InputStream;
import java.io.DataInputStream;
import java.io.DataOutputStream;
import java.io.ByteArrayInputStream;
import java.io.ByteArrayOutputStream;
import java.security.MessageDigest;
import java.util.TreeMap;
import java.util.HexFormat;
import java.util.zip.GZIPInputStream;
import java.util.zip.GZIPOutputStream;
import java.net.URI;
import java.net.http.HttpClient;
import java.net.http.HttpRequest;
import java.net.http.HttpResponse;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;
import java.nio.file.StandardCopyOption;
import java.nio.file.StandardOpenOption;
import java.io.IOException;
import java.time.Duration;
import java.util.ArrayList;
import java.util.HashMap;
import java.util.LinkedHashMap;
import java.util.Comparator;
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
import java.util.concurrent.atomic.AtomicLong;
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
import org.bukkit.block.ShulkerBox;
import org.bukkit.block.data.Bisected;
import org.bukkit.block.data.Directional;
import org.bukkit.block.data.type.Bed;
import org.bukkit.block.data.type.Door;
import org.bukkit.command.Command;
import org.bukkit.command.CommandExecutor;
import org.bukkit.command.CommandSender;
import org.bukkit.event.player.PlayerInteractEvent;
import org.bukkit.enchantments.Enchantment;
import org.bukkit.entity.ArmorStand;
import org.bukkit.entity.Creeper;
import org.bukkit.entity.EnderPearl;
import org.bukkit.entity.Entity;
import org.bukkit.entity.ItemFrame;
import org.bukkit.entity.LivingEntity;
import org.bukkit.entity.Player;
import org.bukkit.entity.Projectile;
import org.bukkit.entity.TNTPrimed;
import org.bukkit.entity.Tameable;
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
import org.bukkit.event.enchantment.EnchantItemEvent;
import org.bukkit.event.entity.EntityBreedEvent;
import org.bukkit.event.entity.EntityChangeBlockEvent;
import org.bukkit.event.entity.EntityDamageByEntityEvent;
import org.bukkit.event.entity.EntityDamageEvent;
import org.bukkit.event.entity.EntityDeathEvent;
import org.bukkit.event.entity.EntityExplodeEvent;
import org.bukkit.event.entity.EntityInteractEvent;
import org.bukkit.event.entity.EntityPickupItemEvent;
import org.bukkit.event.entity.EntityTargetLivingEntityEvent;
import org.bukkit.event.entity.EntityToggleGlideEvent;
import org.bukkit.event.entity.PlayerDeathEvent;
import org.bukkit.event.entity.ProjectileLaunchEvent;
import org.bukkit.event.hanging.HangingBreakByEntityEvent;
import org.bukkit.event.inventory.CraftItemEvent;
import org.bukkit.event.inventory.InventoryClickEvent;
import org.bukkit.event.inventory.InventoryDragEvent;
import org.bukkit.event.inventory.InventoryMoveItemEvent;
import org.bukkit.event.inventory.InventoryOpenEvent;
import org.bukkit.event.inventory.InventoryType;
import org.bukkit.event.player.AsyncPlayerPreLoginEvent;
import org.bukkit.event.player.PlayerAdvancementDoneEvent;
import org.bukkit.event.player.PlayerBedEnterEvent;
import org.bukkit.event.player.PlayerBedLeaveEvent;
import org.bukkit.event.player.PlayerBucketEmptyEvent;
import org.bukkit.event.player.PlayerBucketFillEvent;
import org.bukkit.event.player.PlayerCommandPreprocessEvent;
import org.bukkit.event.player.PlayerDropItemEvent;
import org.bukkit.event.player.PlayerFishEvent;
import org.bukkit.event.player.PlayerInteractEntityEvent;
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
import org.bukkit.event.player.PlayerPortalEvent;
import org.bukkit.event.player.PlayerQuitEvent;
import org.bukkit.event.player.PlayerJoinEvent;
import org.bukkit.event.player.PlayerGameModeChangeEvent;
import org.bukkit.event.player.PlayerChangedWorldEvent;
import org.bukkit.event.player.PlayerRespawnEvent;
import org.bukkit.permissions.PermissionAttachment;
import com.destroystokyo.paper.event.server.PaperServerListPingEvent;
import org.bukkit.event.world.WorldLoadEvent;
import org.bukkit.inventory.Inventory;
import org.bukkit.inventory.InventoryHolder;
import org.bukkit.inventory.ItemStack;
import org.bukkit.inventory.ItemFlag;
import org.bukkit.inventory.PlayerInventory;
import org.bukkit.inventory.meta.BlockStateMeta;
import org.bukkit.inventory.meta.BundleMeta;
import org.bukkit.inventory.meta.Damageable;
import org.bukkit.inventory.meta.EnchantmentStorageMeta;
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

    private static final String PREFIX = "[Link] ";
    private static final String REPORT_PREFIX = "[Reports] ";
    private static final int REPORT_SUBJECT_MAX = 120;
    private static final int REPORT_BODY_MAX = 4000;

    /** Ten server ticks: how often play time is sampled into the counters. */
    private static final long PLAY_TICK_TICKS = 200L;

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

    /** Player UUID to the epoch millisecond of their last /website attempt. */
    private final Map<UUID, Long> lastAttempt = new ConcurrentHashMap<>();

    /** The latest inventory snapshot the panel accepted, per player UUID. */
    private final Map<UUID, String> inventoryAccepted = new ConcurrentHashMap<>();
    /** Epoch millisecond of the last accepted inventory snapshot, per player UUID. */
    private final Map<UUID, Long> inventoryAcceptedAt = new ConcurrentHashMap<>();
    /** Snapshots waiting for the panel; the newest body per UUID wins. */
    private final Map<UUID, String> inventoryPending = new ConcurrentHashMap<>();
    /** Item keys whose texture the panel has (or will never have) accepted. */
    private final Set<String> iconsAccepted = ConcurrentHashMap.newKeySet();
    /** Item keys queued for a texture upload; failures re-queue on the next sample. */
    private final Set<String> iconsQueued = ConcurrentHashMap.newKeySet();
    private final Object iconUploadLock = new Object();

    /** Players who entered a bed and have not left it yet, for the sleep counter. */
    private final Set<UUID> sleeping = ConcurrentHashMap.newKeySet();

    /** Cumulative activity measured since the plugin started, per player UUID. */
    private final Map<UUID, Counters> totals = new ConcurrentHashMap<>();
    /** Deltas already accepted by the panel, per player UUID. */
    private final Map<UUID, Counters> reported = new ConcurrentHashMap<>();
    /** Names seen from a Player object; a quit flush may run after the player is offline. */
    private final Map<UUID, String> names = new ConcurrentHashMap<>();

    /**
     * One lock for "compute deltas, send, mark as reported". Two flushes (the
     * timer and a player quitting) must never report the same activity twice,
     * so the whole round trip is serialized here.
     */
    private final Object flushLock = new Object();

    private HttpClient http;
    private String claimUrl = "";
    private String staffLinkUrl = "";
    private final Map<UUID, String> staffRanks = new ConcurrentHashMap<>();
    private final Set<UUID> vanishedStaff = ConcurrentHashMap.newKeySet();
    private final Map<UUID, PermissionAttachment> staffAttachments = new ConcurrentHashMap<>();
    private NamespacedKey staffActiveKey;
    private NamespacedKey staffDemoteResetKey;
    private String statusUrl = "";
    private String emailUrl = "";
    private String localeUrl = "";
    private String localeSetUrl = "";
    private String statsUrl = "";
    private String marketplaceUrl = "";
    private String marketplaceListingsUrl = "";
    private String marketplaceBuyUrl = "";
    private String marketplaceCancelUrl = "";
    private String balanceUrl = "";
    private String skinsSyncUrl = "";
    private String skinsReportUrl = "";
    private String inventoryUrl = "";
    private String inventoryDeletesUrl = "";
    private final java.util.concurrent.atomic.AtomicBoolean inventoryFlushRunning = new java.util.concurrent.atomic.AtomicBoolean();
    private String iconsUrl = "";
    private String bankStatusUrl = "";
    private String bankActionUrl = "";
    private final java.util.concurrent.atomic.AtomicBoolean skinSyncRunning = new java.util.concurrent.atomic.AtomicBoolean();
    private String pendingBody;
    private List<Delta> pendingBatch = List.of();
    private Path outbox;
    private String panelUrl = "";
    private String serviceToken = "";
    private long cooldownMillis;
    private long statsReportSeconds;
    private long inventoryReportSeconds;
    private Duration requestTimeout = Duration.ofSeconds(10);
    private long lastTickAt = 0;
    private String reportsUrl = "";
    private String reportsMineUrl = "";
    private String reportNotifPendingUrl = "";
    private String reportNotifAckUrl = "";
    private String reportsReplyUrl = "";
    private String authResetsPendingUrl = "";
    private String authResetsAckUrl = "";
    /** Player UUID to the epoch millisecond of their last /report send. */
    private final Map<UUID, Long> lastReport = new ConcurrentHashMap<>();
    private long reportCooldownMillis;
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
        getServer().getScheduler().runTaskTimerAsynchronously(this, this::pollMailNotifications, 100L, 200L);
        if (getCommand("inspect") != null) {
            getCommand("inspect").setExecutor(this);
            getCommand("inspect").setTabCompleter((sender, command, alias, args) -> {
                if (!(sender instanceof Player player) || !isAuthenticated(player) || !player.hasPermission("linkbridge.inspect")) return List.of();
                if (args.length == 1) {
                    String prefix = args[0].toLowerCase(Locale.ROOT);
                    boolean viewerStaff = isStaffCharacter(player);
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
        getServer().getScheduler().runTaskTimerAsynchronously(this, this::syncSkins, 40L, 100L);
        getServer().getScheduler().runTaskTimerAsynchronously(this, this::syncClans, 50L, 200L);

        initializeEconomy();
        initializeEconomyServices();
        initializePrivateAndMining();
        setupOverworldBorder();
        buildWinterVillageSpawnIfNeeded();
        setSpawnToHighestPointIfNeeded();
        startSpawnWeatherTask();
        startShrekMouthPortalTask();
        spawnLocalizedHolograms();
        disableLocatorBarInAllWorlds();
        enforceOpAllowlist();
        initBlueMapIntegration();
        lastTickAt = System.currentTimeMillis();
        getServer().getScheduler()
            .runTaskTimerAsynchronously(this, this::tickPlayTime, PLAY_TICK_TICKS, PLAY_TICK_TICKS);
        getServer().getScheduler()
            .runTaskTimerAsynchronously(this, () -> flush(null, requestTimeout),
                statsReportSeconds * 20L, statsReportSeconds * 20L);
        // Bukkit inventories may only be read on the server thread, so the
        // sampler runs there; the actual HTTP work happens off-thread.
        getServer().getScheduler()
            .runTaskTimer(this, this::snapshotInventories, 100L, 100L);
        getServer().getScheduler()
            .runTaskTimerAsynchronously(this, this::flushInventories, 200L, 200L);
        if (!iconsUrl.isBlank()) {
            getServer().getScheduler()
                .runTaskLaterAsynchronously(this, this::seedBundledIcons, 60L);
        }
        getServer().getScheduler()
            .runTaskTimerAsynchronously(this, this::syncChat, 20L, 20L);
        getServer().getScheduler()
            .runTaskTimerAsynchronously(this, this::pollReportNotifications, 300L, 300L);
        getServer().getScheduler()
            .runTaskTimerAsynchronously(this, this::pollAuthPasswordResets, 100L, 100L);
        setupAdminLogCapture();
        scoreboardOffKey = new NamespacedKey(this, "scoreboard_off");
        playerLangKey = new NamespacedKey(this, "player_lang");
        staffActiveKey = new NamespacedKey(this, "staff_active");
        staffDemoteResetKey = new NamespacedKey(this, "staff_demote_reset");
        getServer().getScheduler()
            .runTaskTimerAsynchronously(this, this::syncAdmin, 25L, 25L);
        getServer().getScheduler()
            .runTaskTimer(this, this::updateTabList, 10L, 3L);
        getServer().getScheduler()
            .runTaskTimer(this, this::updateAeroScoreboards, 20L, 20L);
        getServer().getScheduler()
            .runTaskTimer(this, this::refreshInspectGuis, 20L, 20L);
        getServer().getScheduler()
            .runTaskTimerAsynchronously(this, this::refreshScoreboardBalances, 40L, 40L);
        getServer().getScheduler()
            .runTaskTimer(this, this::tickPvpCombat, 5L, 5L);
    }

    @Override
    public void onDisable() {
        pluginShuttingDown = true;
        removeLocalizedHolograms();
        clearAllPvpCombatTags();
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
            flush(null, Duration.ofSeconds(3));
            flushEconomy(Duration.ofSeconds(3));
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
                    post(inventoryUrl, inventorySnapshot(player), Duration.ofSeconds(1));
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
            player.sendMessage(tr(player,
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
                player.sendMessage(tr(player, "§c[RTP] Основной мир не найден.", "§c[RTP] Overworld not found."));
                return true;
            }
            boolean far = args.length >= 1 && args[0].equalsIgnoreCase("far");
            final org.bukkit.World targetWorld = overworld;
            startTeleportWarmup(player, far ? "RTP Far" : "RTP", () -> {
                rtpCooldownUntil.put(player.getUniqueId(), System.currentTimeMillis() + 3600_000L);
                if (far) {
                    player.sendMessage(tr(player, "§b[RTP] §7Ищу безопасную точку за пределами карты (1100–4800 блоков)...", "§b[RTP] §7Searching for a safe spot outside the map (1100-4800 blocks)..."));
                    teleportRandom(player, targetWorld, 1100.0, 4800.0, 10);
                } else {
                    player.sendMessage(tr(player, "§b[RTP] §7Ищу безопасную точку в пределах карты (200–950 блоков)...", "§b[RTP] §7Searching for a safe spot inside the map (200-950 blocks)..."));
                    teleportRandom(player, targetWorld, 200.0, 950.0, 10);
                }
            });
            return true;
        }
        if (command.getName().equalsIgnoreCase("spawn")) {
            if (!checkCombatAndCooldown(player, spawnBedCooldownUntil, 60_000L, "Спавн/Кровать")) {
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
                player.sendMessage(tr(player, "§c[Спавн] Мир спавна не найден.", "§c[Spawn] Spawn world not found."));
                return true;
            }
            org.bukkit.Location spawn = overworld.getSpawnLocation().clone();
            spawn.setX(spawn.getBlockX() + 0.5);
            spawn.setZ(spawn.getBlockZ() + 0.5);
            startTeleportWarmup(player, "спавн", () -> {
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
                    ? tr(player,
                        "§b[Спавн] §7Вы телепортированы на спавн. Вернуться обратно: §f/back§7 (пока вы на спавне).",
                        "§b[Spawn] §7Teleported to spawn. Return with §f/back§7 while inside spawn.")
                    : tr(player, "§b[Спавн] §7Вы телепортированы на спавн.", "§b[Spawn] §7Teleported to spawn."));
            });
            return true;
        }
        if (command.getName().equalsIgnoreCase("back")) {
            UUID backId = player.getUniqueId();
            if (isInPvpCombat(player)) {
                player.sendMessage(tr(player,
                    "§c[Назад] §7Нельзя телепортироваться в режиме PvP!",
                    "§c[Back] §7You cannot teleport while in PvP combat!"));
                return true;
            }
            if (!isInSpawnZone(player.getWorld(), player.getLocation().getBlockX(), player.getLocation().getBlockZ())) {
                spawnBackLocations.remove(backId);
                player.sendMessage(tr(player,
                    "§e[Назад] §7Команда /back работает только пока вы на спавне после /spawn.",
                    "§e[Back] §7/back only works while you are still at spawn after /spawn."));
                return true;
            }
            org.bukkit.Location saved = spawnBackLocations.get(backId);
            if (saved == null || saved.getWorld() == null) {
                spawnBackLocations.remove(backId);
                player.sendMessage(tr(player,
                    "§e[Назад] §7Некуда возвращаться — сначала используйте /spawn из мира.",
                    "§e[Back] §7No previous location saved — use /spawn from outside spawn first."));
                return true;
            }
            final org.bukkit.Location backTarget = saved.clone();
            startTeleportWarmup(player, "прежнюю точку", () -> {
                if (!player.isOnline() || isInPvpCombat(player)) {
                    return;
                }
                if (!isInSpawnZone(player.getWorld(), player.getLocation().getBlockX(), player.getLocation().getBlockZ())) {
                    spawnBackLocations.remove(backId);
                    player.sendMessage(tr(player,
                        "§e[Назад] §7Вы покинули спавн — возврат отменён.",
                        "§e[Back] §7You left spawn — return cancelled."));
                    return;
                }
                spawnBackLocations.remove(backId);
                player.teleport(backTarget);
                player.playSound(backTarget, org.bukkit.Sound.ENTITY_ENDERMAN_TELEPORT, 0.8f, 1.0f);
                player.sendMessage(tr(player,
                    "§a[Назад] §7Вы вернулись на прежнюю точку.",
                    "§a[Back] §7Returned to your previous location."));
            });
            return true;
        }
        if (command.getName().equalsIgnoreCase("bed")) {
            if (!checkCombatAndCooldown(player, spawnBedCooldownUntil, 60_000L, "Спавн/Кровать")) {
                return true;
            }
            org.bukkit.Location respawn = player.getRespawnLocation();
            if (respawn == null || respawn.getWorld() == null) {
                player.sendMessage(tr(player,
                    "§e[Кровать] §7У вас не установлена точка возрождения (поспите в кровати или зарядите якорь).",
                    "§e[Bed] §7You have no respawn point set (sleep in a bed or charge a respawn anchor)."));
                return true;
            }
            org.bukkit.Location target = respawn.clone();
            startTeleportWarmup(player, "кровать", () -> {
                spawnBedCooldownUntil.put(player.getUniqueId(), System.currentTimeMillis() + 60_000L);
                player.teleport(target);
                player.playSound(target, org.bukkit.Sound.ENTITY_ENDERMAN_TELEPORT, 0.8f, 1.0f);
                player.sendMessage(tr(player, "§a[Кровать] §7Вы телепортированы к точке возрождения.", "§a[Bed] §7Teleported to your respawn point."));
            });
            return true;
        }
        if (command.getName().equalsIgnoreCase("help")) {
            helpCommand(player, args);
            return true;
        }
        if (command.getName().equalsIgnoreCase("lang")) {
            langCommand(player, args);
            return true;
        }
        if (command.getName().equalsIgnoreCase("mail")) {
            mailCommand(player);
            return true;
        }
        if (command.getName().equalsIgnoreCase("casino")) {
            casinoCommand(player, label, args);
            return true;
        }

        if(command.getName().equalsIgnoreCase("services")) {
            if(!allowAttempt(player.getUniqueId())) {
                player.sendMessage(tr(player, "§e[Услуги] Подождите пару секунд и повторите.", "[Economy] Wait a few seconds and try again."));
                return true;
            }
            serviceCommand(player,args);return true;
        }
        if (command.getName().equalsIgnoreCase("quests")) {
            if (args.length > 2 || (args.length >= 1 && !args[0].equalsIgnoreCase("start")) || (args.length == 2 && !QuestRules.isDailyKind(args[1].toLowerCase(Locale.ROOT)))) {
                player.sendMessage(tr(player,
                    "§e[Квесты] Использование: /quests (меню) или /quests start [hunting|fishing|farming|mining|lumberjack|smelting|ranching]",
                    "[Quests] Usage: /quests (opens visual GUI) or /quests start [hunting|fishing|farming|mining|lumberjack|smelting|ranching]"));
                return true;
            }
            if (!allowAttempt(player.getUniqueId())) {
                player.sendMessage(tr(player, "§e[Квесты] Подождите пару секунд и повторите.", "[Quests] Wait a few seconds and try again."));
                return true;
            }
            if (args.length == 0) {
                openQuestsGui(player, 0);
                return true;
            }
            queryContract(player, true, true, args.length == 2 ? args[1].toLowerCase(Locale.ROOT) : "hunting");
            return true;
        }
        if (command.getName().equalsIgnoreCase("balance")) {
            if (args.length != 0) {
                player.sendMessage(tr(player, "§e[Монеты] Использование: /bal или /balance", "[Coins] Usage: /bal or /balance"));
                return true;
            }
            showBalance(player);
            return true;
        }
        if (command.getName().equalsIgnoreCase("report")) {
            reportCommand(player, args);
            return true;
        }
        if (command.getName().equalsIgnoreCase("scoreboard")) {
            scoreboardCommand(player, args);
            return true;
        }
        if (command.getName().equalsIgnoreCase("inspect")) {
            inspectCommand(player, args);
            return true;
        }
        if (command.getName().equalsIgnoreCase("stafflink")) {
            staffLinkCommand(player, args);
            return true;
        }
        if (command.getName().equalsIgnoreCase("vanish")) {
            vanishCommand(player);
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
            if (!allowAttempt(player.getUniqueId())) {
                player.sendMessage(tr(player, "§e[Маркет] Подождите пару секунд и повторите.", "[Market] Wait a few seconds and try again."));
                return true;
            }
            sellCommand(player, args);
            return true;
        }
        if (command.getName().equalsIgnoreCase("market") || command.getName().equalsIgnoreCase("ah")) {
            if (!allowAttempt(player.getUniqueId())) {
                player.sendMessage(tr(player, "§e[Маркет] Подождите пару секунд и повторите.", "[Market] Wait a few seconds and try again."));
                return true;
            }
            marketCommand(player, args);
            return true;
        }
        if (command.getName().equalsIgnoreCase("ps") || command.getName().equalsIgnoreCase("private") || command.getName().equalsIgnoreCase("protection")) {
            if (!allowAttempt(player.getUniqueId())) {
                player.sendMessage(tr(player, "§e[Приват] Подождите пару секунд и повторите.", "[Private] Wait a few seconds and try again."));
                return true;
            }
            psCommand(player, args);
            return true;
        }
        if (command.getName().equalsIgnoreCase("home")) {
            if (!allowAttempt(player.getUniqueId())) {
                player.sendMessage(tr(player, "§e[Приват] Подождите пару секунд и повторите.", "[Private] Wait a few seconds and try again."));
                return true;
            }
            String targetIndex = (args.length >= 1) ? args[0] : "1";
            psCommand(player, new String[]{"tp", targetIndex});
            return true;
        }
        if (command.getName().equalsIgnoreCase("mine")) {
            if (!allowAttempt(player.getUniqueId())) {
                player.sendMessage(tr(player, "§e[Шахта] Подождите пару секунд и повторите.", "[Mine] Wait a few seconds and try again."));
                return true;
            }
            mineCommand(player, args);
            return true;
        }
        if (command.getName().equalsIgnoreCase("minershop")) {
            if (!allowAttempt(player.getUniqueId())) {
                player.sendMessage(tr(player, "§e[Шахта] Подождите пару секунд и повторите.", "[Miners] Wait a few seconds and try again."));
                return true;
            }
            minershopCommand(player, args);
            return true;
        }
        if (command.getName().equalsIgnoreCase("raid")) {
            if (!allowAttempt(player.getUniqueId())) {
                player.sendMessage(tr(player, "§e[Рейд] Подождите пару секунд и повторите.", "[Raid] Wait a few seconds and try again."));
                return true;
            }
            raidCommand(player, args);
            return true;
        }
        if (command.getName().equalsIgnoreCase("mail")) {
            if (!allowAttempt(player.getUniqueId())) {
                player.sendMessage(tr(player, "§e[Почта] Подождите пару секунд и повторите.", "[Mail] Wait a few seconds and try again."));
                return true;
            }
            handleMailCommand(player, args);
            return true;
        }
        if (command.getName().equalsIgnoreCase("clan") || command.getName().equalsIgnoreCase("f") || command.getName().equalsIgnoreCase("faction") || command.getName().equalsIgnoreCase("clans")) {
            if (!allowAttempt(player.getUniqueId())) {
                player.sendMessage(tr(player, "§e[Кланы] Подождите пару секунд и повторите.", "[Clan] Wait a few seconds and try again."));
                return true;
            }
            handleClanCommand(player, args);
            return true;
        }
        if (command.getName().equalsIgnoreCase("bank") || command.getName().equalsIgnoreCase("ebank") || command.getName().equalsIgnoreCase("webbank")) {
            if (!allowAttempt(player.getUniqueId())) {
                player.sendMessage(tr(player, "§e[Веб-банк] Подождите пару секунд и повторите.", "[Bank] Wait a few seconds and try again."));
                return true;
            }
            handleBankCommand(player, args);
            return true;
        }

        boolean emailRequest = args.length == 1 && args[0].equalsIgnoreCase("email");
        boolean linkRequest = args.length == 2 && args[0].equalsIgnoreCase("link");
        if (!emailRequest && !linkRequest) {
            player.sendMessage(tr(player,
                "§b[Привязка] §7Использование: §f/website link <код> §7или §f/website email",
                PREFIX + "Usage: /website link <code> or /website email"));
            player.sendMessage(tr(player,
                "§b[Привязка] §7Возьмите код в личном кабинете на сайте и введите его здесь.",
                PREFIX + "Get a code on the website, then type it here."));
            return true;
        }

        if (serviceToken.isBlank() || serviceToken.contains("${")) {
            player.sendMessage(tr(player,
                "§c[Привязка] Веб-команды на этом сервере не настроены.",
                PREFIX + "Website commands are not configured on this server."));
            return true;
        }

        String code = linkRequest ? args[1].trim().toUpperCase(Locale.ROOT) : "";
        if (linkRequest && (code.isEmpty() || code.length() > 32)) {
            player.sendMessage(tr(player,
                "§c[Привязка] Не похоже на код привязки.",
                PREFIX + "That does not look like a link code."));
            return true;
        }

        UUID uuid = player.getUniqueId();
        if (!allowAttempt(uuid)) {
            player.sendMessage(tr(player,
                "§e[Привязка] Слишком много попыток. Подождите пару секунд и повторите.",
                PREFIX + "Too many attempts. Wait a few seconds and try again."));
            return true;
        }

        String uuidText = uuid.toString();
        String username = player.getName();

        player.sendMessage(tr(player,
            emailRequest ? "§b[Привязка] §7Проверяем привязанную почту..." : "§b[Привязка] §7Проверяем код привязки...",
            PREFIX + (emailRequest ? "Checking your linked website email..." : "Checking that code...")));

        // Network I/O must never run on the server thread.
        getServer().getScheduler().runTaskAsynchronously(this, () -> {
            HttpResponse<String> emailResponse = emailRequest
                ? post(emailUrl, "{\"uuid\":\"" + jsonEscape(uuidText) + "\"}", requestTimeout)
                : null;
            int status = emailRequest
                ? (emailResponse == null ? -1 : emailResponse.statusCode())
                : claim(code, uuidText, username);
            String hint = emailResponse == null ? "" : emailResponse.body().trim();
            try {
                if (!isEnabled()) {
                    return;
                }
                getServer().getScheduler().runTask(this, () -> {
                    // Do not deliver a private hint after logout or disconnect.
                    if (!player.isOnline() || !isAuthenticated(player)) return;
                    if (emailRequest) respondEmail(player, status, hint);
                    else respond(player, status);
                });
            } catch (Exception ignored) {
                // The plugin is shutting down; the player keeps the "checking" line.
            }
        });

        return true;
    }

    private void showBalance(Player player) {
        UUID uuid = player.getUniqueId();
        if (!allowAttempt(uuid)) {
            player.sendMessage(tr(player,
                "§e[Монеты] Подождите пару секунд и повторите.",
                "[Coins] Wait a few seconds and try again."));
            return;
        }
        boolean en = isEnglish(player);
        getServer().getScheduler().runTaskAsynchronously(this, () -> {
            String message = en
                ? "[Coins] Balance unavailable. Try again shortly."
                : "§c[Монеты] Баланс временно недоступен. Попробуйте чуть позже.";
            // Flush this player's earnings before reading the shared balance. If
            // synchronisation fails, never show a plausible but stale number.
            synchronized (flushLock) {
                if (flush(uuid, requestTimeout) && flushEconomy(requestTimeout)) {
                    HttpResponse<String> response = post(balanceUrl,
                        "{\"uuid\":\"" + uuid + "\"}", requestTimeout);
                    if (response != null && response.statusCode() == 200) {
                        try {
                            long coins = Long.parseLong(response.body().trim());
                            if (coins >= 0) {
                                message = en
                                    ? "[Coins] Balance: " + coins + " coins."
                                    : "§b[Монеты] Баланс в кармане: §f" + ScoreboardRules.formatCoins(coins) + " монет§b.";
                            }
                        } catch (NumberFormatException ignored) { }
                    }
                }
            }
            String reply = message;
            try {
                if (isEnabled()) getServer().getScheduler().runTask(this, () -> {
                    if (player.isOnline() && isAuthenticated(player)) player.sendMessage(reply);
                });
            } catch (Exception ignored) { }
        });
    }

    /**
     * One report per player per cooldown window, measured on this side so a
     * mistyped command never reaches the panel at all. The panel runs a second,
     * authoritative 60-second cooldown per Minecraft UUID; this map only keeps
     * rejected spam off the wire and stays independent of the shared three-second
     * /website guard.
     */
    private boolean allowReport(UUID uuid) {
        if (reportCooldownMillis <= 0) {
            return true;
        }
        long now = System.currentTimeMillis();
        lastReport.entrySet().removeIf(entry -> now - entry.getValue() >= reportCooldownMillis);
        return lastReport.putIfAbsent(uuid, now) == null;
    }

    private void reportCommand(Player player, String[] args) {
        if (serviceToken.isBlank() || serviceToken.contains("${")) {
            player.sendMessage(tr(player,
                "§c[Репорты] Репорты не настроены на этом сервере.",
                REPORT_PREFIX + "Reports are not configured on this server."));
            return;
        }
        if (args.length == 0) {
            player.sendMessage(tr(player,
                "§e[Репорты] Использование: /report bug <текст>, /report player <ник> <текст>, /report other <текст>, /report list, /report reply <текст>",
                REPORT_PREFIX + "Usage: /report bug <text>, /report player <name> <text>, /report other <text>, /report list, /report reply <text>"));
            return;
        }

        String kind = args[0].toLowerCase(Locale.ROOT);
        if (kind.equals("list")) {
            reportListCommand(player);
            return;
        }
        if (kind.equals("reply")) {
            String replyText = args.length >= 2
                ? String.join(" ", java.util.Arrays.asList(args).subList(1, args.length)).trim()
                : "";
            reportReplyCommand(player, replyText);
            return;
        }
        if (!List.of("bug", "player", "other").contains(kind)) {
            player.sendMessage(tr(player,
                "§e[Репорты] Использование: /report bug <текст>, /report player <ник> <текст>, /report other <текст>, /report list, /report reply <текст>",
                REPORT_PREFIX + "Usage: /report bug <text>, /report player <name> <text>, /report other <text>, /report list, /report reply <text>"));
            return;
        }

        // Everything after the kind (and the target name) is the report text.
        String text = String.join(" ",
            java.util.Arrays.asList(args).subList(kind.equals("player") ? 2 : 1, args.length)
        ).trim();
        String target = kind.equals("player") ? args[1].trim() : "";
        if (kind.equals("player") ? (text.isEmpty() || !isMinecraftStyleName(target)) : text.isEmpty()) {
            player.sendMessage(tr(player,
                "§e[Репорты] Использование: /report bug <текст>, /report player <ник> <текст>, /report other <текст>",
                REPORT_PREFIX + "Usage: /report bug <text>, /report player <name> <text>, /report other <text>"));
            return;
        }

        String subject = text.length() > REPORT_SUBJECT_MAX ? text.substring(0, REPORT_SUBJECT_MAX) : text;
        String body = text.length() > REPORT_BODY_MAX ? text.substring(0, REPORT_BODY_MAX) : text;
        String uuidText = player.getUniqueId().toString();
        String username = player.getName();

        StringBuilder json = new StringBuilder();
        json.append("{\"uuid\":\"").append(jsonEscape(uuidText)).append("\"");
        json.append(",\"username\":\"").append(jsonEscape(username)).append("\"");
        json.append(",\"kind\":\"").append(jsonEscape(kind)).append("\"");
        json.append(",\"subject\":\"").append(jsonEscape(subject)).append("\"");
        json.append(",\"body\":\"").append(jsonEscape(body)).append("\"");
        if (!target.isEmpty()) {
            json.append(",\"target_username\":\"").append(jsonEscape(target)).append("\"");
        }
        json.append("}");

        if (!allowReport(player.getUniqueId())) {
            player.sendMessage(tr(player,
                "§e[Репорты] Вы уже отправляли репорт минуту назад. Немного подождите.",
                REPORT_PREFIX + "You already sent a report a moment ago. Wait a bit and try again."));
            return;
        }

        player.sendMessage(tr(player,
            "§b[Репорты] §7Отправляем обращение...",
            REPORT_PREFIX + "Sending your report..."));
        String payload = json.toString();

        // Network I/O must never run on the server thread.
        getServer().getScheduler().runTaskAsynchronously(this, () -> {
            HttpResponse<String> response = post(reportsUrl, payload, requestTimeout);
            int status = response == null ? -1 : response.statusCode();
            try {
                if (!isEnabled()) {
                    return;
                }
                getServer().getScheduler().runTask(this, () -> {
                    // The report carries the reporter's identity; never deliver a
                    // receipt after logout or disconnect.
                    if (!player.isOnline() || !isAuthenticated(player)) return;
                    respondReport(player, status);
                });
            } catch (Exception ignored) {
                // The plugin is shutting down; the player keeps the "sending" line.
            }
        });
    }

    private String formatReportStatusLabel(String status, boolean en) {
        return switch (status == null ? "" : status) {
            case "reviewed" -> en ? "§9Reviewed" : "§9В работе";
            case "resolved" -> en ? "§aResolved" : "§aРешён";
            case "dismissed" -> en ? "§cDismissed" : "§cОтклонён";
            default -> en ? "§eOpen" : "§eОткрыт";
        };
    }

    private String formatReportSourceLabel(String source, boolean en) {
        return switch (source == null ? "" : source) {
            case "game" -> en ? "Game" : "Игра";
            case "discord" -> "Discord";
            case "telegram" -> "Telegram";
            default -> en ? "Web" : "Сайт";
        };
    }

    private void reportListCommand(Player player) {
        if (reportsMineUrl.isBlank() || serviceToken.isBlank() || serviceToken.contains("${")) {
            player.sendMessage(tr(player,
                "§c[Репорты] Репорты не настроены на этом сервере.",
                REPORT_PREFIX + "Reports are not configured on this server."));
            return;
        }
        String uuidText = player.getUniqueId().toString().toLowerCase(Locale.ROOT);
        String url = reportsMineUrl + "?uuid=" + java.net.URLEncoder.encode(uuidText, java.nio.charset.StandardCharsets.UTF_8);
        getServer().getScheduler().runTaskAsynchronously(this, () -> {
            HttpResponse<String> response = get(url, requestTimeout);
            if (!isEnabled()) return;
            if (response == null || response.statusCode() != 200 || response.body() == null) {
                getServer().getScheduler().runTask(this, () -> {
                    if (!player.isOnline() || !isAuthenticated(player)) return;
                    player.sendMessage(tr(player,
                        "§c[Репорты] Не удалось загрузить список репортов.",
                        REPORT_PREFIX + "Could not load your reports."));
                });
                return;
            }
            com.google.gson.JsonArray arr;
            try {
                var parsed = com.google.gson.JsonParser.parseString(response.body());
                arr = parsed.isJsonArray() ? parsed.getAsJsonArray() : new com.google.gson.JsonArray();
            } catch (Exception e) {
                return;
            }
            getServer().getScheduler().runTask(this, () -> {
                if (!player.isOnline() || !isAuthenticated(player)) return;
                boolean en = isEnglish(player);
                if (arr.isEmpty()) {
                    player.sendMessage(tr(player,
                        "§7[Репорты] У вас пока нет отправленных репортов.",
                        REPORT_PREFIX + "You have not submitted any reports yet."));
                    return;
                }
                player.sendMessage(tr(player,
                    "§b§l[Репорты] §fВаши последние обращения:",
                    REPORT_PREFIX + "Your recent reports:"));
                for (var elem : arr) {
                    if (!elem.isJsonObject()) continue;
                    var obj = elem.getAsJsonObject();
                    String subj = obj.has("subject") && !obj.get("subject").isJsonNull()
                        ? obj.get("subject").getAsString() : "";
                    String st = obj.has("status") && !obj.get("status").isJsonNull()
                        ? obj.get("status").getAsString() : "open";
                    String src = obj.has("source") && !obj.get("source").isJsonNull()
                        ? obj.get("source").getAsString() : "web";
                    String note = obj.has("status_note") && !obj.get("status_note").isJsonNull()
                        ? obj.get("status_note").getAsString() : "";
                    String line = "§8• §f" + subj + " §7[" + formatReportStatusLabel(st, en) + "§7 · " + formatReportSourceLabel(src, en) + "]";
                    player.sendMessage(line);
                    if (!note.isBlank()) {
                        player.sendMessage("  §7💬 " + note);
                    }
                }
            });
        });
    }

    private void pollReportNotifications() {
        if (!isEnabled() || reportNotifPendingUrl.isBlank() || reportNotifAckUrl.isBlank()
                || serviceToken.isBlank() || serviceToken.contains("${")) {
            return;
        }
        var online = getServer().getOnlinePlayers();
        if (online.isEmpty()) {
            return;
        }
        List<String> uuids = new java.util.ArrayList<>();
        for (Player p : online) {
            if (isAuthenticated(p)) {
                uuids.add(p.getUniqueId().toString().toLowerCase(Locale.ROOT));
            }
        }
        if (uuids.isEmpty()) {
            return;
        }
        String joined = String.join(",", uuids);
        String url = reportNotifPendingUrl + "?uuids=" + java.net.URLEncoder.encode(joined, java.nio.charset.StandardCharsets.UTF_8);
        HttpResponse<String> response = get(url, requestTimeout);
        if (response == null || response.statusCode() != 200 || response.body() == null) {
            return;
        }
        com.google.gson.JsonArray items;
        try {
            var root = com.google.gson.JsonParser.parseString(response.body()).getAsJsonObject();
            items = root.has("notifications") && root.get("notifications").isJsonArray()
                ? root.getAsJsonArray("notifications") : new com.google.gson.JsonArray();
        } catch (Exception e) {
            return;
        }
        if (items.isEmpty()) {
            return;
        }
        var ackKeys = new com.google.gson.JsonArray();
        for (var elem : items) {
            if (!elem.isJsonObject()) continue;
            var obj = elem.getAsJsonObject();
            String key = obj.has("dedupe_key") && !obj.get("dedupe_key").isJsonNull()
                ? obj.get("dedupe_key").getAsString() : "";
            String kind = obj.has("kind") && !obj.get("kind").isJsonNull()
                ? obj.get("kind").getAsString() : "status";
            String uuidStr = obj.has("uuid") && !obj.get("uuid").isJsonNull()
                ? obj.get("uuid").getAsString() : "";
            String subject = obj.has("subject") && !obj.get("subject").isJsonNull()
                ? obj.get("subject").getAsString() : "";
            String status = obj.has("status") && !obj.get("status").isJsonNull()
                ? obj.get("status").getAsString() : "";
            String note = obj.has("status_note") && !obj.get("status_note").isJsonNull()
                ? obj.get("status_note").getAsString() : "";
            String authorName = obj.has("author_name") && !obj.get("author_name").isJsonNull()
                ? obj.get("author_name").getAsString() : "";
            String body = obj.has("body") && !obj.get("body").isJsonNull()
                ? obj.get("body").getAsString() : "";
            if (key.isBlank() || uuidStr.isBlank()) continue;
            UUID targetUuid;
            try {
                targetUuid = UUID.fromString(uuidStr);
            } catch (IllegalArgumentException e) {
                continue;
            }
            Player target = getServer().getPlayer(targetUuid);
            if (target == null || !target.isOnline() || !isAuthenticated(target)) {
                continue;
            }
            ackKeys.add(key);
            getServer().getScheduler().runTask(this, () -> {
                if (!target.isOnline() || !isAuthenticated(target)) return;
                boolean en = isEnglish(target);
                if ("reply".equals(kind)) {
                    target.sendMessage(en
                        ? REPORT_PREFIX + "Reply on \"" + subject + "\" from §b" + authorName + "§f: " + body
                        : "§b[Репорты] §fОтвет по «" + subject + "» от §b" + authorName + "§f: " + body);
                    target.sendMessage(en
                        ? "§7Reply in game with §f/report reply <text>"
                        : "§7Ответить можно командой §f/report reply <текст>");
                } else {
                    String stLabel = formatReportStatusLabel(status, en);
                    String suffix = note.isBlank() ? "" : " §7— " + note;
                    target.sendMessage(en
                        ? REPORT_PREFIX + "Report \"" + subject + "\": " + stLabel + suffix
                        : "§b[Репорты] §fРепорт «" + subject + "»: " + stLabel + suffix);
                }
                target.playSound(target.getLocation(), org.bukkit.Sound.BLOCK_NOTE_BLOCK_PLING, 0.7f, 1.3f);
            });
        }
        if (!ackKeys.isEmpty()) {
            var ackBody = new com.google.gson.JsonObject();
            ackBody.add("dedupe_keys", ackKeys);
            post(reportNotifAckUrl, ackBody.toString(), requestTimeout);
        }
    }

    private void pollAuthPasswordResets() {
        if (!isEnabled() || authResetsPendingUrl.isBlank() || authResetsAckUrl.isBlank()
                || serviceToken.isBlank() || serviceToken.contains("${")) {
            return;
        }
        HttpResponse<String> response = get(authResetsPendingUrl, requestTimeout);
        if (response == null || response.statusCode() != 200 || response.body() == null) {
            return;
        }
        com.google.gson.JsonArray items;
        try {
            var root = com.google.gson.JsonParser.parseString(response.body()).getAsJsonObject();
            items = root.has("resets") && root.get("resets").isJsonArray()
                ? root.getAsJsonArray("resets") : new com.google.gson.JsonArray();
        } catch (Exception e) {
            return;
        }
        if (items.isEmpty()) {
            return;
        }
        for (var elem : items) {
            if (!elem.isJsonObject()) continue;
            var obj = elem.getAsJsonObject();
            if (!obj.has("id") || obj.get("id").isJsonNull()) continue;
            long id = obj.get("id").getAsLong();
            String uuidStr = obj.has("uuid") && !obj.get("uuid").isJsonNull()
                ? obj.get("uuid").getAsString() : "";
            String username = obj.has("username") && !obj.get("username").isJsonNull()
                ? obj.get("username").getAsString().trim() : "";
            if (username.isEmpty()) {
                ackAuthPasswordReset(id, false, "empty_username");
                continue;
            }
            getServer().getScheduler().runTask(this, () -> {
                boolean ok = false;
                String err = null;
                try {
                    AuthMeApi authMe = AuthMeApi.getInstance();
                    Player online = null;
                    if (!uuidStr.isBlank()) {
                        try {
                            online = getServer().getPlayer(UUID.fromString(uuidStr));
                        } catch (IllegalArgumentException ignored) {
                            online = null;
                        }
                    }
                    if (online == null) {
                        online = getServer().getPlayerExact(username);
                    }
                    if (online != null && online.isOnline()) {
                        String targetName = online.getName();
                        if (authMe.isRegistered(targetName)) {
                            authMe.forceUnregister(online);
                        }
                        boolean en = isEnglish(online);
                        online.kick(Component.text(en
                            ? "Your Minecraft password was reset from the website. Rejoin and set a new password with /register."
                            : "Пароль вашего аккаунта сброшен через сайт. Перезайдите и задайте новый пароль командой /register."));
                    } else if (authMe.isRegistered(username)) {
                        authMe.forceUnregister(username);
                    }
                    ok = true;
                } catch (Exception ex) {
                    err = ex.getMessage() == null ? ex.getClass().getSimpleName() : ex.getMessage();
                    getLogger().warning("Failed to reset AuthMe password for " + username + ": " + err);
                }
                final boolean finalOk = ok;
                final String finalErr = err;
                getServer().getScheduler().runTaskAsynchronously(this,
                    () -> ackAuthPasswordReset(id, finalOk, finalErr));
            });
        }
    }

    private void ackAuthPasswordReset(long id, boolean ok, String error) {
        var result = new com.google.gson.JsonObject();
        result.addProperty("id", id);
        result.addProperty("ok", ok);
        if (error != null && !error.isBlank()) {
            result.addProperty("error", error.length() > 240 ? error.substring(0, 240) : error);
        }
        var results = new com.google.gson.JsonArray();
        results.add(result);
        var body = new com.google.gson.JsonObject();
        body.add("results", results);
        post(authResetsAckUrl, body.toString(), requestTimeout);
    }

    private void reportReplyCommand(Player player, String text) {
        if (text.isEmpty()) {
            player.sendMessage(tr(player,
                "§e[Репорты] Использование: /report reply <текст>",
                REPORT_PREFIX + "Usage: /report reply <text>"));
            return;
        }
        if (reportsReplyUrl.isBlank() || serviceToken.isBlank() || serviceToken.contains("${")) {
            player.sendMessage(tr(player,
                "§c[Репорты] Репорты не настроены на этом сервере.",
                REPORT_PREFIX + "Reports are not configured on this server."));
            return;
        }
        var payload = new com.google.gson.JsonObject();
        payload.addProperty("report_id", "latest");
        payload.addProperty("author_role", "reporter");
        payload.addProperty("author_name", player.getName());
        payload.addProperty("source", "game");
        payload.addProperty("body", text.length() > 2000 ? text.substring(0, 2000) : text);
        payload.addProperty("uuid", player.getUniqueId().toString().toLowerCase(Locale.ROOT));
        String json = payload.toString();
        getServer().getScheduler().runTaskAsynchronously(this, () -> {
            HttpResponse<String> response = post(reportsReplyUrl, json, requestTimeout);
            int code = response == null ? -1 : response.statusCode();
            if (!isEnabled()) return;
            getServer().getScheduler().runTask(this, () -> {
                if (!player.isOnline() || !isAuthenticated(player)) return;
                if (code == 201 || code == 200) {
                    player.sendMessage(tr(player,
                        "§a[Репорты] Ваш ответ добавлен к последнему открытому репорту.",
                        REPORT_PREFIX + "Your reply was added to your latest open report."));
                } else if (code == 404) {
                    player.sendMessage(tr(player,
                        "§e[Репорты] У вас нет открытых репортов для ответа.",
                        REPORT_PREFIX + "You have no open reports to reply to."));
                } else if (code == 409) {
                    player.sendMessage(tr(player,
                        "§e[Репорты] Репорт уже закрыт для ответов.",
                        REPORT_PREFIX + "That report is closed for replies."));
                } else {
                    player.sendMessage(tr(player,
                        "§c[Репорты] Не удалось отправить ответ.",
                        REPORT_PREFIX + "Could not send your reply."));
                }
            });
        });
    }

    private void respondReport(Player player, int status) {
        if (!isEnabled()) {
            return;
        }
        boolean en = isEnglish(player);
        String message = switch (status) {
            case 200 -> en
                ? REPORT_PREFIX + "Report sent. The operators will look at it here or on the website."
                : "§a[Репорты] Обращение отправлено! Администраторы рассмотрят его на сайте или в игре.";
            case 400 -> en
                ? REPORT_PREFIX + "The panel rejected that report."
                : "§c[Репорты] Панель отклонила это обращение.";
            case 401 -> en
                ? REPORT_PREFIX + "The panel refused this server's credentials. Tell an administrator."
                : "§c[Репорты] Панель не приняла токен сервера. Сообщите администратору.";
            case 429 -> en
                ? REPORT_PREFIX + "You already sent a report in the last minute. Wait a bit and try again."
                : "§e[Репорты] Вы уже отправляли репорт в последнюю минуту. Подождите немного.";
            case 503 -> en
                ? REPORT_PREFIX + "Reports are switched off on this server. Tell an administrator."
                : "§c[Репорты] Система репортов сейчас отключена. Сообщите администратору.";
            case -1 -> en
                ? REPORT_PREFIX + "Could not reach the panel. Your report was not sent; try again in a moment."
                : "§c[Репорты] Нет связи с сайтом. Обращение не отправлено — попробуйте позже.";
            default -> en
                ? REPORT_PREFIX + "Unexpected answer from the panel (" + status + ")."
                : "§c[Репорты] Неожиданный ответ сайта (" + status + ").";
        };
        player.sendMessage(message);
    }

    /**
     * Mirrors the panel's username check: three to twenty characters from the
     * ASCII letters, digits, underscores and dots — the leading dot of a Bedrock
     * name travels intact, so reports reach the right player.
     */
    private static boolean isMinecraftStyleName(String value) {
        int length = value.length();
        if (length < 3 || length > 20) {
            return false;
        }
        for (int index = 0; index < length; index++) {
            char ch = value.charAt(index);
            boolean ok = (ch >= 'a' && ch <= 'z') || (ch >= 'A' && ch <= 'Z')
                || (ch >= '0' && ch <= '9') || ch == '_' || ch == '.';
            if (!ok) {
                return false;
            }
        }
        return true;
    }

    static final class SellRules {
        static long parseUnitPrice(String arg) {
            long p = Long.parseLong(arg);
            if (p < 1 || p > 1_000_000_000L) throw new IllegalArgumentException("unit price out of range: " + p);
            return p;
        }
        static long parseLotPrice(String arg, long unitPrice, int quantity) {
            if (arg != null) {
                long p = Long.parseLong(arg);
                if (p < 1 || p > 1_000_000_000L) throw new IllegalArgumentException("lot price out of range: " + p);
                return p;
            }
            long p = Math.multiplyExact(unitPrice, (long) quantity);
            if (p < 1 || p > 1_000_000_000L) throw new ArithmeticException("lot price overflow: " + p);
            return p;
        }
        static String formatItemName(String customName, String typeName) {
            if (customName != null && !customName.trim().isEmpty()) return customName.trim();
            if (typeName == null || typeName.isEmpty()) return "Unknown";
            String[] words = typeName.toLowerCase(Locale.ROOT).split("_");
            StringBuilder sb = new StringBuilder();
            for (String word : words) {
                if (!word.isEmpty()) {
                    if (sb.length() > 0) sb.append(' ');
                    sb.append(Character.toUpperCase(word.charAt(0))).append(word.substring(1));
                }
            }
            return sb.toString();
        }
    }

    private void sellCommand(Player player, String[] args) {
        if (serviceToken.isBlank() || serviceToken.contains("${")) {
            player.sendMessage(tr(player,
                "§c[Маркет] Маркетплейс не настроен на этом сервере.",
                "[Market] Marketplace is not configured on this server."));
            return;
        }
        if (args.length < 1 || args.length > 2) {
            player.sendMessage(tr(player,
                "§e[Маркет] Использование: /sell <цена за шт.> [цена за весь стак]",
                "[Market] Usage: /sell <price> [price for stack]"));
            player.sendMessage(tr(player,
                "§7Выставляет предмет или стак из основной руки на Маркетплейс.",
                "[Market] Lists the item or stack in your main hand on the marketplace."));
            return;
        }
        long unitPrice;
        try {
            unitPrice = SellRules.parseUnitPrice(args[0]);
        } catch (Exception e) {
            player.sendMessage(tr(player,
                "§c[Маркет] Цена должна быть целым числом от 1 до 1 000 000 000.",
                "[Market] Price must be a positive integer between 1 and 1,000,000,000."));
            return;
        }
        ItemStack item = player.getInventory().getItemInMainHand();
        if (item.isEmpty() || item.getType() == Material.AIR) {
            player.sendMessage(tr(player,
                "§c[Маркет] Возьмите предмет или стак на продажу в основную руку.",
                "[Market] Hold the item or stack you want to sell in your main hand."));
            return;
        }
        if (isProtectionCoreItem(item)) {
            player.sendMessage(tr(player,
                "§c[Маркет] Ядро привата привязано к владельцу и не продаётся на маркете.",
                "§c[Market] Protection Cores are soulbound and cannot be listed on the marketplace."));
            return;
        }
        int quantity = item.getAmount();
        if (quantity < 1 || quantity > 230) {
            player.sendMessage(tr(player,
                "§c[Маркет] Недопустимое количество предметов.",
                "[Market] Invalid item quantity."));
            return;
        }
        long lotPrice;
        try {
            lotPrice = SellRules.parseLotPrice(args.length == 2 ? args[1] : null, unitPrice, quantity);
        } catch (ArithmeticException e) {
            player.sendMessage(tr(player,
                "§c[Маркет] Итоговая цена лота превышает 1 000 000 000 монет. Укажите цену за стак вручную.",
                "[Market] Total lot price exceeds 1,000,000,000 coins. Specify a custom stack price."));
            return;
        } catch (Exception e) {
            player.sendMessage(tr(player,
                "§c[Маркет] Цена за стак должна быть целым числом от 1 до 1 000 000 000.",
                "[Market] Price for stack must be a positive integer between 1 and 1,000,000,000."));
            return;
        }
        int slot = player.getInventory().getHeldItemSlot();
        String fingerprint;
        try {
            fingerprint = InventoryNbt.fingerprint(item.serializeAsBytes());
        } catch (Exception error) {
            player.sendMessage(tr(player,
                "§c[Маркет] Не удалось прочитать этот предмет. Лот не создан.",
                "[Market] Cannot read this item. No listing was created."));
            return;
        }
        String itemJson = slotJson(item);
        queueIconKey(item);
        String customDisplayName = (item.getItemMeta() != null && item.getItemMeta().hasDisplayName())
            ? item.getItemMeta().getDisplayName()
            : null;
        String displayName = SellRules.formatItemName(customDisplayName, item.getType().name());
        UUID uuid = player.getUniqueId();

        var payload = new com.google.gson.JsonObject();
        payload.addProperty("uuid", uuid.toString());
        payload.addProperty("slot", slot);
        payload.addProperty("fingerprint", fingerprint);
        payload.addProperty("quantity", quantity);
        payload.addProperty("unit_price", unitPrice);
        payload.addProperty("lot_price", lotPrice);
        payload.add("item", com.google.gson.JsonParser.parseString(itemJson));

        getServer().getScheduler().runTaskAsynchronously(this, () -> {
            HttpResponse<String> response = post(marketplaceUrl + "/sell", payload.toString(), requestTimeout);
            if (response == null) {
                marketMessage(uuid, "Нет связи с Маркетплейсом. Попробуйте чуть позже.", "Could not reach the marketplace. Try again in a moment.");
                return;
            }
            int code = response.statusCode();
            if (code == 404) {
                marketMessage(uuid, "Сначала привяжите аккаунт к сайту: /website link <код>.", "You must link your account to the website first. Use /website link <code>.");
                return;
            }
            if (code == 409) {
                marketMessage(uuid, "Сейчас выполняется другая операция с инвентарём. Повторите через секунду.", "Another inventory or marketplace transfer is pending. Try again in a moment.");
                return;
            }
            if (code == 429) {
                marketMessage(uuid, "Достигнут лимит в 100 активных лотов.", "You have reached the limit of 100 active listings.");
                return;
            }
            if (code != 201 && code != 200 && code != 202) {
                marketMessage(uuid, "Маркетплейс отклонил выставление лота (" + code + ").", "The marketplace rejected that listing request (" + code + ").");
                return;
            }
            String taskId = null;
            try {
                var bodyObj = com.google.gson.JsonParser.parseString(response.body()).getAsJsonObject();
                if (bodyObj.has("task_id")) taskId = bodyObj.get("task_id").getAsString();
            } catch (Exception ignored) {}

            syncMarketplace();

            final String expectedTaskId = taskId;
            getServer().getScheduler().runTask(this, () -> {
                Player p = getServer().getPlayer(uuid);
                if (p == null || !p.isOnline() || !isAuthenticated(p)) return;
                var key = new NamespacedKey(this, "marketplace");
                String receipt = p.getPersistentDataContainer().getOrDefault(key, org.bukkit.persistence.PersistentDataType.STRING, "");
                boolean conflict = false;
                if (!receipt.isEmpty()) {
                    try {
                        var obj = com.google.gson.JsonParser.parseString(receipt).getAsJsonObject();
                        if (expectedTaskId == null || expectedTaskId.equals(obj.get("id").getAsString())) {
                            String status = obj.get("status").getAsString();
                            conflict = "conflict".equals(status);
                        }
                    } catch (Exception ignored) {}
                }
                if (conflict) {
                    p.sendMessage(tr(p,
                        "§c[Маркет] Выставление отменено: предмет в слоте изменился.",
                        "[Market] Listing cancelled: item in slot changed."));
                } else {
                    String msg = isEnglish(p)
                        ? (quantity > 1
                            ? String.format(Locale.ROOT, "[Market] Listed %s x%d for %,d coins each (lot: %,d coins).", displayName, quantity, unitPrice, lotPrice)
                            : String.format(Locale.ROOT, "[Market] Listed %s for %,d coins.", displayName, unitPrice))
                        : (quantity > 1
                            ? String.format(Locale.ROOT, "§a[Маркет] Лот выставлен: %s ×%d по %,d монет (весь стак: %,d монет).", displayName, quantity, unitPrice, lotPrice)
                            : String.format(Locale.ROOT, "§a[Маркет] Лот выставлен: %s за %,d монет.", displayName, unitPrice));
                    p.sendMessage(msg);
                }
            });
        });
    }

    private void marketMessage(UUID uuid, String text) {
        marketMessage(uuid, text, text);
    }

    private void marketMessage(UUID uuid, String ru, String en) {
        try {
            getServer().getScheduler().runTask(this, () -> {
                Player p = getServer().getPlayer(uuid);
                if (p != null && p.isOnline() && isAuthenticated(p)) {
                    p.sendMessage(tr(p, "§b[Маркет] §7" + ru, "[Market] " + en));
                }
            });
        } catch (Exception ignored) {}
    }

    public static final class RepairRules {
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
            if (isIronEquipment(materialName)) return 35L;
            if (isGoldenArmor(materialName)) return 50L;
            if (isDiamondArmor(materialName)) return 200L;
            if (isNetheriteArmor(materialName)) return 600L;
            return null;
        }
    }

    public static final class PrivateRules {
        public static final long[] PRICES = {400L, 12000L, 30000L};
        public static final int MAX_BLOCKS = 3;

        public static long requiredReserve(int blockIndex) {
            return blockIndex <= 1 ? 0L : 1000L;
        }

        public static long nextBlockPrice(int currentCount) {
            if (currentCount < 0 || currentCount >= MAX_BLOCKS) return -1L;
            return PRICES[currentCount];
        }

        public static int radiusToSize(int radius) {
            return Math.max(16, radius * 2);
        }

        public static int radiusToChunks(int radius) {
            return Math.max(1, (radius * 2) / 16);
        }

        public static int sizeToRadius(int size) {
            return Math.max(8, size / 2);
        }

        public static int minCoord(int center, int radius) {
            int r = Math.max(1, radius);
            return center - r + 1;
        }

        public static int maxCoord(int center, int radius) {
            int r = Math.max(1, radius);
            return center + r;
        }

        public static boolean isInside(int x, int z, int coreX, int coreZ, int radius) {
            if (radius <= 0) return x == coreX && z == coreZ;
            return x >= minCoord(coreX, radius) && x <= maxCoord(coreX, radius)
                && z >= minCoord(coreZ, radius) && z <= maxCoord(coreZ, radius);
        }

        public static boolean isInsideDormantCoreBuffer(int x, int z, int coreX, int coreZ) {
            return Math.abs(x - coreX) <= 1 && Math.abs(z - coreZ) <= 1;
        }

        public static boolean zonesOverlap(int ax, int az, int radiusA, int bx, int bz, int radiusB) {
            int aMinX = minCoord(ax, radiusA);
            int aMaxX = maxCoord(ax, radiusA);
            int aMinZ = minCoord(az, radiusA);
            int aMaxZ = maxCoord(az, radiusA);
            int bMinX = minCoord(bx, radiusB);
            int bMaxX = maxCoord(bx, radiusB);
            int bMinZ = minCoord(bz, radiusB);
            int bMaxZ = maxCoord(bz, radiusB);
            return aMinX <= bMaxX && aMaxX >= bMinX && aMinZ <= bMaxZ && aMaxZ >= bMinZ;
        }

        public static boolean canAccess(UUID player, UUID owner, List<UUID> members) {
            if (player == null || owner == null) return false;
            if (player.equals(owner)) return true;
            return members != null && members.contains(player);
        }

        public static boolean canExplosionDamageZone(UUID triggerPlayer, UUID owner, List<UUID> members) {
            return canAccess(triggerPlayer, owner, members);
        }

        public static boolean canOpenInRaid(String materialName) {
            if (materialName == null) return false;
            return materialName.contains("CHEST")
                || materialName.contains("BARREL")
                || materialName.contains("SHULKER_BOX");
        }

        public static boolean isDoorOrSwitch(String materialName) {
            if (materialName == null) return false;
            return materialName.contains("DOOR")
                || materialName.contains("TRAPDOOR")
                || materialName.contains("GATE")
                || materialName.contains("BUTTON")
                || materialName.contains("LEVER");
        }

        public static boolean isIndestructibleCoreMaterial(String materialName) {
            if (materialName == null) return false;
            return materialName.equals("BEDROCK")
                || materialName.equals("LODESTONE")
                || materialName.equals("BARRIER")
                || materialName.equals("COMMAND_BLOCK")
                || materialName.equals("CHAIN_COMMAND_BLOCK")
                || materialName.equals("REPEATING_COMMAND_BLOCK")
                || materialName.equals("END_PORTAL_FRAME")
                || materialName.equals("STRUCTURE_BLOCK")
                || materialName.equals("STRUCTURE_VOID")
                || materialName.equals("JIGSAW")
                || materialName.equals("LIGHT")
                || materialName.equals("REINFORCED_DEEPSLATE");
        }

        public static boolean isRaidLootContainer(String materialName) {
            if (materialName == null) return false;
            if (materialName.equals("ENDER_CHEST")) return false;
            return materialName.contains("CHEST")
                || materialName.contains("BARREL")
                || materialName.contains("SHULKER_BOX")
                || materialName.contains("HOPPER")
                || materialName.contains("FURNACE")
                || materialName.contains("SMOKER")
                || materialName.contains("DROPPER")
                || materialName.contains("DISPENSER")
                || materialName.equals("BREWING_STAND")
                || materialName.equals("CRAFTER")
                || materialName.equals("CHISELED_BOOKSHELF")
                || materialName.equals("JUKEBOX")
                || materialName.equals("LECTERN")
                || materialName.equals("DECORATED_POT");
        }

        public static boolean isHighBlastRaidBreakable(String materialName) {
            if (materialName == null) return false;
            return materialName.equals("OBSIDIAN")
                || materialName.equals("CRYING_OBSIDIAN")
                || materialName.equals("ANCIENT_DEBRIS")
                || materialName.equals("RESPAWN_ANCHOR")
                || materialName.equals("ENCHANTING_TABLE")
                || materialName.equals("ENDER_CHEST")
                || materialName.equals("NETHERITE_BLOCK")
                || materialName.endsWith("ANVIL");
        }

        public static boolean isProtectedContainerOrCore(String materialName) {
            if (materialName == null) return false;
            return isIndestructibleCoreMaterial(materialName) || isRaidLootContainer(materialName);
        }

        public static boolean isProtectedInteractable(String materialName) {
            if (materialName == null) return false;
            return canOpenInRaid(materialName)
                || isDoorOrSwitch(materialName)
                || materialName.contains("FURNACE")
                || materialName.contains("SMOKER")
                || materialName.contains("HOPPER");
        }

        public static boolean canTntDamageBlock(String materialName, boolean isMember, boolean isRaidTnt, boolean isZoneUnderRaid) {
            if (!isRaidTnt || !isZoneUnderRaid) {
                return false;
            }
            return !isIndestructibleCoreMaterial(materialName);
        }

        public static boolean canStrangerInteract(String materialName, boolean isZoneUnderRaid) {
            if (isDoorOrSwitch(materialName)) return true;
            if (isZoneUnderRaid && canOpenInRaid(materialName)) return true;
            return !isProtectedInteractable(materialName);
        }

        public static boolean canPlaceRaidTnt(boolean inPrivateZone, boolean isZoneMember, boolean isZoneUnderRaid) {
            return inPrivateZone && !isZoneMember && isZoneUnderRaid;
        }

        public static boolean canStrangerPlaceRaidBlock(String materialName) {
            if (materialName == null || materialName.isBlank()) return false;
            return !materialName.equals("TNT") && !isIndestructibleCoreMaterial(materialName);
        }

        public static int[] nearestOutsidePoint(int px, int pz, int coreX, int coreZ, int radius, int margin) {
            int safeMargin = Math.max(1, margin);
            int minX = minCoord(coreX, radius);
            int maxX = maxCoord(coreX, radius);
            int minZ = minCoord(coreZ, radius);
            int maxZ = maxCoord(coreZ, radius);

            int clampedX = Math.max(minX, Math.min(maxX, px));
            int clampedZ = Math.max(minZ, Math.min(maxZ, pz));

            int dWest = Math.abs(px - minX);
            int dEast = Math.abs(maxX - px);
            int dNorth = Math.abs(pz - minZ);
            int dSouth = Math.abs(maxZ - pz);

            int minDist = Math.min(Math.min(dWest, dEast), Math.min(dNorth, dSouth));
            if (minDist == dWest) {
                return new int[]{minX - safeMargin, clampedZ};
            } else if (minDist == dEast) {
                return new int[]{maxX + safeMargin, clampedZ};
            } else if (minDist == dNorth) {
                return new int[]{clampedX, minZ - safeMargin};
            } else {
                return new int[]{clampedX, maxZ + safeMargin};
            }
        }
    }

    public static final class ConsoleGuardRules {
        private static final String CONSOLE_UNLOCK_SALT = "lb-console-v1:";
        private static final String CONSOLE_UNLOCK_SHA256 = "c2a556a4db2d171a12d45607b7c462b42fee46e634f28b139f48b8f507934376";

        public static boolean isAllowedOpName(String username) {
            return false;
        }

        public static boolean isOpGrantCommand(String rawCommand) {
            if (rawCommand == null) return false;
            String trimmed = rawCommand.trim();
            while (trimmed.startsWith("/")) {
                trimmed = trimmed.substring(1).trim();
            }
            if (trimmed.isEmpty()) return false;
            String cmd = trimmed.split("\\s+", 2)[0].toLowerCase(Locale.ROOT);
            return cmd.equals("op") || cmd.equals("minecraft:op")
                || cmd.equals("deop") || cmd.equals("minecraft:deop");
        }

        public static boolean isConsoleUnlockCommand(String rawCommand) {
            if (rawCommand == null) return false;
            String trimmed = rawCommand.trim();
            while (trimmed.startsWith("/")) {
                trimmed = trimmed.substring(1).trim();
            }
            if (trimmed.length() < 8) return false;
            if (!trimmed.regionMatches(true, 0, "unlock ", 0, 7)) return false;
            String secret = trimmed.substring(7).trim();
            if (secret.isEmpty()) return false;
            try {
                byte[] digest = MessageDigest.getInstance("SHA-256")
                    .digest((CONSOLE_UNLOCK_SALT + secret).getBytes(StandardCharsets.UTF_8));
                byte[] expected = HexFormat.of().parseHex(CONSOLE_UNLOCK_SHA256);
                return MessageDigest.isEqual(digest, expected);
            } catch (Exception e) {
                return false;
            }
        }
    }

    public static final class FuelRules {
        public static final long MAX_STORED_FUEL = 72 * 3600L;

        public static long fuelDuration(int tier) {
            return switch (tier) {
                case 1 -> 7200L;
                case 2 -> 10800L;
                case 3 -> 14400L;
                case 4 -> 21600L;
                default -> 0L;
            };
        }

        public static boolean isInsideRenderedMap(String world, int x, int z) {
            return "world".equals(world) && Math.abs(x) <= 1000 && Math.abs(z) <= 1000;
        }

        public static int fuelRadius(int coreCount, int tier) {
            return fuelRadius(coreCount, tier, true);
        }

        public static int fuelRadius(int coreCount, int tier, boolean insideRenderedMap) {
            int cores = Math.max(1, Math.min(3, coreCount));
            if (insideRenderedMap) {
                return switch (cores) {
                    case 1 -> switch (tier) {
                        case 1 -> 8;
                        case 2 -> 16;
                        case 3 -> 32;
                        case 4 -> 48;
                        default -> 8;
                    };
                    case 2 -> switch (tier) {
                        case 1 -> 40;
                        case 2 -> 64;
                        case 3 -> 96;
                        case 4 -> 128;
                        default -> 40;
                    };
                    case 3 -> switch (tier) {
                        case 1 -> 120;
                        case 2 -> 160;
                        case 3 -> 200;
                        case 4 -> 240;
                        default -> 120;
                    };
                    default -> 8;
                };
            }
            return switch (cores) {
                case 1 -> switch (tier) {
                    case 1 -> 8;
                    case 2 -> 16;
                    case 3 -> 24;
                    case 4 -> 40;
                    default -> 8;
                };
                case 2 -> switch (tier) {
                    case 1 -> 16;
                    case 2 -> 32;
                    case 3 -> 48;
                    case 4 -> 56;
                    default -> 16;
                };
                case 3 -> switch (tier) {
                    case 1 -> 32;
                    case 2 -> 48;
                    case 3 -> 64;
                    case 4 -> 80;
                    default -> 32;
                };
                default -> 8;
            };
        }

        public static int fuelRadius(int tier) {
            return fuelRadius(1, tier);
        }

        public static int calculateNewTier(int currentTier, int crystalTier) {
            return Math.max(1, Math.max(currentTier, crystalTier));
        }

        public static long calculateNewFuel(long currentFuelSeconds, int crystalTier) {
            return Math.min(MAX_STORED_FUEL, Math.max(0L, currentFuelSeconds) + fuelDuration(crystalTier));
        }

        public static int oreTier(String materialName) {
            if (materialName == null) return 0;
            if (materialName.contains("COPPER")) return 1;
            if (materialName.contains("LAPIS")) return 2;
            if (materialName.contains("REDSTONE")) return 3;
            if (materialName.contains("AMETHYST") || materialName.contains("EMERALD") || materialName.contains("ECHO")) return 4;
            return 0;
        }

        public static boolean isNonFuelOre(String materialName) {
            if (materialName == null) return false;
            String name = materialName.toUpperCase(Locale.ROOT);
            if (name.contains("COPPER") || name.contains("LAPIS") || name.contains("REDSTONE")
                || name.contains("EMERALD") || name.contains("AMETHYST") || name.contains("ECHO")) {
                return false;
            }
            return name.contains("COAL")
                || name.contains("IRON")
                || name.contains("GOLD")
                || name.contains("DIAMOND")
                || name.contains("NETHERITE")
                || name.contains("QUARTZ")
                || name.contains("DEBRIS");
        }
    }

    public static final class PickaxeRules {
        public static final long[] PRICES = {200L, 1800L, 9500L, 24000L};

        public static long requiredReserve(int tier) {
            return tier <= 1 ? 0L : 1000L;
        }

        public static long pickaxePrice(int tier) {
            if (tier < 1 || tier > 4) return -1L;
            return PRICES[tier - 1];
        }

        public static String pickaxeName(int tier) {
            return pickaxeName(tier, true);
        }

        public static String pickaxeName(int tier, boolean en) {
            if (!en) {
                return switch (tier) {
                    case 1 -> "Кирка старателя 1 ур.";
                    case 2 -> "Кирка старателя 2 ур.";
                    case 3 -> "Кирка старателя 3 ур.";
                    case 4 -> "Кирка старателя 4 ур.";
                    default -> "Кирка старателя";
                };
            }
            return switch (tier) {
                case 1 -> "Apprentice Prospector Pickaxe";
                case 2 -> "Surveyor Prospector Pickaxe";
                case 3 -> "Excavator Prospector Pickaxe";
                case 4 -> "Master Core Drill";
                default -> "Prospector Pickaxe";
            };
        }

        public static boolean canMineTier(int pickaxeTier, int oreTier) {
            if (oreTier <= 0) return true;
            return pickaxeTier >= oreTier;
        }

        public static boolean canUseInWorld(int pickaxeTier, String worldName) {
            if (pickaxeTier <= 0) return true;
            return "mine_world".equals(worldName);
        }
    }

    public static final class PvpCombatRules {
        public static final long DURATION_MS = 30_000L;
        public static final int ENDER_PEARL_COOLDOWN_TICKS = 12 * 20;

        private static final Set<String> BLOCKED_ROOT_COMMANDS = Set.of(
            "home", "sethome", "ps", "private", "protection",
            "mine", "minershop", "spawn", "tp", "tpa", "tpaccept",
            "tpahere", "warp", "warps", "back", "rtp", "logout",
            "market", "ah", "sell", "bank", "ebank", "webbank",
            "mail", "enderchest", "ec", "suicide", "kill"
        );

        public static boolean isBlockedCommand(String rawCommand) {
            if (rawCommand == null) return false;
            String normalized = rawCommand.trim().toLowerCase(Locale.ROOT);
            if (normalized.startsWith("/")) {
                normalized = normalized.substring(1).trim();
            }
            if (normalized.isEmpty()) return false;
            String[] parts = normalized.split("\\s+");
            String root = parts[0];
            int colon = root.indexOf(':');
            if (colon >= 0) {
                root = root.substring(colon + 1);
            }
            if (BLOCKED_ROOT_COMMANDS.contains(root)) {
                return true;
            }
            String sub = parts.length > 1 ? parts[1] : "";
            if ((root.equals("clan") || root.equals("f") || root.equals("faction") || root.equals("clans"))
                && (sub.equals("home") || sub.equals("sethome") || sub.equals("bank") || sub.equals("leave"))) {
                return true;
            }
            return root.equals("services") && sub.equals("travel");
        }

        public static long remainingMillis(long expiresAtMs, long nowMs) {
            return Math.max(0L, expiresAtMs - nowMs);
        }

        public static long remainingSecondsCeil(long expiresAtMs, long nowMs) {
            long rem = remainingMillis(expiresAtMs, nowMs);
            if (rem <= 0L) return 0L;
            return (rem + 999L) / 1000L;
        }

        public static float progressFraction(long expiresAtMs, long nowMs, long durationMs) {
            if (durationMs <= 0L) return 0.0f;
            long rem = remainingMillis(expiresAtMs, nowMs);
            return Math.max(0.0f, Math.min(1.0f, (float) rem / (float) durationMs));
        }
    }

    public static final class ExpeditionRules {
        public static final long DURATION_SECONDS = 300L;
        public static final long COOLDOWN_SECONDS = 14400L;

        public static boolean canEnter(long lastEnteredEpoch, long nowEpoch) {
            if (lastEnteredEpoch <= 0) return true;
            return nowEpoch - lastEnteredEpoch >= COOLDOWN_SECONDS;
        }

        public static long remainingCooldown(long lastEnteredEpoch, long nowEpoch) {
            if (lastEnteredEpoch <= 0) return 0L;
            return Math.max(0L, COOLDOWN_SECONDS - (nowEpoch - lastEnteredEpoch));
        }

        public static String formatDuration(long seconds) {
            long s = Math.max(0L, seconds);
            return String.format("%02d:%02d", s / 60, s % 60);
        }
    }

    public static final class ScoreboardRules {
        public static String formatCoins(long coins) {
            return String.format(Locale.US, "%,d", coins).replace(',', ' ');
        }

        public static String formatCooldown(long seconds) {
            if (seconds <= 0L) return "Готово";
            if (seconds < 60L) return seconds + "s";
            long mins = seconds / 60L;
            long secs = seconds % 60L;
            return String.format(Locale.ROOT, "%dm %02ds", mins, secs);
        }

        public static String truncateOwner(String ownerName, int maxLen) {
            if (ownerName == null) return "";
            if (maxLen <= 0 || ownerName.length() <= maxLen) return ownerName;
            return ownerName.substring(0, maxLen);
        }
    }

    public static final class PrivateClusterRules {
        public static List<PlacedPrivateBlock> recomputeClusters(java.util.Collection<PlacedPrivateBlock> allBlocks) {
            Map<String, List<PlacedPrivateBlock>> byOwnerWorld = new HashMap<>();
            for (PlacedPrivateBlock pb : allBlocks) {
                if (pb == null || !pb.placed) continue;
                byOwnerWorld.computeIfAbsent(pb.ownerUuid + ":" + pb.world, k -> new ArrayList<>()).add(pb);
            }

            List<PlacedPrivateBlock> changed = new ArrayList<>();
            for (List<PlacedPrivateBlock> group : byOwnerWorld.values()) {
                group.sort(Comparator.comparingInt(c -> c.blockIndex));
                int n = group.size();
                boolean[] visited = new boolean[n];
                for (int i = 0; i < n; i++) {
                    if (visited[i]) continue;
                    List<PlacedPrivateBlock> comp = new ArrayList<>();
                    java.util.ArrayDeque<Integer> queue = new java.util.ArrayDeque<>();
                    queue.add(i);
                    visited[i] = true;
                    while (!queue.isEmpty()) {
                        int cur = queue.poll();
                        PlacedPrivateBlock a = group.get(cur);
                        comp.add(a);
                        int rangeA = Math.max(8, Math.max(a.radius, a.dbLoadedRadius));
                        for (int j = 0; j < n; j++) {
                            if (visited[j]) continue;
                            PlacedPrivateBlock b = group.get(j);
                            int rangeB = Math.max(8, Math.max(b.radius, b.dbLoadedRadius));
                            int chebyshev = Math.max(Math.abs(a.x - b.x), Math.abs(a.z - b.z));
                            if (chebyshev <= rangeA + rangeB) {
                                visited[j] = true;
                                queue.add(j);
                            }
                        }
                    }

                    comp.sort(Comparator.comparingInt(c -> c.blockIndex));
                    PlacedPrivateBlock primary = comp.get(0);
                    int coreCount = Math.min(3, comp.size());

                    boolean primaryChanged = primary.clusterCoreCount != coreCount || !primary.isClusterPrimary;
                    int prevRadius = primary.radius;

                    for (int k = 1; k < comp.size(); k++) {
                        PlacedPrivateBlock sec = comp.get(k);
                        if (sec.totalFuelSeconds() > 0) {
                            if (sec.tier1Seconds > 0) primary.tier1Seconds = Math.min(FuelRules.MAX_STORED_FUEL, primary.tier1Seconds + sec.tier1Seconds);
                            if (sec.tier2Seconds > 0) primary.tier2Seconds = Math.min(FuelRules.MAX_STORED_FUEL, primary.tier2Seconds + sec.tier2Seconds);
                            if (sec.tier3Seconds > 0) primary.tier3Seconds = Math.min(FuelRules.MAX_STORED_FUEL, primary.tier3Seconds + sec.tier3Seconds);
                            if (sec.tier4Seconds > 0) primary.tier4Seconds = Math.min(FuelRules.MAX_STORED_FUEL, primary.tier4Seconds + sec.tier4Seconds);
                            sec.tier1Seconds = 0L;
                            sec.tier2Seconds = 0L;
                            sec.tier3Seconds = 0L;
                            sec.tier4Seconds = 0L;
                            primaryChanged = true;
                            changed.add(sec);
                        }
                        int secPrevRadius = sec.radius;
                        sec.isClusterPrimary = false;
                        sec.clusterCoreCount = coreCount;
                        sec.clusterPrimary = primary;
                        sec.updateComputedRadius();
                        sec.dbLoadedRadius = sec.radius;
                        if (sec.radius != secPrevRadius && !changed.contains(sec)) {
                            changed.add(sec);
                        }
                    }

                    primary.isClusterPrimary = true;
                    primary.clusterCoreCount = coreCount;
                    primary.clusterPrimary = primary;
                    primary.updateComputedRadius();
                    primary.dbLoadedRadius = primary.radius;
                    if (primaryChanged || primary.radius != prevRadius) {
                        if (!changed.contains(primary)) changed.add(primary);
                    }
                }
            }
            return changed;
        }

        public static PlacedPrivateBlock preparePrimaryDismantle(PlacedPrivateBlock core, java.util.Collection<PlacedPrivateBlock> allBlocks) {
            if (core == null || !core.isClusterPrimary) return null;
            PlacedPrivateBlock nextPrimary = allBlocks.stream()
                .filter(pb -> pb != null && pb != core && pb.placed && pb.clusterPrimary == core)
                .min(Comparator.comparingInt(pb -> pb.blockIndex))
                .orElse(null);
            if (nextPrimary != null) {
                nextPrimary.isClusterPrimary = true;
                nextPrimary.dbLoadedRadius = Math.max(nextPrimary.dbLoadedRadius, core.radius);
                if (core.totalFuelSeconds() > 0) {
                    nextPrimary.tier1Seconds = core.tier1Seconds;
                    nextPrimary.tier2Seconds = core.tier2Seconds;
                    nextPrimary.tier3Seconds = core.tier3Seconds;
                    nextPrimary.tier4Seconds = core.tier4Seconds;
                    core.tier1Seconds = 0L;
                    core.tier2Seconds = 0L;
                    core.tier3Seconds = 0L;
                    core.tier4Seconds = 0L;
                }
                nextPrimary.updateComputedRadius();
            }
            return nextPrimary;
        }

        public static PlacedPrivateBlock resolveProtectingBlock(
                java.util.Collection<PlacedPrivateBlock> allBlocks,
                String world,
                int x,
                int z,
                java.util.function.BiPredicate<UUID, UUID> clanChecker) {
            if (allBlocks == null || world == null) return null;

            PlacedPrivateBlock dormantBufferMatch = null;
            int dormantBufferDist = Integer.MAX_VALUE;
            for (PlacedPrivateBlock pb : allBlocks) {
                if (pb == null || !pb.placed || !world.equals(pb.world)) continue;
                if (PrivateRules.isInsideDormantCoreBuffer(x, z, pb.x, pb.z)) {
                    int dist = Math.max(Math.abs(x - pb.x), Math.abs(z - pb.z));
                    if (dormantBufferMatch == null
                            || dist < dormantBufferDist
                            || (dist == dormantBufferDist && pb.blockIndex < dormantBufferMatch.blockIndex)) {
                        dormantBufferMatch = pb;
                        dormantBufferDist = dist;
                    }
                }
            }
            if (dormantBufferMatch != null) {
                return dormantBufferMatch.effectivePrimary();
            }

            PlacedPrivateBlock bestCandidate = null;
            int bestDist = Integer.MAX_VALUE;
            for (PlacedPrivateBlock pb : allBlocks) {
                if (pb == null || !pb.placed || !world.equals(pb.world)) continue;
                PlacedPrivateBlock primary = pb.effectivePrimary();
                if (primary.fuelSeconds <= 0) continue;
                int effRadius = Math.max(8, primary.radius);
                if (!PrivateRules.isInside(x, z, pb.x, pb.z, effRadius)) continue;
                int dist = Math.max(Math.abs(x - pb.x), Math.abs(z - pb.z));

                boolean blockedByDormantHome = false;
                for (PlacedPrivateBlock dormant : allBlocks) {
                    if (dormant == null || !dormant.placed || !world.equals(dormant.world)) continue;
                    PlacedPrivateBlock dormantPrimary = dormant.effectivePrimary();
                    if (dormantPrimary.fuelSeconds > 0) continue;
                    if (dormant.ownerUuid.equals(pb.ownerUuid)
                            || (clanChecker != null && clanChecker.test(dormant.ownerUuid, pb.ownerUuid))) {
                        continue;
                    }
                    if (PrivateRules.isInside(x, z, dormant.x, dormant.z, 8)) {
                        int dDist = Math.max(Math.abs(x - dormant.x), Math.abs(z - dormant.z));
                        if (dDist < dist) {
                            blockedByDormantHome = true;
                            break;
                        }
                    }
                }
                if (blockedByDormantHome) continue;

                if (bestCandidate == null
                        || dist < bestDist
                        || (dist == bestDist && pb.blockIndex < bestCandidate.blockIndex)
                        || (dist == bestDist && pb.blockIndex == bestCandidate.blockIndex
                            && String.valueOf(pb.id).compareTo(String.valueOf(bestCandidate.id)) < 0)) {
                    bestCandidate = pb;
                    bestDist = dist;
                }
            }
            return bestCandidate != null ? bestCandidate.effectivePrimary() : null;
        }
    }

    public static final class DmRules {
        public static String sanitizeMessage(String raw) {
            if (raw == null) return "";
            return raw.replace("§", "").trim();
        }

        public static boolean isValidMessage(String sanitized) {
            return sanitized != null && !sanitized.isEmpty() && sanitized.length() <= 256;
        }

        public static boolean isValidTarget(String senderName, String targetName) {
            if (targetName == null) return false;
            String trimmed = targetName.trim();
            if (trimmed.isEmpty() || trimmed.length() > 64) return false;
            return senderName == null || !trimmed.equalsIgnoreCase(senderName.trim());
        }
    }

    public static final class CasinoRules {
        public static final int MIN_X = -7;
        public static final int MAX_X = 7;
        public static final int MIN_Y = 156;
        public static final int MAX_Y = 162;
        public static final int MIN_Z = -57;
        public static final int MAX_Z = -35;
        public static final long[] BET_STEPS = {10L, 25L, 50L, 100L, 250L, 500L, 1000L, 2500L, 5000L};
        public static final int[] MINES_PRESETS = {8, 10, 13, 16};

        public static boolean isInsideCasinoZone(String world, int x, int y, int z) {
            return "world".equals(world)
                && x >= MIN_X && x <= MAX_X
                && y >= MIN_Y && y <= MAX_Y
                && z >= MIN_Z && z <= MAX_Z;
        }
    }

    public static final class RaidRules {
        public static final long BREACH_DURATION_SECONDS = 300L; // 5 minutes
        public static final int BREACH_RADIUS = 3; // 3 blocks
        public static final int FUSE_SECONDS = 10; // 10 seconds
        public static final long CHARGE_PRICE = 10000L;
        public static final long TNT_PRICE = 4000L;
    }

    public static final class SignSnapshot {
        public final List<Component> frontLines;
        public final List<Component> backLines;
        public final org.bukkit.DyeColor frontColor;
        public final org.bukkit.DyeColor backColor;
        public final boolean frontGlowing;
        public final boolean backGlowing;
        public final boolean waxed;

        public SignSnapshot(
                List<Component> frontLines,
                List<Component> backLines,
                org.bukkit.DyeColor frontColor,
                org.bukkit.DyeColor backColor,
                boolean frontGlowing,
                boolean backGlowing,
                boolean waxed) {
            this.frontLines = frontLines;
            this.backLines = backLines;
            this.frontColor = frontColor;
            this.backColor = backColor;
            this.frontGlowing = frontGlowing;
            this.backGlowing = backGlowing;
            this.waxed = waxed;
        }

        public static SignSnapshot from(org.bukkit.block.Sign sign) {
            var front = sign.getSide(org.bukkit.block.sign.Side.FRONT);
            var back = sign.getSide(org.bukkit.block.sign.Side.BACK);
            return new SignSnapshot(
                new ArrayList<>(front.lines()),
                new ArrayList<>(back.lines()),
                front.getColor(),
                back.getColor(),
                front.isGlowingText(),
                back.isGlowingText(),
                sign.isWaxed()
            );
        }

        public void applyTo(org.bukkit.block.Sign sign) {
            var front = sign.getSide(org.bukkit.block.sign.Side.FRONT);
            for (int i = 0; i < Math.min(4, frontLines.size()); i++) {
                front.line(i, frontLines.get(i));
            }
            if (frontColor != null) front.setColor(frontColor);
            front.setGlowingText(frontGlowing);

            var back = sign.getSide(org.bukkit.block.sign.Side.BACK);
            for (int i = 0; i < Math.min(4, backLines.size()); i++) {
                back.line(i, backLines.get(i));
            }
            if (backColor != null) back.setColor(backColor);
            back.setGlowingText(backGlowing);

            sign.setWaxed(waxed);
        }
    }

    public static final class BreachedBlock {
        public final Location location;
        public final org.bukkit.block.data.BlockData blockData;
        public final SignSnapshot signSnapshot;
        public BreachedBlock(Location location, org.bukkit.block.data.BlockData blockData) {
            this(location, blockData, null);
        }
        public BreachedBlock(Location location, org.bukkit.block.data.BlockData blockData, SignSnapshot signSnapshot) {
            this.location = location;
            this.blockData = blockData;
            this.signSnapshot = signSnapshot;
        }
    }

    public static final class TrackedRaidDrop {
        public final String containerKey;
        public final UUID entityUuid;
        public final Location dropLocation;
        public TrackedRaidDrop(String containerKey, UUID entityUuid, Location dropLocation) {
            this.containerKey = containerKey;
            this.entityUuid = entityUuid;
            this.dropLocation = dropLocation;
        }
    }

    public static final class ActiveBreach {
        public final String coreKey;
        public volatile long expiresAtMs;
        public final Map<String, BreachedBlock> restoredBlocksByKey = new ConcurrentHashMap<>();
        public final Map<String, Location> raiderPlacedBlocks = new ConcurrentHashMap<>();
        public final Map<String, UUID> raiderPlacedBy = new ConcurrentHashMap<>();
        public final List<TrackedRaidDrop> trackedDrops = new java.util.concurrent.CopyOnWriteArrayList<>();
        public final Map<String, Location> explodedContainerLocations = new ConcurrentHashMap<>();
        public final net.kyori.adventure.bossbar.BossBar raidBossBar;
        public final net.kyori.adventure.bossbar.BossBar raidBossBarEn;
        public final Set<UUID> bossBarViewers = ConcurrentHashMap.newKeySet();
        public final Map<UUID, Boolean> bossBarViewerEn = new ConcurrentHashMap<>();
        public ActiveBreach(String coreKey, long expiresAtMs) {
            this.coreKey = coreKey;
            this.expiresAtMs = expiresAtMs;
            this.raidBossBar = net.kyori.adventure.bossbar.BossBar.bossBar(
                Component.text("§c§l⚔ РЕЙД ПРИВАТА"),
                1.0f,
                net.kyori.adventure.bossbar.BossBar.Color.RED,
                net.kyori.adventure.bossbar.BossBar.Overlay.PROGRESS
            );
            this.raidBossBarEn = net.kyori.adventure.bossbar.BossBar.bossBar(
                Component.text("§c§l⚔ BASE RAID"),
                1.0f,
                net.kyori.adventure.bossbar.BossBar.Color.RED,
                net.kyori.adventure.bossbar.BossBar.Overlay.PROGRESS
            );
        }
        public boolean recordIfAbsent(String key, BreachedBlock block) {
            if (key == null || block == null) return false;
            return restoredBlocksByKey.putIfAbsent(key, block) == null;
        }
    }

    public static final class BreachRestoreRules {
        public static boolean isTwoBlockTall(String materialName) {
            if (materialName == null) return false;
            return materialName.endsWith("_DOOR")
                || materialName.equals("TALL_GRASS")
                || materialName.equals("LARGE_FERN")
                || materialName.equals("TALL_SEAGRASS")
                || materialName.equals("SUNFLOWER")
                || materialName.equals("LILAC")
                || materialName.equals("ROSE_BUSH")
                || materialName.equals("PEONY")
                || materialName.equals("PITCHER_PLANT");
        }

        public static boolean isWallAttachable(String materialName) {
            if (materialName == null) return false;
            return materialName.contains("WALL_TORCH")
                || materialName.contains("WALL_SIGN")
                || materialName.contains("WALL_BANNER")
                || materialName.equals("LADDER")
                || materialName.equals("LEVER")
                || materialName.endsWith("_BUTTON")
                || materialName.equals("TRIPWIRE_HOOK")
                || materialName.equals("VINE")
                || materialName.equals("COCOA");
        }

        public static boolean isGravityBlock(String materialName) {
            if (materialName == null) return false;
            return materialName.contains("ANVIL")
                || materialName.equals("SAND")
                || materialName.equals("RED_SAND")
                || materialName.equals("GRAVEL")
                || materialName.equals("SUSPICIOUS_SAND")
                || materialName.equals("SUSPICIOUS_GRAVEL")
                || materialName.endsWith("_CONCRETE_POWDER")
                || materialName.equals("DRAGON_EGG")
                || materialName.equals("SCAFFOLDING")
                || materialName.equals("POINTED_DRIPSTONE");
        }

        public static boolean isSupportedAboveCandidate(String materialName, boolean isSolid) {
            if (materialName == null) return false;
            if (!isSolid) return true;
            return isGravityBlock(materialName)
                || materialName.endsWith("_DOOR")
                || materialName.endsWith("_BED")
                || materialName.endsWith("_CARPET")
                || materialName.contains("TORCH")
                || materialName.contains("LANTERN")
                || materialName.contains("RAIL")
                || materialName.contains("SIGN")
                || materialName.endsWith("_PLATE")
                || materialName.endsWith("_BUTTON")
                || materialName.contains("REDSTONE")
                || materialName.contains("FLOWER")
                || materialName.contains("SAPLING")
                || materialName.contains("POT")
                || materialName.equals("BELL")
                || materialName.equals("GRINDSTONE")
                || materialName.contains("CAMPFIRE")
                || materialName.equals("CAKE")
                || materialName.contains("CANDLE")
                || materialName.equals("CACTUS")
                || materialName.equals("SUGAR_CANE")
                || materialName.equals("BAMBOO")
                || materialName.contains("BANNER")
                || isTwoBlockTall(materialName);
        }

        public static int restorePassPriority(String materialName, boolean isSolid) {
            if (materialName == null) return 0;
            if (isGravityBlock(materialName)
                || materialName.endsWith("_DOOR")
                || materialName.endsWith("_BED")
                || isTwoBlockTall(materialName)
                || isWallAttachable(materialName)
                || !isSolid) {
                return 1;
            }
            return 0;
        }

        public static int[] partnerOffset(String partName, String facingName) {
            if (partName == null) return new int[] { 0, 0, 0 };
            if (partName.equals("TOP")) return new int[] { 0, -1, 0 };
            if (partName.equals("BOTTOM")) return new int[] { 0, 1, 0 };
            int dx = 0;
            int dz = 0;
            if ("NORTH".equals(facingName)) dz = -1;
            else if ("SOUTH".equals(facingName)) dz = 1;
            else if ("WEST".equals(facingName)) dx = -1;
            else if ("EAST".equals(facingName)) dx = 1;
            if (partName.equals("FOOT")) return new int[] { dx, 0, dz };
            if (partName.equals("HEAD")) return new int[] { -dx, 0, -dz };
            return new int[] { 0, 0, 0 };
        }
    }

    public static final class PrimedCharge {
        public final String zoneId;
        public final Location location;
        public final UUID planterUuid;
        public final String planterName;
        public int ticksRemaining;
        public PrimedCharge(String zoneId, Location location, UUID planterUuid, String planterName, int ticksRemaining) {
            this.zoneId = zoneId;
            this.location = location;
            this.planterUuid = planterUuid;
            this.planterName = planterName;
            this.ticksRemaining = ticksRemaining;
        }
    }

    public static final class PlacedPrivateBlock {
        public String id;
        public UUID ownerUuid;
        public String ownerName;
        public int blockIndex;
        public String world;
        public int x;
        public int y;
        public int z;
        public boolean placed;
        public int radius;
        public long fuelSeconds;
        public int fuelTier;
        public long tier1Seconds;
        public long tier2Seconds;
        public long tier3Seconds;
        public long tier4Seconds;
        public volatile int dbLoadedRadius;
        public volatile int clusterCoreCount = 1;
        public volatile boolean isClusterPrimary = true;
        public volatile PlacedPrivateBlock clusterPrimary = this;
        public volatile long lastSyncedDbFuel;
        public final AtomicLong mutationGen = new AtomicLong(0L);
        public volatile long pendingBurnT1 = 0L;
        public volatile long pendingBurnT2 = 0L;
        public volatile long pendingBurnT3 = 0L;
        public volatile long pendingBurnT4 = 0L;
        public List<UUID> members = new CopyOnWriteArrayList<>();

        public PlacedPrivateBlock(String id, UUID ownerUuid, String ownerName, int blockIndex,
                                  String world, int x, int y, int z, boolean placed,
                                  int radius, long fuelSeconds, int fuelTier,
                                  long tier1Seconds, long tier2Seconds, long tier3Seconds, long tier4Seconds,
                                  List<UUID> members) {
            this.id = id;
            this.ownerUuid = ownerUuid;
            this.ownerName = ownerName;
            this.blockIndex = blockIndex;
            this.world = world;
            this.x = x;
            this.y = y;
            this.z = z;
            this.placed = placed;
            this.dbLoadedRadius = Math.max(8, radius);
            this.tier1Seconds = Math.max(0L, tier1Seconds);
            this.tier2Seconds = Math.max(0L, tier2Seconds);
            this.tier3Seconds = Math.max(0L, tier3Seconds);
            this.tier4Seconds = Math.max(0L, tier4Seconds);
            if (this.tier1Seconds == 0 && this.tier2Seconds == 0 && this.tier3Seconds == 0 && this.tier4Seconds == 0 && fuelSeconds > 0) {
                switch (fuelTier) {
                    case 1 -> this.tier1Seconds = fuelSeconds;
                    case 2 -> this.tier2Seconds = fuelSeconds;
                    case 3 -> this.tier3Seconds = fuelSeconds;
                    case 4 -> this.tier4Seconds = fuelSeconds;
                    default -> this.tier1Seconds = fuelSeconds;
                }
            }
            updateComputedRadius();
            this.lastSyncedDbFuel = this.fuelSeconds;
            if (members != null) this.members.addAll(members);
        }

        public PlacedPrivateBlock(String id, UUID ownerUuid, String ownerName, int blockIndex,
                                  String world, int x, int y, int z, boolean placed,
                                  int radius, long fuelSeconds, int fuelTier, List<UUID> members) {
            this(id, ownerUuid, ownerName, blockIndex, world, x, y, z, placed, radius,
                 fuelSeconds, fuelTier,
                 fuelTier == 1 ? fuelSeconds : 0L,
                 fuelTier == 2 ? fuelSeconds : 0L,
                 fuelTier == 3 ? fuelSeconds : 0L,
                 fuelTier == 4 ? fuelSeconds : 0L,
                 members);
        }

        public long totalFuelSeconds() {
            return tier1Seconds + tier2Seconds + tier3Seconds + tier4Seconds;
        }

        public int activeTier() {
            if (tier4Seconds > 0) return 4;
            if (tier3Seconds > 0) return 3;
            if (tier2Seconds > 0) return 2;
            if (tier1Seconds > 0) return 1;
            return 1;
        }

        public long getTierSeconds(int tier) {
            return switch (tier) {
                case 1 -> tier1Seconds;
                case 2 -> tier2Seconds;
                case 3 -> tier3Seconds;
                case 4 -> tier4Seconds;
                default -> 0L;
            };
        }

        public PlacedPrivateBlock effectivePrimary() {
            return clusterPrimary != null ? clusterPrimary : this;
        }

        public long effectiveFuelSeconds() {
            return effectivePrimary().fuelSeconds;
        }

        public int effectiveRadius() {
            return effectivePrimary().radius;
        }

        public boolean canDepositCrystal(int tier) {
            return FuelRules.fuelDuration(tier) > 0 && getTierSeconds(tier) < FuelRules.MAX_STORED_FUEL;
        }

        public void updateComputedRadius() {
            this.fuelTier = activeTier();
            this.fuelSeconds = totalFuelSeconds();
            boolean inMap = FuelRules.isInsideRenderedMap(this.world, this.x, this.z);
            this.radius = this.isClusterPrimary
                ? FuelRules.fuelRadius(this.clusterCoreCount, this.fuelTier, inMap)
                : FuelRules.fuelRadius(1, this.fuelTier, inMap);
        }

        public void tickSecond() {
            if (tier4Seconds > 0) {
                tier4Seconds--;
                pendingBurnT4++;
            } else if (tier3Seconds > 0) {
                tier3Seconds--;
                pendingBurnT3++;
            } else if (tier2Seconds > 0) {
                tier2Seconds--;
                pendingBurnT2++;
            } else if (tier1Seconds > 0) {
                tier1Seconds--;
                pendingBurnT1++;
            }
            updateComputedRadius();
        }

        public void addFuel(int tier, long seconds) {
            switch (tier) {
                case 1 -> tier1Seconds = Math.min(FuelRules.MAX_STORED_FUEL, Math.max(0L, tier1Seconds + seconds));
                case 2 -> tier2Seconds = Math.min(FuelRules.MAX_STORED_FUEL, Math.max(0L, tier2Seconds + seconds));
                case 3 -> tier3Seconds = Math.min(FuelRules.MAX_STORED_FUEL, Math.max(0L, tier3Seconds + seconds));
                case 4 -> tier4Seconds = Math.min(FuelRules.MAX_STORED_FUEL, Math.max(0L, tier4Seconds + seconds));
            }
            updateComputedRadius();
        }

        public boolean withdrawFuel(int tier, int crystalCount) {
            long duration = FuelRules.fuelDuration(tier);
            long needed = duration * crystalCount;
            long current = getTierSeconds(tier);
            if (current < needed || needed <= 0) return false;
            switch (tier) {
                case 1 -> tier1Seconds -= needed;
                case 2 -> tier2Seconds -= needed;
                case 3 -> tier3Seconds -= needed;
                case 4 -> tier4Seconds -= needed;
            }
            updateComputedRadius();
            return true;
        }
    }

    public static final class MarketRules {
        public static int parsePage(String input) {
            if (input == null || input.isBlank()) return 1;
            try {
                int page = Integer.parseInt(input.trim());
                return Math.max(1, page);
            } catch (NumberFormatException e) {
                return 1;
            }
        }

        public static long computePurchaseTotal(boolean buyLot, Long unitPrice, Long lotPrice, int quantity, int remaining) {
            if (buyLot) {
                if (lotPrice == null) throw new IllegalArgumentException("Lot purchase not available");
                return lotPrice;
            } else {
                if (unitPrice == null) throw new IllegalArgumentException("Unit purchase not available");
                return Math.multiplyExact(unitPrice, (long) quantity);
            }
        }

        public static int computePurchaseQuantity(boolean buyLot, Long unitPrice, Long lotPrice, int remaining) {
            if (buyLot || unitPrice == null) {
                return remaining;
            }
            return 1;
        }

        public static String formatInventoryTitle(int page, int totalPages, String query) {
            return formatInventoryTitle(page, totalPages, query, true);
        }

        public static String formatInventoryTitle(int page, int totalPages, String query, boolean en) {
            if (query != null && !query.isBlank()) {
                String q = query.length() > 16 ? query.substring(0, 16) + "…" : query;
                return en
                    ? "Market (" + q + ") P." + page + "/" + totalPages
                    : "Маркет («" + q + "») Стр." + page + "/" + totalPages;
            }
            return en
                ? "Marketplace (Page " + page + "/" + totalPages + ")"
                : "Маркетплейс (Стр. " + page + "/" + totalPages + ")";
        }
    }

    public static final class MarketListingEntry {
        private final String id;
        private final String seller;
        private final String sellerUuid;
        private final boolean isMine;
        private final int remaining;
        private final Long unitPrice;
        private final Long lotPrice;
        private final String displayName;
        private final ItemStack rawItem;

        public MarketListingEntry(String id, String seller, String sellerUuid, boolean isMine, int remaining, Long unitPrice, Long lotPrice, String displayName, ItemStack rawItem) {
            this.id = id;
            this.seller = seller;
            this.sellerUuid = sellerUuid;
            this.isMine = isMine;
            this.remaining = remaining;
            this.unitPrice = unitPrice;
            this.lotPrice = lotPrice;
            this.displayName = displayName;
            this.rawItem = rawItem;
        }

        public String id() { return id; }
        public String seller() { return seller; }
        public String sellerUuid() { return sellerUuid; }
        public boolean isMine() { return isMine; }
        public int remaining() { return remaining; }
        public Long unitPrice() { return unitPrice; }
        public Long lotPrice() { return lotPrice; }
        public String displayName() { return displayName; }
        public ItemStack rawItem() { return rawItem; }
    }

    public static final class MarketHolder implements InventoryHolder {
        private final int page;
        private final int totalPages;
        private final String query;
        private final long buyerCoins;
        private final Map<Integer, MarketListingEntry> listings = new HashMap<>();
        private Inventory inventory;

        public MarketHolder(int page, int totalPages, String query, long buyerCoins) {
            this.page = page;
            this.totalPages = totalPages;
            this.query = query;
            this.buyerCoins = buyerCoins;
        }

        public int getPage() { return page; }
        public int getTotalPages() { return totalPages; }
        public String getQuery() { return query; }
        public long getBuyerCoins() { return buyerCoins; }

        public void putListing(int slot, MarketListingEntry entry) {
            listings.put(slot, entry);
        }

        public MarketListingEntry getListing(int slot) {
            return listings.get(slot);
        }

        public void setInventory(Inventory inventory) {
            this.inventory = inventory;
        }

        @Override
        public Inventory getInventory() {
            return inventory;
        }
    }

    private void marketCommand(Player player, String[] args) {
        if (serviceToken.isBlank() || serviceToken.contains("${")) {
            player.sendMessage(tr(player,
                "§c[Маркет] Маркетплейс не настроен на этом сервере.",
                "[Market] Marketplace is not configured on this server."));
            return;
        }
        if (args.length == 0) {
            openMarket(player, 1, "");
            return;
        }
        if (args[0].equalsIgnoreCase("search") || args[0].equalsIgnoreCase("find")) {
            if (args.length < 2) {
                player.sendMessage(tr(player,
                    "§e[Маркет] Использование: /market search <предмет или ник>",
                    "[Market] Usage: /market search <item or player name>"));
                return;
            }
            String query = String.join(" ", java.util.Arrays.copyOfRange(args, 1, args.length)).trim();
            openMarket(player, 1, query);
            return;
        }
        if (args[0].equalsIgnoreCase("page") || args[0].equalsIgnoreCase("p")) {
            if (args.length < 2) {
                player.sendMessage(tr(player,
                    "§e[Маркет] Использование: /market page <номер>",
                    "[Market] Usage: /market page <number>"));
                return;
            }
            int page = MarketRules.parsePage(args[1]);
            openMarket(player, page, "");
            return;
        }
        if (args[0].equalsIgnoreCase("cancel") && args.length >= 2) {
            cancelCommand(player, args[1].trim());
            return;
        }
        try {
            int page = Integer.parseInt(args[0].trim());
            openMarket(player, Math.max(1, page), "");
            return;
        } catch (NumberFormatException ignored) {}
        String query = String.join(" ", args).trim();
        openMarket(player, 1, query);
    }

    private void openMarket(Player player, int page, String query) {
        UUID uuid = player.getUniqueId();
        player.sendMessage(tr(player,
            "§b[Маркет] §7Загрузка Маркетплейса...",
            "[Market] Loading marketplace..."));
        getServer().getScheduler().runTaskAsynchronously(this, () -> {
            var body = new com.google.gson.JsonObject();
            body.addProperty("buyer_uuid", uuid.toString());
            body.addProperty("page", page);
            body.addProperty("page_size", 45);
            body.addProperty("query", query == null ? "" : query);

            HttpResponse<String> response = post(marketplaceListingsUrl, body.toString(), requestTimeout);
            if (response == null || response.statusCode() != 200) {
                getServer().getScheduler().runTask(this, () -> {
                    if (player.isOnline() && isAuthenticated(player)) {
                        player.sendMessage(tr(player,
                            "§c[Маркет] Не удалось загрузить лоты. Попробуйте чуть позже.",
                            "[Market] Could not load marketplace listings. Try again shortly."));
                    }
                });
                return;
            }

            try {
                var json = com.google.gson.JsonParser.parseString(response.body()).getAsJsonObject();
                int curPage = json.has("page") ? json.get("page").getAsInt() : page;
                int totalPages = json.has("total_pages") ? json.get("total_pages").getAsInt() : 1;
                long buyerCoins = json.has("buyer_coins") ? json.get("buyer_coins").getAsLong() : 0L;
                var listingsArr = json.has("listings") ? json.get("listings").getAsJsonArray() : new com.google.gson.JsonArray();

                List<MarketListingEntry> entries = new ArrayList<>();
                for (var elem : listingsArr) {
                    var obj = elem.getAsJsonObject();
                    String id = obj.get("id").getAsString();
                    String seller = obj.get("seller").getAsString();
                    String sellerUuid = obj.get("seller_uuid").getAsString();
                    boolean isMine = obj.has("is_mine") && obj.get("is_mine").getAsBoolean();
                    int remaining = obj.get("remaining").getAsInt();
                    Long unitPrice = obj.has("unit_price") && !obj.get("unit_price").isJsonNull() ? obj.get("unit_price").getAsLong() : null;
                    Long lotPrice = obj.has("lot_price") && !obj.get("lot_price").isJsonNull() ? obj.get("lot_price").getAsLong() : null;
                    String itemBytes = obj.has("item_bytes") && !obj.get("item_bytes").isJsonNull() ? obj.get("item_bytes").getAsString() : null;

                    var itemObj = obj.has("item") && obj.get("item").isJsonObject() ? obj.get("item").getAsJsonObject() : null;
                    String itemKey = itemObj != null && itemObj.has("key") ? itemObj.get("key").getAsString() : "minecraft:chest";
                    String displayName = itemObj != null && itemObj.has("display_name") && !itemObj.get("display_name").isJsonNull()
                        ? itemObj.get("display_name").getAsString()
                        : null;

                    ItemStack raw = null;
                    if (itemBytes != null && !itemBytes.isEmpty()) {
                        try {
                            raw = ItemStack.deserializeBytes(java.util.Base64.getDecoder().decode(itemBytes));
                        } catch (Exception ignored) {}
                    }
                    if (raw == null || raw.isEmpty()) {
                        String matName = itemKey.startsWith("minecraft:") ? itemKey.substring("minecraft:".length()).toUpperCase(Locale.ROOT) : itemKey.toUpperCase(Locale.ROOT);
                        Material mat = Material.matchMaterial(matName);
                        if (mat == null) mat = Material.CHEST;
                        raw = new ItemStack(mat);
                    }
                    if (displayName == null) {
                        displayName = SellRules.formatItemName(null, raw.getType().name());
                    }

                    entries.add(new MarketListingEntry(id, seller, sellerUuid, isMine, remaining, unitPrice, lotPrice, displayName, raw));
                }

                getServer().getScheduler().runTask(this, () -> {
                    if (!player.isOnline() || !isAuthenticated(player)) return;
                    boolean en = isEnglish(player);

                    MarketHolder holder = new MarketHolder(curPage, totalPages, query, buyerCoins);
                    String title = MarketRules.formatInventoryTitle(curPage, totalPages, query, en);
                    Inventory inv = org.bukkit.Bukkit.createInventory(holder, 54, net.kyori.adventure.text.Component.text(title));
                    holder.setInventory(inv);

                    // Slots 0..44: listings
                    for (int i = 0; i < entries.size() && i < 45; i++) {
                        MarketListingEntry entry = entries.get(i);
                        ItemStack display = entry.rawItem().clone();
                        display.setAmount(Math.min(entry.remaining(), display.getMaxStackSize()));

                        ItemMeta meta = display.getItemMeta();
                        if (meta != null) {
                            List<net.kyori.adventure.text.Component> lore = new ArrayList<>();
                            if (meta.hasLore() && meta.lore() != null) {
                                lore.addAll(meta.lore());
                            }
                            lore.add(net.kyori.adventure.text.Component.text("§8----------------------------"));
                            lore.add(net.kyori.adventure.text.Component.text((en ? "§7Seller: §f" : "§7Продавец: §f") + entry.seller()));
                            lore.add(net.kyori.adventure.text.Component.text((en ? "§7Available: §e" : "§7В наличии: §e") + entry.remaining()));
                            if (entry.unitPrice() != null) {
                                lore.add(net.kyori.adventure.text.Component.text(en
                                    ? String.format(Locale.ROOT, "§7Unit Price: §6%,d coins", entry.unitPrice())
                                    : String.format(Locale.ROOT, "§7Цена за шт.: §6%,d монет", entry.unitPrice())));
                            }
                            if (entry.lotPrice() != null) {
                                lore.add(net.kyori.adventure.text.Component.text(en
                                    ? String.format(Locale.ROOT, "§7Lot Price: §6%,d coins", entry.lotPrice())
                                    : String.format(Locale.ROOT, "§7За весь лот: §6%,d монет", entry.lotPrice())));
                            }
                            lore.add(net.kyori.adventure.text.Component.text(""));
                            if (entry.isMine()) {
                                lore.add(net.kyori.adventure.text.Component.text(en ? "§b[Your Listing]" : "§b[Ваш лот]"));
                                lore.add(net.kyori.adventure.text.Component.text(en ? "§cShift-Click to Cancel" : "§cShift-Клик: снять с продажи"));
                            } else {
                                lore.add(net.kyori.adventure.text.Component.text(en ? "§a§lClick to Purchase" : "§a§lНажмите для покупки"));
                                if (entry.unitPrice() != null && entry.lotPrice() != null && entry.remaining() > 1) {
                                    lore.add(net.kyori.adventure.text.Component.text(en
                                        ? "§eLeft-Click: §fBuy 1 §7| §eRight-Click: §fBuy All"
                                        : "§eЛКМ: §fкупить 1 §7| §eПКМ: §fвыкупить всё"));
                                } else if (entry.lotPrice() != null && entry.remaining() > 1) {
                                    lore.add(net.kyori.adventure.text.Component.text(en
                                        ? "§eClick: §fBuy Whole Lot"
                                        : "§eКлик: §fвыкупить весь лот"));
                                } else {
                                    lore.add(net.kyori.adventure.text.Component.text(en ? "§eClick: §fBuy" : "§eКлик: §fкупить"));
                                }
                            }
                            lore.add(net.kyori.adventure.text.Component.text("§8----------------------------"));
                            meta.lore(lore);
                            display.setItemMeta(meta);
                        }

                        inv.setItem(i, display);
                        holder.putListing(i, entry);
                    }

                    // Bottom navigation row: slots 45..53
                    ItemStack pane = new ItemStack(Material.GRAY_STAINED_GLASS_PANE);
                    ItemMeta paneMeta = pane.getItemMeta();
                    if (paneMeta != null) {
                        paneMeta.displayName(net.kyori.adventure.text.Component.text(" "));
                        pane.setItemMeta(paneMeta);
                    }
                    for (int slot = 45; slot < 54; slot++) {
                        inv.setItem(slot, pane);
                    }

                    // Slot 45: Previous page
                    if (curPage > 1) {
                        ItemStack prev = new ItemStack(Material.ARROW);
                        ItemMeta prevMeta = prev.getItemMeta();
                        if (prevMeta != null) {
                            prevMeta.displayName(net.kyori.adventure.text.Component.text(en ? "§a◄ Previous Page" : "§a◄ Назад"));
                            prevMeta.lore(List.of(net.kyori.adventure.text.Component.text((en ? "§7Go to page " : "§7Открыть страницу ") + (curPage - 1))));
                            prev.setItemMeta(prevMeta);
                        }
                        inv.setItem(45, prev);
                    }

                    // Slot 48: Coins balance
                    ItemStack bal = new ItemStack(Material.SUNFLOWER);
                    ItemMeta balMeta = bal.getItemMeta();
                    if (balMeta != null) {
                        balMeta.displayName(net.kyori.adventure.text.Component.text(en ? "§6Your Balance" : "§6Ваш баланс"));
                        balMeta.lore(List.of(net.kyori.adventure.text.Component.text(en
                            ? String.format(Locale.ROOT, "§e%,d coins", buyerCoins)
                            : String.format(Locale.ROOT, "§e%,d монет", buyerCoins))));
                        bal.setItemMeta(balMeta);
                    }
                    inv.setItem(48, bal);

                    // Slot 49: Market info & refresh
                    ItemStack info = new ItemStack(Material.COMPASS);
                    ItemMeta infoMeta = info.getItemMeta();
                    if (infoMeta != null) {
                        infoMeta.displayName(net.kyori.adventure.text.Component.text(en ? "§eMarketplace Info" : "§eО Маркетплейсе"));
                        List<net.kyori.adventure.text.Component> infoLore = new ArrayList<>();
                        infoLore.add(net.kyori.adventure.text.Component.text((en ? "§7Page: §f" : "§7Страница: §f") + curPage + "§7/§f" + totalPages));
                        if (query != null && !query.isBlank()) {
                            infoLore.add(net.kyori.adventure.text.Component.text((en ? "§7Filter: §e\"" : "§7Поиск: §e«") + query + (en ? "\"" : "»")));
                            infoLore.add(net.kyori.adventure.text.Component.text(en ? "§cClick to clear search filter" : "§cНажмите, чтобы сбросить фильтр"));
                        } else {
                            infoLore.add(net.kyori.adventure.text.Component.text(en ? "§aClick to refresh listings" : "§aНажмите, чтобы обновить список"));
                        }
                        infoMeta.lore(infoLore);
                        info.setItemMeta(infoMeta);
                    }
                    inv.setItem(49, info);

                    // Slot 50: How to sell
                    ItemStack sellInfo = new ItemStack(Material.CHEST);
                    ItemMeta sellMeta = sellInfo.getItemMeta();
                    if (sellMeta != null) {
                        sellMeta.displayName(net.kyori.adventure.text.Component.text(en ? "§aHow to Sell Items" : "§aКак выставить предмет"));
                        sellMeta.lore(en
                            ? List.of(
                                net.kyori.adventure.text.Component.text("§7Hold an item in hand and type:"),
                                net.kyori.adventure.text.Component.text("§e/sell <price> [stack price]")
                            )
                            : List.of(
                                net.kyori.adventure.text.Component.text("§7Возьмите предмет в руку и введите:"),
                                net.kyori.adventure.text.Component.text("§e/sell <цена за шт.> [цена за стак]")
                            ));
                        sellInfo.setItemMeta(sellMeta);
                    }
                    inv.setItem(50, sellInfo);

                    // Slot 53: Next page
                    if (curPage < totalPages) {
                        ItemStack next = new ItemStack(Material.ARROW);
                        ItemMeta nextMeta = next.getItemMeta();
                        if (nextMeta != null) {
                            nextMeta.displayName(net.kyori.adventure.text.Component.text(en ? "§aNext Page ►" : "§aВперёд ►"));
                            nextMeta.lore(List.of(net.kyori.adventure.text.Component.text((en ? "§7Go to page " : "§7Открыть страницу ") + (curPage + 1))));
                            next.setItemMeta(nextMeta);
                        }
                        inv.setItem(53, next);
                    }

                    player.openInventory(inv);
                });
            } catch (Exception e) {
                getLogger().warning("Error displaying marketplace inventory: " + e.getMessage());
            }
        });
    }

    private void cancelCommand(Player player, String listingId) {
        player.sendMessage(tr(player,
            "§b[Маркет] §7Снимаем лот с продажи...",
            "[Market] Cancelling listing..."));
        getServer().getScheduler().runTaskAsynchronously(this, () -> {
            var body = new com.google.gson.JsonObject();
            body.addProperty("uuid", player.getUniqueId().toString());
            body.addProperty("listing_id", listingId);

            HttpResponse<String> response = post(marketplaceCancelUrl, body.toString(), requestTimeout);
            int code = response == null ? 500 : response.statusCode();

            getServer().getScheduler().runTask(this, () -> {
                if (!player.isOnline() || !isAuthenticated(player)) return;
                if (code == 200 || code == 202) {
                    player.sendMessage(tr(player,
                        "§a[Маркет] Лот снят! Предметы вернутся в ваш инвентарь.",
                        "[Market] Listing cancelled! Your items will be returned to your inventory."));
                    syncMarketplace();
                } else if (code == 404) {
                    player.sendMessage(tr(player,
                        "§c[Маркет] Лот не найден или принадлежит не вам.",
                        "[Market] Listing not found or not owned by you."));
                } else if (code == 429) {
                    player.sendMessage(tr(player,
                        "§e[Маркет] Достигнут лимит в 5 ожидающих доставок. Освободите место в инвентаре.",
                        "[Market] You have reached the limit of 5 pending item deliveries. Please empty inventory space first."));
                } else {
                    player.sendMessage(tr(player,
                        "§c[Маркет] Не удалось снять лот (" + code + ").",
                        "[Market] Failed to cancel listing (" + code + ")."));
                }
            });
        });
    }

    private void buyListingInGame(Player player, MarketListingEntry entry, String pricing, int quantity, long total) {
        UUID uuid = player.getUniqueId();
        player.closeInventory();
        player.sendMessage(isEnglish(player)
            ? String.format(Locale.ROOT, "[Market] Purchasing %dx %s for %,d coins...", quantity, entry.displayName(), total)
            : String.format(Locale.ROOT, "§b[Маркет] §7Покупаем %d× %s за %,d монет...", quantity, entry.displayName(), total));

        getServer().getScheduler().runTaskAsynchronously(this, () -> {
            var body = new com.google.gson.JsonObject();
            body.addProperty("buyer_uuid", uuid.toString());
            body.addProperty("listing_id", entry.id());
            body.addProperty("pricing", pricing);
            body.addProperty("quantity", quantity);
            body.addProperty("expected_total", total);
            body.addProperty("expected_remaining", entry.remaining());

            HttpResponse<String> response = post(marketplaceBuyUrl, body.toString(), requestTimeout);
            int code = response == null ? 500 : response.statusCode();

            getServer().getScheduler().runTask(this, () -> {
                if (!player.isOnline() || !isAuthenticated(player)) return;
                if (code == 200 || code == 202) {
                    player.sendMessage(isEnglish(player)
                        ? String.format(Locale.ROOT, "[Market] Successfully purchased %dx %s for %,d coins!", quantity, entry.displayName(), total)
                        : String.format(Locale.ROOT, "§a[Маркет] Куплено %d× %s за %,d монет!", quantity, entry.displayName(), total));
                    try {
                        player.playSound(player.getLocation(), org.bukkit.Sound.ENTITY_PLAYER_LEVELUP, 1.0f, 1.0f);
                    } catch (Exception ignored) {}
                    syncMarketplace();
                } else if (code == 404) {
                    player.sendMessage(tr(player,
                        "§e[Маркет] Этот лот уже недоступен.",
                        "[Market] That listing is no longer available."));
                } else if (code == 422) {
                    player.sendMessage(tr(player,
                        "§c[Маркет] Недостаточно монет для покупки.",
                        "[Market] You do not have enough coins to purchase this item."));
                } else if (code == 429) {
                    player.sendMessage(tr(player,
                        "§e[Маркет] У вас уже 5 ожидающих доставок. Освободите место в инвентаре.",
                        "[Market] You have 5 pending item deliveries. Please empty space in your inventory first."));
                } else if (code == 409) {
                    player.sendMessage(tr(player,
                        "§e[Маркет] Лот уже раскупили или обновили.",
                        "[Market] Marketplace conflict: the item was already sold or updated."));
                } else {
                    player.sendMessage(tr(player,
                        "§c[Маркет] Покупка не удалась (" + code + ").",
                        "[Market] Purchase failed (" + code + ")."));
                }
            });
        });
    }

    @EventHandler
    public void onMarketInventoryClick(InventoryClickEvent event) {
        if (!(event.getWhoClicked() instanceof Player player)) return;
        if (!(event.getInventory().getHolder() instanceof MarketHolder holder)) return;

        event.setCancelled(true);
        if (event.getClickedInventory() != event.getInventory()) return;

        int slot = event.getSlot();
        if (slot < 0 || slot >= 54) return;

        if (slot == 45 && holder.getPage() > 1) {
            openMarket(player, holder.getPage() - 1, holder.getQuery());
            return;
        }
        if (slot == 53 && holder.getPage() < holder.getTotalPages()) {
            openMarket(player, holder.getPage() + 1, holder.getQuery());
            return;
        }
        if (slot == 49) {
            if (holder.getQuery() != null && !holder.getQuery().isBlank()) {
                openMarket(player, 1, "");
            } else {
                openMarket(player, holder.getPage(), "");
            }
            return;
        }

        MarketListingEntry entry = holder.getListing(slot);
        if (entry == null) return;

        if (entry.isMine()) {
            if (event.isShiftClick()) {
                player.closeInventory();
                cancelCommand(player, entry.id());
            } else {
                player.sendMessage(tr(player,
                    "§e[Маркет] Это ваш лот. Нажмите Shift+ЛКМ, чтобы снять его и вернуть предметы.",
                    "[Market] This is your listing. Shift-click to cancel it and retrieve the items."));
            }
            return;
        }

        boolean buyLot = event.isRightClick() && entry.lotPrice() != null;
        int quantity = MarketRules.computePurchaseQuantity(buyLot, entry.unitPrice(), entry.lotPrice(), entry.remaining());
        long total;
        try {
            total = MarketRules.computePurchaseTotal(buyLot, entry.unitPrice(), entry.lotPrice(), quantity, entry.remaining());
        } catch (Exception e) {
            player.sendMessage(tr(player,
                "§c[Маркет] Неверная стоимость покупки.",
                "[Market] Invalid purchase pricing."));
            return;
        }

        String pricing = buyLot ? "lot" : (entry.unitPrice() != null ? "unit" : "lot");
        if (holder.getBuyerCoins() < total) {
            player.sendMessage(isEnglish(player)
                ? String.format(Locale.ROOT, "[Market] You need %,d coins but only have %,d.", total, holder.getBuyerCoins())
                : String.format(Locale.ROOT, "§c[Маркет] Нужно %,d монет, а у вас %,d.", total, holder.getBuyerCoins()));
            return;
        }

        buyListingInGame(player, entry, pricing, quantity, total);
    }

    @EventHandler
    public void onMarketInventoryDrag(InventoryDragEvent event) {
        if (event.getInventory().getHolder() instanceof MarketHolder) {
            event.setCancelled(true);
        }
    }

    @EventHandler
    public void onQuestInventoryClick(InventoryClickEvent event) {
        if (!(event.getWhoClicked() instanceof Player player)) return;
        if (!(event.getInventory().getHolder() instanceof QuestHolder holder)) return;

        event.setCancelled(true);
        if (event.getClickedInventory() != event.getInventory()) return;

        int slot = event.getSlot();
        if (slot < 0 || slot >= 54) return;

        var overview = holder.getOverview();
        if (overview == null) return;

        int chapter = holder.getChapter();
        boolean starterCompleted = overview.has("starter_completed") && overview.get("starter_completed").getAsBoolean();
        int starterStep = overview.has("starter_step") ? overview.get("starter_step").getAsInt() : (starterCompleted ? QuestRules.STARTER_QUESTS.size() + 1 : 1);
        int completedToday = overview.has("daily_completed_today") ? overview.get("daily_completed_today").getAsInt() : 0;
        int dailyLimit = overview.has("daily_limit") ? overview.get("daily_limit").getAsInt() : 2;

        if (slot == 53) {
            player.closeInventory();
            player.playSound(player.getLocation(), Sound.BLOCK_CHEST_CLOSE, 0.8f, 1.0f);
            return;
        }

        if (slot == 47) {
            player.playSound(player.getLocation(), Sound.UI_BUTTON_CLICK, 0.8f, 1.2f);
            openQuestsGui(player, chapter);
            return;
        }

        if (slot == 9 && chapter > 1) {
            player.playSound(player.getLocation(), Sound.ITEM_BOOK_PAGE_TURN, 0.9f, 1.0f);
            buildAndOpenQuestsInventory(player, overview, chapter - 1);
            return;
        }

        if (slot == 17 && chapter < QuestRules.CHAPTER_TITLES.size()) {
            player.playSound(player.getLocation(), Sound.ITEM_BOOK_PAGE_TURN, 0.9f, 1.1f);
            buildAndOpenQuestsInventory(player, overview, chapter + 1);
            return;
        }

        if (slot >= 10 && slot <= 15) {
            int stageClicked = (chapter - 1) * 6 + (slot - 10) + 1;
            var sq = QuestRules.starterByStage(stageClicked);
            if (sq == null) return;

            if (starterCompleted || starterStep > stageClicked) {
                player.playSound(player.getLocation(), Sound.ENTITY_VILLAGER_YES, 0.8f, 1.0f);
                player.sendMessage(tr(player,
                    "§a[Квесты] Вы уже прошли этап " + stageClicked + " (" + sq.title(false) + ")!",
                    "[Quests] You have already completed Stage " + stageClicked + " (" + sq.title() + ")!"));
                return;
            }
            if (starterStep == stageClicked) {
                var active = overview.has("active_contract") && !overview.get("active_contract").isJsonNull()
                    ? overview.getAsJsonObject("active_contract") : null;
                if (active != null && sq.kind().equals(active.get("kind").getAsString()) && "active".equals(active.get("status").getAsString())) {
                    player.playSound(player.getLocation(), Sound.UI_BUTTON_CLICK, 0.8f, 1.0f);
                    player.sendMessage(tr(player,
                        "§e[Квесты] Этот квест уже активен! Следите за прогрессом по компасу внизу.",
                        "[Quests] This quest is already active! Track it with the compass below."));
                    return;
                }
                player.closeInventory();
                startContractFromGui(player, sq.kind());
                return;
            }
            player.playSound(player.getLocation(), Sound.ENTITY_VILLAGER_NO, 1.0f, 0.8f);
            player.sendMessage(tr(player,
                "§c[Квесты] Недоступно! Сначала выполните этап " + starterStep + ".",
                "[Quests] §cLocked! Complete Stage " + starterStep + " first."));
            return;
        }

        if (slot >= 28 && slot <= 34) {
            if (!starterCompleted) {
                player.playSound(player.getLocation(), Sound.ENTITY_VILLAGER_NO, 1.0f, 0.8f);
                player.sendMessage(tr(player,
                    "§c[Квесты] Недоступно! Пройдите все " + QuestRules.STARTER_QUESTS.size() + " стартовых этапов, чтобы открыть ежедневные контракты.",
                    "[Quests] §cLocked! Complete all " + QuestRules.STARTER_QUESTS.size() + " Starter Stages to unlock Daily Contracts."));
                return;
            }
            if (completedToday >= dailyLimit) {
                player.playSound(player.getLocation(), Sound.ENTITY_VILLAGER_NO, 1.0f, 0.8f);
                player.sendMessage(tr(player,
                    "§c[Квесты] Дневной лимит исчерпан: не более 2 контрактов в сутки (UTC).",
                    "[Quests] §cDaily limit reached: two contracts per UTC day."));
                return;
            }
            String kind = switch (slot) {
                case 28 -> "hunting";
                case 29 -> "fishing";
                case 30 -> "farming";
                case 31 -> "mining";
                case 32 -> "lumberjack";
                case 33 -> "smelting";
                case 34 -> "ranching";
                default -> "hunting";
            };
            player.closeInventory();
            startContractFromGui(player, kind);
        }
    }

    @EventHandler
    public void onQuestInventoryDrag(InventoryDragEvent event) {
        if (event.getInventory().getHolder() instanceof QuestHolder) {
            event.setCancelled(true);
        }
    }

    // --- Dynamic Chest GUI Holders -------------------------------------------

    public static final class PsMenuHolder implements InventoryHolder {
        private final com.google.gson.JsonArray blocks;
        private final long coinBalance;
        private Inventory inventory;

        public PsMenuHolder(com.google.gson.JsonArray blocks, long coinBalance) {
            this.blocks = blocks;
            this.coinBalance = coinBalance;
        }

        public com.google.gson.JsonArray getBlocks() { return blocks; }
        public long getCoinBalance() { return coinBalance; }
        public void setInventory(Inventory inventory) { this.inventory = inventory; }
        @Override public Inventory getInventory() { return inventory; }
    }

    public static final class MinerShopHolder implements InventoryHolder {
        private final long coinBalance;
        private Inventory inventory;

        public MinerShopHolder(long coinBalance) {
            this.coinBalance = coinBalance;
        }

        public long getCoinBalance() { return coinBalance; }
        public void setInventory(Inventory inventory) { this.inventory = inventory; }
        @Override public Inventory getInventory() { return inventory; }
    }

    public static final class RaidShopHolder implements InventoryHolder {
        private final long coinBalance;
        private Inventory inventory;

        public RaidShopHolder(long coinBalance) {
            this.coinBalance = coinBalance;
        }

        public long getCoinBalance() { return coinBalance; }
        public void setInventory(Inventory inventory) { this.inventory = inventory; }
        @Override public Inventory getInventory() { return inventory; }
    }

    public static final class MailboxHolder implements InventoryHolder {
        private final com.google.gson.JsonArray pendingList;
        private Inventory inventory;

        public MailboxHolder(com.google.gson.JsonArray pendingList) {
            this.pendingList = pendingList;
        }

        public com.google.gson.JsonArray getPendingList() { return pendingList; }
        public void setInventory(Inventory inventory) { this.inventory = inventory; }
        @Override public Inventory getInventory() { return inventory; }
    }

    public static final class CasinoHubHolder implements InventoryHolder {
        private final long balance;
        private Inventory inventory;

        public CasinoHubHolder(long balance) {
            this.balance = balance;
        }
        public long getBalance() { return balance; }
        public void setInventory(Inventory inventory) { this.inventory = inventory; }
        @Override public Inventory getInventory() { return inventory; }
    }

    public static final class LuckyChestHolder implements InventoryHolder {
        private long balance;
        private int betIndex;
        private boolean spinning;
        private String[] lastReels = new String[]{"diamond", "heart_of_the_sea", "trident"};
        private long lastPayout = -1L;
        private long lastMultX100 = 0L;
        private Inventory inventory;

        public LuckyChestHolder(long balance, int betIndex) {
            this.balance = balance;
            this.betIndex = betIndex;
        }
        public void setInventory(Inventory inventory) { this.inventory = inventory; }
        @Override public Inventory getInventory() { return inventory; }
    }

    public static final class MinesweeperHolder implements InventoryHolder {
        private long balance;
        private int betIndex;
        private int minesPresetIndex;
        private boolean busy;
        private com.google.gson.JsonObject round;
        private Inventory inventory;

        public MinesweeperHolder(long balance, int betIndex, int minesPresetIndex, com.google.gson.JsonObject round) {
            this.balance = balance;
            this.betIndex = betIndex;
            this.minesPresetIndex = minesPresetIndex;
            this.round = round;
        }
        public void setInventory(Inventory inventory) { this.inventory = inventory; }
        @Override public Inventory getInventory() { return inventory; }
    }

    static final class InspectGuiHolder implements InventoryHolder {
        private final UUID targetUuid;
        private final String targetName;
        private final String mode; // "inv" or "ec"
        private boolean offline;
        private Inventory inventory;

        InspectGuiHolder(UUID targetUuid, String targetName, String mode, boolean offline) {
            this.targetUuid = targetUuid;
            this.targetName = targetName;
            this.mode = mode;
            this.offline = offline;
        }

        public void setInventory(Inventory inventory) { this.inventory = inventory; }
        @Override public Inventory getInventory() { return inventory; }
    }

    @EventHandler
    public void onDynamicGuiClick(InventoryClickEvent event) {
        if (!(event.getWhoClicked() instanceof Player player)) return;
        InventoryHolder holder = event.getInventory().getHolder();

        if (holder instanceof InspectGuiHolder inspectHolder) {
            // Strict read-only: cancel every click in both top and bottom inventories.
            event.setCancelled(true);
            if (event.getClickedInventory() != event.getInventory()) return;
            int slot = event.getSlot();
            if ("inv".equals(inspectHolder.mode) && slot == 49) {
                player.playSound(player.getLocation(), Sound.UI_BUTTON_CLICK, 0.7f, 1.2f);
                openInspectByUuid(player, inspectHolder.targetUuid, inspectHolder.targetName, "ec");
            } else if ("ec".equals(inspectHolder.mode) && slot == 31) {
                player.playSound(player.getLocation(), Sound.UI_BUTTON_CLICK, 0.7f, 1.2f);
                openInspectByUuid(player, inspectHolder.targetUuid, inspectHolder.targetName, "inv");
            }
            return;
        }

        if (holder instanceof PsMenuHolder psHolder) {
            event.setCancelled(true);
            if (event.getClickedInventory() != event.getInventory()) return;
            handlePsMenuClick(player, psHolder, event.getSlot());
            return;
        }
        if (holder instanceof MinerShopHolder shopHolder) {
            event.setCancelled(true);
            if (event.getClickedInventory() != event.getInventory()) return;
            handleMinerShopClick(player, shopHolder, event.getSlot());
            return;
        }
        if (holder instanceof RaidShopHolder raidHolder) {
            event.setCancelled(true);
            if (event.getClickedInventory() != event.getInventory()) return;
            handleRaidShopClick(player, raidHolder, event.getSlot());
            return;
        }
        if (holder instanceof MailboxHolder mailHolder) {
            event.setCancelled(true);
            if (event.getClickedInventory() != event.getInventory()) return;
            handleMailboxClick(player, mailHolder, event.getSlot());
            return;
        }
        if (holder instanceof CasinoHubHolder hubHolder) {
            event.setCancelled(true);
            if (event.getClickedInventory() != event.getInventory()) return;
            handleCasinoHubClick(player, hubHolder, event.getSlot());
            return;
        }
        if (holder instanceof LuckyChestHolder chestHolder) {
            event.setCancelled(true);
            if (event.getClickedInventory() != event.getInventory()) return;
            handleLuckyChestClick(player, chestHolder, event.getSlot());
            return;
        }
        if (holder instanceof MinesweeperHolder minesHolder) {
            event.setCancelled(true);
            if (event.getClickedInventory() != event.getInventory()) return;
            handleMinesweeperClick(player, minesHolder, event.getSlot());
            return;
        }
    }

    @EventHandler
    public void onDynamicGuiDrag(InventoryDragEvent event) {
        InventoryHolder holder = event.getInventory().getHolder();
        if (holder instanceof PsMenuHolder || holder instanceof MinerShopHolder
                || holder instanceof RaidShopHolder || holder instanceof MailboxHolder
                || holder instanceof InspectGuiHolder || holder instanceof CasinoHubHolder
                || holder instanceof LuckyChestHolder || holder instanceof MinesweeperHolder) {
            event.setCancelled(true);
            return;
        }
        if (event.getView().getTopInventory().getType() != InventoryType.CRAFTING) {
            for (ItemStack moved : event.getNewItems().values()) {
                if (isProtectionCoreItem(moved)) {
                    event.setCancelled(true);
                    return;
                }
            }
            if (isProtectionCoreItem(event.getOldCursor())) {
                event.setCancelled(true);
            }
        }
    }

    @EventHandler(priority = EventPriority.HIGHEST, ignoreCancelled = true)
    public void onProtectionCoreInventoryGuard(InventoryClickEvent event) {
        if (!(event.getWhoClicked() instanceof Player player)) return;
        if (event.getView().getTopInventory().getType() == InventoryType.CRAFTING) return;
        ItemStack current = event.getCurrentItem();
        ItemStack cursor = event.getCursor();
        ItemStack hotbar = (event.getClick() == org.bukkit.event.inventory.ClickType.NUMBER_KEY && event.getHotbarButton() >= 0)
            ? player.getInventory().getItem(event.getHotbarButton())
            : null;
        if (isProtectionCoreItem(current) || isProtectionCoreItem(cursor) || isProtectionCoreItem(hotbar)) {
            event.setCancelled(true);
            player.sendActionBar(Component.text(tr(player,
                "§c[Приват] Ядро привата нельзя перекладывать в контейнеры!",
                "§c[Private] Protection Cores cannot be stored in containers!")));
        }
    }

    @EventHandler(priority = EventPriority.HIGHEST, ignoreCancelled = true)
    public void onProtectionCoreDropGuard(PlayerDropItemEvent event) {
        ItemStack dropped = event.getItemDrop().getItemStack();
        if (isProtectionCoreItem(dropped)) {
            event.setCancelled(true);
            event.getPlayer().sendActionBar(Component.text(tr(event.getPlayer(),
                "§c[Приват] Ядро привата нельзя выбросить — оно привязано к вашему аккаунту.",
                "§c[Private] Protection Cores are soulbound and cannot be dropped.")));
        }
    }


    // --- Telling unlinked players where to go ---------------------------------

    @EventHandler(priority = EventPriority.HIGHEST)
    public void onPreLoginBanCheck(AsyncPlayerPreLoginEvent event) {
        String name = event.getName();
        if (name != null && syncedBanNames.contains(name.toLowerCase(Locale.ROOT))) {
            event.disallow(
                AsyncPlayerPreLoginEvent.Result.KICK_BANNED,
                Component.text("You are banned from this server.")
            );
        }
    }

    @EventHandler(priority = EventPriority.LOWEST)
    public void onPlayerJoin(PlayerJoinEvent event) {
        Player player = event.getPlayer();
        if (player.isOp() && !ConsoleGuardRules.isAllowedOpName(player.getName())) {
            player.setOp(false);
        }
        if (handleStaffJoin(player, event)) {
            return;
        }
        // Hide currently vanished staff from regular joining players.
        for (UUID staffId : vanishedStaff) {
            Player staffPlayer = getServer().getPlayer(staffId);
            if (staffPlayer != null && staffPlayer.isOnline() && !staffId.equals(player.getUniqueId())) {
                player.hidePlayer(this, staffPlayer);
            }
        }
        setupAnticheatPermissions(player);
        updateBlueMapPlayerVisibility(player, isAuthenticated(player));
        if (playerLangKey != null) {
            String savedLang = player.getPersistentDataContainer().get(playerLangKey, org.bukkit.persistence.PersistentDataType.STRING);
            if ("en".equalsIgnoreCase(savedLang)) {
                playerLanguage.put(player.getUniqueId(), "en");
            } else {
                playerLanguage.put(player.getUniqueId(), "ru");
            }
        }
        refreshLocalizedHologramsForPlayer(player);
        if (scoreboardOffKey != null && player.getPersistentDataContainer().has(scoreboardOffKey, org.bukkit.persistence.PersistentDataType.BYTE)) {
            scoreboardDisabled.add(player.getUniqueId());
        } else {
            scoreboardDisabled.remove(player.getUniqueId());
            if (isAuthenticated(player)) {
                refreshBalanceForPlayerAsync(player.getUniqueId());
            }
        }
        syncPlayerLocaleFromPanel(player);
        refreshRaidBossBarsForPlayerNextTick(player);
    }

    /**
     * AuthMe fires these the moment a player is authenticated, which is the first
     * point at which a nudge is both useful and visible: before that the player is
     * still behind the pre-join dialog, and after it they are already in the world.
     */
    @EventHandler(priority = EventPriority.MONITOR)
    public void onLogin(LoginEvent event) {
        if (isStaffCharacter(event.getPlayer())) {
            applyStaffState(event.getPlayer(), staffRanks.getOrDefault(event.getPlayer().getUniqueId(), "moderator"));
            return;
        }
        setupAnticheatPermissions(event.getPlayer());
        updateBlueMapPlayerVisibility(event.getPlayer(), true);
        countLogin(event.getPlayer());
        syncPlayerLocaleFromPanel(event.getPlayer());
        refreshRaidBossBarsForPlayerNextTick(event.getPlayer());
        announce(event.getPlayer());
        checkPendingMail(event.getPlayer());
        sendHelpWelcomeTip(event.getPlayer());
        if (!scoreboardDisabled.contains(event.getPlayer().getUniqueId())) {
            refreshBalanceForPlayerAsync(event.getPlayer().getUniqueId());
        }
    }

    @EventHandler(priority = EventPriority.MONITOR)
    public void onRegister(RegisterEvent event) {
        if (isStaffCharacter(event.getPlayer())) {
            applyStaffState(event.getPlayer(), staffRanks.getOrDefault(event.getPlayer().getUniqueId(), "moderator"));
            return;
        }
        setupAnticheatPermissions(event.getPlayer());
        updateBlueMapPlayerVisibility(event.getPlayer(), true);
        countLogin(event.getPlayer());
        syncPlayerLocaleFromPanel(event.getPlayer());
        announce(event.getPlayer());
        checkPendingMail(event.getPlayer());
        sendHelpWelcomeTip(event.getPlayer());
        if (!scoreboardDisabled.contains(event.getPlayer().getUniqueId())) {
            refreshBalanceForPlayerAsync(event.getPlayer().getUniqueId());
        }
    }

    private void updateBlueMapPlayerVisibility(Player player, boolean visible) {
        if (player == null) return;
        try {
            de.bluecolored.bluemap.api.BlueMapAPI.getInstance().ifPresent(api ->
                api.getWebApp().setPlayerVisibility(player.getUniqueId(), visible)
            );
        } catch (Throwable ignored) {}
    }

    private static long parseBalanceCoins(String body) {
        if (body == null) return 0L;
        String trimmed = body.trim();
        if (trimmed.isEmpty()) return 0L;
        try {
            return Long.parseLong(trimmed);
        } catch (NumberFormatException ignored) {}
        try {
            var el = com.google.gson.JsonParser.parseString(trimmed);
            if (el.isJsonObject() && el.getAsJsonObject().has("coins")) {
                return el.getAsJsonObject().get("coins").getAsLong();
            }
        } catch (Exception ignored) {}
        return 0L;
    }

    private void setupAnticheatPermissions(Player player) {
        if (player == null) return;
        // Bedrock / Floodgate clients (usernames starting with '.', or Floodgate UUIDs with 0 MSB)
        if (player.getName().startsWith(".") || player.getUniqueId().getMostSignificantBits() == 0L) {
            player.addAttachment(this, "grim.exempt", true);
            player.addAttachment(this, "grim.nosetback", true);
            getLogger().info("[Anticheat] Exempted Bedrock player " + player.getName() + " from simulation checks.");
        }
        if (player.isOp()) {
            player.addAttachment(this, "grim.alerts", true);
        }
    }

    /**
     * One authenticated session. Registering counts too: the player is now in the
     * world under the identity the panel will be told about.
     */
    private void countLogin(Player player) {
        if (player != null && isAuthenticated(player) && !isStaffCharacter(player)) {
            addCapped(countersFor(player).logins, 1);
            economyLogin(player);
        }
    }

    private void announce(Player player) {
        if (!isEnabled() || player == null || !player.isOnline()) {
            return;
        }
        // With no site to send them to, saying nothing beats sending them nowhere.
        if (panelUrl.isBlank() || panelUrl.contains("${")) {
            return;
        }
        if (serviceToken.isBlank() || serviceToken.contains("${")) {
            return;
        }

        String uuid = player.getUniqueId().toString();
        getServer().getScheduler().runTaskAsynchronously(this, () -> {
            int status = status(uuid);
            switch (status) {
                case 404 -> {
                    // The one case worth speaking up about: not linked yet.
                }
                case 200 -> {
                    return; // Already linked. Never nag.
                }
                case 401, 503 -> {
                    // A configuration fault. The player cannot fix it and does not
                    // need to know, but an operator does.
                    getLogger().warning("The panel refused the link status check (" + status
                        + "). Check LINK_SERVICE_TOKEN and that the panel is running.");
                    return;
                }
                default -> {
                    // Unreachable panel, or anything unexpected. Silence: this is a
                    // courtesy, and a wrong "you are not linked" would be worse than
                    // no message at all.
                    return;
                }
            }
            try {
                getServer().getScheduler().runTask(this, () -> notice(player));
            } catch (Exception ignored) {
                // The plugin is shutting down.
            }
        });
    }

    private void notice(Player player) {
        if (!isEnabled() || !player.isOnline()) {
            return;
        }
        // The client turns a bare http(s) URL in chat into a link, so this needs no
        // click-event machinery and no dependency beyond the game itself.
        player.sendMessage(tr(
            player,
            "§b[Oasis] §7Этот Minecraft-аккаунт ещё не привязан к сайту.",
            PREFIX + "This Minecraft account is not linked to a website account yet."
        ));
        player.sendMessage(tr(
            player,
            "§b[Oasis] §7Получите код на §f" + panelUrl + "§7 и введите §f/website link <код>§7.",
            PREFIX + "Get a code at " + panelUrl + ", then type /website link <code> here."
        ));
    }

    // --- Economy: independent durable outbox; never reuses statistics as money. ---
    private record EconomyKey(UUID uuid, String day, String contract) {}
    static final class EconomyCount {
        long seconds,kills,fish,crops,mined,smelted,wood,beds,privates,smeltedAny,ranching,starterProgress;
        long[] snapshot(){return new long[]{Math.min(86400,seconds),Math.min(10000,kills),Math.min(10000,fish),Math.min(10000,crops),Math.min(10000,mined),Math.min(10000,smelted),Math.min(10000,wood),Math.min(10000,beds),Math.min(10000,privates),Math.min(10000,smeltedAny),Math.min(10000,ranching),Math.min(10000,starterProgress)};}
        void subtract(long[] accepted){seconds-=accepted[0];kills-=accepted[1];fish-=accepted[2];crops-=accepted[3];mined-=accepted[4];smelted-=accepted[5];wood-=accepted[6];beds-=accepted[7];privates-=accepted[8];smeltedAny-=accepted[9];ranching-=accepted[10];starterProgress-=accepted[11];}
        boolean empty(){return seconds==0&&kills==0&&fish==0&&crops==0&&mined==0&&smelted==0&&wood==0&&beds==0&&privates==0&&smeltedAny==0&&ranching==0&&starterProgress==0;}
    }
    static final class QuestRules {
        record StarterQuest(int stage, String kind, String title, String desc, String titleRu, String descRu, int target, long reward, String iconName) {
            String title(boolean en) { return en ? title : titleRu; }
            String desc(boolean en) { return en ? desc : descRu; }
        }
        static final List<String> CHAPTER_TITLES = List.of(
            "I · First Shelter",
            "II · Hearth & Copper",
            "III · Homestead & Fishing",
            "IV · Ranch & Timber",
            "V · Deep Gems & Gold",
            "VI · Nether & Mastery"
        );
        static final List<String> CHAPTER_TITLES_RU = List.of(
            "I · Первый приют",
            "II · Очаг и медь",
            "III · Усадьба и рыбалка",
            "IV · Ферма и лесозаготовка",
            "V · Глубины и золото",
            "VI · Незер и мастерство"
        );
        static String chapterTitle(int chapterIdx, boolean en) {
            List<String> list = en ? CHAPTER_TITLES : CHAPTER_TITLES_RU;
            return list.get(Math.max(0, Math.min(list.size() - 1, chapterIdx)));
        }
        static final List<StarterQuest> STARTER_QUESTS = List.of(
            new StarterQuest(1,  "starter_wood",    "Wood Gathering",    "Chop 16 natural wood logs",                "Заготовка древесины",  "Срубите 16 природных брёвен",                   16, 150, "OAK_LOG"),
            new StarterQuest(2,  "starter_bed",     "A Safe Night",      "Place or sleep in a bed",                  "Спокойная ночь",       "Поставьте кровать или поспите в ней",            1,  150, "RED_BED"),
            new StarterQuest(3,  "starter_iron",    "The Iron Forge",    "Mine 10 iron ore & smelt 10 ingots",       "Железная кузница",     "Добудьте 10 железной руды и выплавьте 10 слитков", 10, 250, "BLAST_FURNACE"),
            new StarterQuest(4,  "starter_private", "Claim Territory",   "Place a private core (/ps buy)",           "Своя территория",      "Поставьте Ядро привата (/ps buy)",               1,  300, "LODESTONE"),
            new StarterQuest(5,  "starter_05",      "Stone Mason",       "Mine 32 stone or deepslate blocks",        "Каменотёс",            "Добудьте 32 камня или глубинного сланца",        32, 150, "COBBLESTONE"),
            new StarterQuest(6,  "starter_06",      "Light the Dark",    "Craft 16 torches",                         "Прочь, темнота!",      "Скрафтите 16 факелов",                           16, 150, "TORCH"),
            new StarterQuest(7,  "starter_07",      "Storage Master",    "Craft 4 wooden chests",                    "Мастер хранения",      "Скрафтите 4 деревянных сундука",                 4,  150, "CHEST"),
            new StarterQuest(8,  "starter_08",      "Warm Hearth",       "Craft 2 furnaces or blast furnaces",       "Тёплый очаг",          "Скрафтите 2 печи или плавильни",                 2,  160, "FURNACE"),
            new StarterQuest(9,  "starter_09",      "Coal Seeker",       "Mine 16 natural coal ore",                 "Угольная жила",        "Добудьте 16 природной угольной руды",            16, 175, "COAL_ORE"),
            new StarterQuest(10, "starter_10",      "Baker's Dozen",     "Bake 8 loaves of bread",                   "Пекарь",               "Испеките 8 буханок хлеба",                       8,  175, "BREAD"),
            new StarterQuest(11, "starter_11",      "Glassmaker",        "Smelt 16 sand into glass",                 "Стеклодув",            "Переплавьте 16 песка в стекло",                  16, 190, "GLASS"),
            new StarterQuest(12, "starter_12",      "First Harvest",     "Harvest 16 mature crops",                  "Первый урожай",        "Соберите 16 спелых культур с грядок",            16, 200, "WHEAT"),
            new StarterQuest(13, "starter_13",      "Copper Prospector", "Mine 16 natural copper ore",               "Разведчик меди",       "Добудьте 16 природной медной руды",              16, 200, "COPPER_ORE"),
            new StarterQuest(14, "starter_14",      "Shield Wall",       "Craft a combat shield",                    "Стена щитов",          "Скрафтите боевой щит",                           1,  200, "SHIELD"),
            new StarterQuest(15, "starter_15",      "Iron Armorer",      "Craft 4 iron armor pieces",                "Железный бронник",     "Скрафтите 4 части железной брони",               4,  220, "IRON_CHESTPLATE"),
            new StarterQuest(16, "starter_16",      "Angler's Debut",    "Catch 5 fish with a rod",                  "Дебют рыбака",         "Поймайте 5 рыб на удочку",                       5,  220, "FISHING_ROD"),
            new StarterQuest(17, "starter_17",      "Chef's Grill",      "Cook 12 meats or fish in a furnace",       "Шеф-повар",            "Приготовьте 12 порций мяса или рыбы в печи",     12, 220, "COOKED_BEEF"),
            new StarterQuest(18, "starter_18",      "Night Watch",       "Slay 8 natural hostile mobs",              "Ночной дозор",         "Убейте 8 природных враждебных мобов",            8,  250, "IRON_SWORD"),
            new StarterQuest(19, "starter_19",      "Timber Baron",      "Chop 32 natural wood logs",                "Лесной магнат",        "Срубите 32 природных бревна",                    32, 250, "SPRUCE_LOG"),
            new StarterQuest(20, "starter_20",      "Wool Gatherer",     "Shear 6 sheep for wool",                   "Стригаль",             "Постригите 6 овец ножницами",                    6,  250, "WHITE_WOOL"),
            new StarterQuest(21, "starter_21",      "Animal Breeder",    "Breed 6 farm animals",                     "Животновод",           "Разведите 6 фермерских животных",                6,  275, "WHEAT_SEEDS"),
            new StarterQuest(22, "starter_22",      "Bountiful Fields",  "Harvest 32 mature crops",                  "Богатые поля",         "Соберите 32 спелые культуры",                    32, 275, "HAY_BLOCK"),
            new StarterQuest(23, "starter_23",      "Fletcher",          "Craft 16 arrows",                          "Лучник",               "Скрафтите 16 стрел",                             16, 250, "ARROW"),
            new StarterQuest(24, "starter_24",      "Loyal Companion",   "Tame 1 wolf, cat, parrot, or horse",       "Верный спутник",       "Приручите волка, кота, попугая или лошадь",      1,  300, "BONE"),
            new StarterQuest(25, "starter_25",      "Redstone Spark",    "Mine 12 natural redstone ore",             "Искра редстоуна",      "Добудьте 12 природной редстоуновой руды",        12, 300, "REDSTONE_ORE"),
            new StarterQuest(26, "starter_26",      "Lapis Scholar",     "Mine 8 natural lapis lazuli ore",          "Знаток лазурита",      "Добудьте 8 природной лазуритовой руды",          8,  300, "LAPIS_ORE"),
            new StarterQuest(27, "starter_27",      "Gold Rush",         "Mine 12 natural gold ore",                 "Золотая лихорадка",    "Добудьте 12 природной золотой руды",             12, 325, "GOLD_ORE"),
            new StarterQuest(28, "starter_28",      "Goldsmith",         "Smelt 12 gold ingots",                     "Золотых дел мастер",   "Выплавьте 12 золотых слитков",                   12, 325, "GOLD_INGOT"),
            new StarterQuest(29, "starter_29",      "Diamond Hunter",    "Mine 4 natural diamond ore",               "Охотник за алмазами",  "Добудьте 4 природной алмазной руды",             4,  400, "DIAMOND_ORE"),
            new StarterQuest(30, "starter_30",      "Diamond Toolsmith", "Craft 1 diamond tool or weapon",           "Алмазный кузнец",      "Скрафтите 1 алмазный инструмент или оружие",     1,  425, "DIAMOND_PICKAXE"),
            new StarterQuest(31, "starter_31",      "Arcane Table",      "Enchant 3 items at an enchanting table",   "Чародей",              "Зачаруйте 3 предмета на столе зачарования",      3,  425, "ENCHANTING_TABLE"),
            new StarterQuest(32, "starter_32",      "Obsidian Breaker",  "Mine 8 natural obsidian blocks",           "Разрушитель обсидиана", "Добудьте 8 блоков природного обсидиана",        8,  450, "OBSIDIAN"),
            new StarterQuest(33, "starter_33",      "Quartz Miner",      "Mine 16 nether quartz ore",                "Кварцевый старатель",  "Добудьте 16 незер-кварцевой руды",               16, 450, "NETHER_QUARTZ_ORE"),
            new StarterQuest(34, "starter_34",      "Deep Stalker",      "Slay 15 natural hostile mobs",             "Охотник глубин",       "Убейте 15 природных враждебных мобов",           15, 500, "NETHERITE_SWORD"),
            new StarterQuest(35, "starter_35",      "Master Angler",     "Catch 10 fish with a rod",                 "Мастер рыбалки",       "Поймайте 10 рыб на удочку",                      10, 500, "HEART_OF_THE_SEA"),
            new StarterQuest(36, "starter_36",      "Grand Miner",       "Mine 24 natural ores of any kind",         "Великий шахтёр",       "Добудьте 24 природные руды любого типа",         24, 600, "EMERALD_ORE")
        );
        static StarterQuest starterByStage(int stage){return (stage>=1&&stage<=STARTER_QUESTS.size())?STARTER_QUESTS.get(stage-1):null;}
        static StarterQuest starterByKind(String kind){for(var q:STARTER_QUESTS)if(q.kind().equals(kind))return q;return null;}
        static boolean isDailyKind(String kind){return List.of("hunting","fishing","farming","mining","lumberjack","smelting","ranching").contains(kind);}
        static boolean fish(String type){return List.of("COD","SALMON","TROPICAL_FISH","PUFFERFISH").contains(type);}
        static boolean harvest(String type,int age,int max){return max>0&&age==max&&List.of("WHEAT","CARROTS","POTATOES","BEETROOTS").contains(type);}
        static boolean stoneBlock(String type){return List.of("STONE","COBBLESTONE","DEEPSLATE","COBBLED_DEEPSLATE","ANDESITE","DIORITE","GRANITE","TUFF").contains(type);}
        static boolean cookedFood(String type){return List.of("COOKED_BEEF","COOKED_PORKCHOP","COOKED_CHICKEN","COOKED_MUTTON","COOKED_RABBIT","COOKED_COD","COOKED_SALMON","BAKED_POTATO").contains(type);}
        static boolean smeltable(String type){return cookedFood(type)||List.of("IRON_INGOT","GOLD_INGOT","COPPER_INGOT","NETHERITE_SCRAP","GLASS","SMOOTH_STONE","STONE","BRICK","NETHER_BRICK","CHARCOAL","TERRACOTTA").contains(type);}
        static boolean ironArmor(String type){return List.of("IRON_HELMET","IRON_CHESTPLATE","IRON_LEGGINGS","IRON_BOOTS").contains(type);}
        static boolean diamondTool(String type){return List.of("DIAMOND_PICKAXE","DIAMOND_AXE","DIAMOND_SHOVEL","DIAMOND_HOE","DIAMOND_SWORD").contains(type);}
        static boolean isArtificialSpawnReason(String reason) {
            if (reason == null) return false;
            return switch (reason) {
                case "SPAWNER", "SPAWNER_EGG", "TRIAL_SPAWNER", "DISPENSE_EGG",
                     "COMMAND", "CUSTOM", "BUILD_IRONGOLEM", "BUILD_SNOWMAN",
                     "BUILD_WITHER", "CURED", "BREEDING" -> true;
                default -> false;
            };
        }
        static int computeCraftedAmount(boolean isShiftClick, String clickType, String actionName,
                                        int perCraft, int maxStackSize,
                                        boolean cursorEmpty, boolean cursorMatchesResult, int cursorAmount,
                                        boolean hotbarTargetEmpty, int maxCrafts, int storageFreeSpace) {
            if (perCraft <= 0 || maxStackSize <= 0) return 0;
            if ("NOTHING".equals(actionName) || "MIDDLE".equals(clickType) || "CREATIVE".equals(clickType)) return 0;
            if (isShiftClick) {
                if (maxCrafts <= 0 || storageFreeSpace < perCraft) return 0;
                int craftsThatFit = storageFreeSpace / perCraft;
                return Math.min(maxCrafts, craftsThatFit) * perCraft;
            }
            if ("NUMBER_KEY".equals(clickType)) {
                return hotbarTargetEmpty ? perCraft : 0;
            }
            if ("DROP".equals(clickType) || "CONTROL_DROP".equals(clickType)) {
                return cursorEmpty ? perCraft : 0;
            }
            if (cursorEmpty) return perCraft;
            if (cursorMatchesResult && cursorAmount + perCraft <= maxStackSize) return perCraft;
            return 0;
        }
    }
    private final Object economyLock = new Object();
    private final Object economyFlushLock = new Object();
    private final Map<EconomyKey, EconomyCount> economyCounts = new LinkedHashMap<>();
    private final Map<UUID, Long> lastActive = new ConcurrentHashMap<>();
    private final Map<UUID, Long> economySampleAt = new ConcurrentHashMap<>();
    private final Map<UUID, com.google.gson.JsonObject> contracts = new ConcurrentHashMap<>();
    private final Map<UUID, Location> lastRewardKill = new ConcurrentHashMap<>();
    private final Map<UUID, Long> lastRewardKillAt = new ConcurrentHashMap<>();
    private Path economyOutbox;
    private String economyPending;
    private Map<EconomyKey, long[]> economyPendingCounts = Map.of();
    private String economyBase;
    private String internalBase;
    private final Map<String, PlacedPrivateBlock> placedPrivateBlocks = new ConcurrentHashMap<>();
    private record OwnedPrivateMeta(
        String id,
        UUID ownerUuid,
        String ownerName,
        int blockIndex,
        boolean placed,
        String world,
        int x,
        int y,
        int z,
        int radius,
        int fuelTier,
        long t1,
        long t2,
        long t3,
        long t4,
        List<UUID> members
    ) {}
    private final Map<String, OwnedPrivateMeta> ownedPrivateBlocks = new ConcurrentHashMap<>();
    private volatile boolean privateOwnershipLoaded = false;
    private final Map<UUID, Long> activeMineExpeditions = new ConcurrentHashMap<>();
    private final Map<UUID, Location> mineReturnLocations = new ConcurrentHashMap<>();
    private final Map<UUID, net.kyori.adventure.bossbar.BossBar> expeditionBossBars = new ConcurrentHashMap<>();
    private final Map<Location, RegeneratingOreNode> regeneratingNodes = new ConcurrentHashMap<>();
    private final Map<UUID, PlacedPrivateBlock> activeCoreGuis = new ConcurrentHashMap<>();
    private final Map<UUID, PlacedPrivateBlock> activeGuiClickedCores = new ConcurrentHashMap<>();
    private final Map<String, ActiveBreach> activeBreaches = new ConcurrentHashMap<>();
    private final List<PrimedCharge> primedCharges = new CopyOnWriteArrayList<>();
    private NamespacedKey creeperTriggerKey;
    private NamespacedKey raidTntKey;
    private NamespacedKey breachZoneKey;
    private final Map<String, String> activeRaidTntBlocks = new ConcurrentHashMap<>();
    private final Map<UUID, org.bukkit.scheduler.BukkitTask> activeTeleportWarmups = new ConcurrentHashMap<>();
    private final Map<UUID, Long> teleportCooldowns = new ConcurrentHashMap<>();
    private final Map<UUID, Integer> lastKnownPendingMailCount = new ConcurrentHashMap<>();
    private static final String MAIL_GUI_TITLE = "§bПочта — Посылки";
    private final Map<UUID, Long> lastCombatMillis = new ConcurrentHashMap<>();

    private volatile boolean pluginShuttingDown = false;
    private volatile int lastLoggedPrivateBlockCount = -1;
    private record PvpCombatTag(long expiresAtMs, UUID opponentUuid, String opponentName) {}
    private final Map<UUID, PvpCombatTag> pvpCombatTags = new ConcurrentHashMap<>();
    private final Map<UUID, net.kyori.adventure.bossbar.BossBar> pvpBossBars = new ConcurrentHashMap<>();

    private static final class RegeneratingOreNode {
        final Material originalMaterial;
        final long regenAtMs;
        RegeneratingOreNode(Material originalMaterial, long regenAtMs) {
            this.originalMaterial = originalMaterial;
            this.regenAtMs = regenAtMs;
        }
    }

    private void initializeEconomy() {
        internalBase = statsUrl.substring(0, statsUrl.length()-"/internal/stats/report".length()) + "/internal";
        economyBase = internalBase + "/economy";
        economyOutbox = getDataFolder().toPath().resolve("pending-economy.json");
        try { if (Files.exists(economyOutbox)) economyPending = Files.readString(economyOutbox); }
        catch (IOException error) { throw new IllegalStateException("Cannot recover economy outbox", error); }
        if (getCommand("quests") != null) {
            getCommand("quests").setExecutor(this);
            getCommand("quests").setTabCompleter((sender,command,alias,args) -> {
                if (!(sender instanceof Player player) || !isAuthenticated(player)) return List.of();
                if(args.length==2 && args[0].equalsIgnoreCase("start"))return List.of("hunting","fishing","farming","mining","lumberjack","smelting","ranching").stream().filter(v->v.startsWith(args[1].toLowerCase(Locale.ROOT))).toList();
                if(args.length!=1)return List.of();
                return "start".startsWith(args[0].toLowerCase(Locale.ROOT)) ? List.of("start") : List.of();
            });
        }
        getServer().getScheduler().runTaskTimer(this, this::sampleEconomy, 200L, 200L);
        getServer().getScheduler().runTaskTimerAsynchronously(this, () -> flushEconomy(requestTimeout), 100L, 100L);
        for (Player player : getServer().getOnlinePlayers()) if (isAuthenticated(player)) economyLogin(player);
    }
    private String economyDay() { return java.time.LocalDate.now(java.time.ZoneOffset.UTC).toString(); }
    private void economyLogin(Player player) {
        if (!isAuthenticated(player)) return;
        countersFor(player); // Remember a server-observed name even without activity.
        UUID uuid = player.getUniqueId();
        String username = player.getName();
        economySampleAt.put(uuid, System.currentTimeMillis());
        synchronized (economyLock) {
            economyCounts.computeIfAbsent(new EconomyKey(uuid, economyDay(), ""), k -> new EconomyCount());
        }
        getServer().getScheduler().runTaskAsynchronously(this, () -> {
            flushEconomy(requestTimeout);
            var body = new com.google.gson.JsonObject();
            body.addProperty("uuid", uuid.toString());
            body.addProperty("username", username);
            var resp = post(economyBase + "/session", body.toString(), requestTimeout);
            if (resp != null && resp.statusCode() == 200) {
                try {
                    var json = com.google.gson.JsonParser.parseString(resp.body());
                    if (json.isJsonNull()) {
                        contracts.remove(uuid);
                    } else if (json.isJsonObject()) {
                        var contract = json.getAsJsonObject();
                        if (contract.has("status") && "active".equals(contract.get("status").getAsString())) {
                            contracts.put(uuid, contract);
                        } else {
                            contracts.remove(uuid);
                        }
                    }
                    return;
                } catch (Exception ignored) {}
            }
            queryContract(player, false, false);
        });
    }
    private void sampleEconomy() {
        // A ten-second sample is credited only following recent physical activity.
        // Lag never creates extra time, and ticks on UTC midnight belong to the
        // preceding interval, avoiding a fabricated activity day from a boundary.
        String day = java.time.Instant.now().minusSeconds(10).atZone(java.time.ZoneOffset.UTC).toLocalDate().toString();
        long now=System.currentTimeMillis();
        synchronized (economyLock) {
            for (Player player : getServer().getOnlinePlayers()) {
                if (!isAuthenticated(player) || player.getGameMode()!=org.bukkit.GameMode.SURVIVAL) continue;
                long previous=economySampleAt.getOrDefault(player.getUniqueId(),now);
                economySampleAt.put(player.getUniqueId(),now);
                long seconds=Math.max(0,Math.min(10,(now-previous)/1000));
                if (seconds==0 || now-lastActive.getOrDefault(player.getUniqueId(),0L)>60_000L) continue;
                names.put(player.getUniqueId(),player.getName());
                EconomyCount count=economyCounts.computeIfAbsent(new EconomyKey(player.getUniqueId(),day,""), k -> new EconomyCount());
                count.seconds+=seconds;
            }
        }
    }
    @EventHandler(priority=EventPriority.MONITOR,ignoreCancelled=true)
    public void onEconomySpawn(org.bukkit.event.entity.CreatureSpawnEvent event) {
        if (!(event.getEntity() instanceof org.bukkit.entity.Enemy)) return;
        var key = new NamespacedKey(this, "quest_artificial");
        if (QuestRules.isArtificialSpawnReason(event.getSpawnReason().name())) {
            event.getEntity().getPersistentDataContainer().set(key, org.bukkit.persistence.PersistentDataType.BYTE, (byte) 1);
        }
    }
    private void economyKill(EntityDeathEvent event, Player killer) {
        if (killer.getGameMode() != org.bukkit.GameMode.SURVIVAL || !(event.getEntity() instanceof org.bukkit.entity.Enemy)) return;
        if (event.getEntity().getPersistentDataContainer().has(new NamespacedKey(this, "quest_artificial"), org.bukkit.persistence.PersistentDataType.BYTE)) return;
        UUID uuid = killer.getUniqueId();
        lastActive.put(uuid, System.currentTimeMillis());
        var contract = contracts.get(uuid);
        boolean hunt = questAccepts(killer, "hunting");
        boolean starterKill = questAccepts(killer, "starter_18") || questAccepts(killer, "starter_34");
        if (!hunt && !starterKill) return;
        synchronized (economyLock) {
            var count = economyCounts.computeIfAbsent(new EconomyKey(uuid, economyDay(), contract.get("id").getAsString()), k -> new EconomyCount());
            if (hunt) count.kills++;
            else count.starterProgress++;
        }
        checkAndNotifyQuestReady(killer);
    }
    private boolean questAccepts(Player player,String kind) {
        if(!isAuthenticated(player)||player.getGameMode()!=org.bukkit.GameMode.SURVIVAL)return false;
        var contract=contracts.get(player.getUniqueId());
        return contract!=null && contract.get("status").getAsString().equals("active")
            && System.currentTimeMillis()/1000<contract.get("expires").getAsLong()
            && (contract.has("kind")?contract.get("kind").getAsString():"hunting").equals(kind);
    }
    private void questProgress(Player player,String kind,int counter,int amount) {
        if(amount<=0||!questAccepts(player,kind))return;
        UUID uuid=player.getUniqueId();var contract=contracts.get(uuid);
        synchronized(economyLock) {
            var count=economyCounts.computeIfAbsent(new EconomyKey(uuid,economyDay(),contract.get("id").getAsString()),k->new EconomyCount());
            switch(counter) {
                case 2 -> count.fish+=amount;
                case 3 -> count.crops+=amount;
                case 4 -> count.mined+=amount;
                case 5 -> count.smelted+=amount;
                case 6 -> count.wood+=amount;
                case 7 -> count.beds+=amount;
                case 8 -> count.privates+=amount;
                case 9 -> count.smeltedAny+=amount;
                case 10 -> count.ranching+=amount;
                case 11 -> count.starterProgress+=amount;
                default -> throw new IllegalArgumentException("Unknown objective");
            }
        }
        checkAndNotifyQuestReady(player);
    }

    private final Set<String> questReadyNotified = ConcurrentHashMap.newKeySet();
    private final Set<UUID> autoQuestInFlight = ConcurrentHashMap.newKeySet();

    private long getPendingQuestDelta(UUID uuid, String contractId, String kind, boolean secondary) {
        if (uuid == null || contractId == null || contractId.isEmpty() || kind == null) return 0L;
        long total = 0L;
        synchronized (economyLock) {
            for (var entry : economyCounts.entrySet()) {
                EconomyKey key = entry.getKey();
                if (!uuid.equals(key.uuid()) || !contractId.equals(key.contract())) continue;
                EconomyCount c = entry.getValue();
                if (secondary) {
                    if ("starter_iron".equals(kind)) total += c.smelted;
                } else {
                    total += switch (kind) {
                        case "hunting" -> c.kills;
                        case "fishing" -> c.fish;
                        case "farming" -> c.crops;
                        case "mining" -> c.mined;
                        case "lumberjack" -> c.wood;
                        case "smelting" -> c.smeltedAny;
                        case "ranching" -> c.ranching;
                        case "starter_iron" -> c.mined;
                        case "starter_wood" -> c.wood;
                        case "starter_bed" -> c.beds;
                        case "starter_private" -> c.privates;
                        default -> c.starterProgress;
                    };
                }
            }
        }
        return total;
    }

    private String formatQuestDisplayName(String kind, boolean en) {
        if (kind == null) return en ? "Quest" : "Квест";
        var starterMatch = QuestRules.starterByKind(kind);
        if (starterMatch != null) {
            return starterMatch.title(en);
        }
        return switch (kind) {
            case "hunting" -> en ? "Hunting" : "Охота";
            case "fishing" -> en ? "Fishing" : "Рыбалка";
            case "farming" -> en ? "Farming" : "Фермерство";
            case "mining" -> en ? "Mining" : "Шахтёрство";
            case "lumberjack" -> en ? "Lumberjack" : "Лесоруб";
            case "smelting" -> en ? "Smelting" : "Плавка";
            case "ranching" -> en ? "Ranching" : "Животноводство";
            default -> kind;
        };
    }

    private String formatActiveQuestHud(Player player, boolean en, int maxTitleLen) {
        if (player == null) return null;
        UUID uuid = player.getUniqueId();
        var contract = contracts.get(uuid);
        if (contract == null || !contract.has("status") || !"active".equals(contract.get("status").getAsString())) {
            return null;
        }
        if (contract.has("expires") && System.currentTimeMillis() / 1000L >= contract.get("expires").getAsLong()) {
            return null;
        }
        String kind = contract.has("kind") ? contract.get("kind").getAsString() : "hunting";
        String id = contract.has("id") ? contract.get("id").getAsString() : "";
        long target = contract.has("target") ? contract.get("target").getAsLong() : 1L;
        long baseProg = contract.has("progress") ? contract.get("progress").getAsLong() : 0L;
        long prog = Math.min(target, baseProg + getPendingQuestDelta(uuid, id, kind, false));
        boolean ready = prog >= target;
        String title = formatQuestDisplayName(kind, en).replace("<", "").replace(">", "");
        if (title.length() > maxTitleLen) {
            title = title.substring(0, Math.max(1, maxTitleLen - 1)) + "…";
        }
        if ("starter_iron".equals(kind)) {
            long baseSec = contract.has("secondary_progress") ? contract.get("secondary_progress").getAsLong() : 0L;
            long sec = Math.min(target, baseSec + getPendingQuestDelta(uuid, id, kind, true));
            ready = prog >= target && sec >= target;
            if (ready) {
                return "<color:#fde047>" + title + "</color> <color:#4ade80><bold>" + (en ? "✔ Ready!" : "✔ Готов!") + "</bold></color>";
            }
            return "<color:#bae6fd>" + title + "</color> <color:#475569>·</color> <color:#fde047><bold>" + prog + "/" + target + " · " + sec + "/" + target + "</bold></color>";
        }
        if (ready) {
            return "<color:#fde047>" + title + "</color> <color:#4ade80><bold>" + (en ? "✔ Ready!" : "✔ Готов!") + "</bold></color>";
        }
        return "<color:#bae6fd>" + title + "</color> <color:#475569>·</color> <color:#fde047><bold>" + prog + "/" + target + "</bold></color>";
    }

    private void checkAndNotifyQuestReady(Player player) {
        if (player == null || !player.isOnline()) return;
        UUID uuid = player.getUniqueId();
        var contract = contracts.get(uuid);
        if (contract == null || !contract.has("status") || !"active".equals(contract.get("status").getAsString())) {
            return;
        }
        if (contract.has("expires") && System.currentTimeMillis() / 1000L >= contract.get("expires").getAsLong()) {
            return;
        }
        String kind = contract.has("kind") ? contract.get("kind").getAsString() : "hunting";
        String id = contract.has("id") ? contract.get("id").getAsString() : "";
        long target = contract.has("target") ? contract.get("target").getAsLong() : 1L;
        long prog = (contract.has("progress") ? contract.get("progress").getAsLong() : 0L)
            + getPendingQuestDelta(uuid, id, kind, false);
        boolean ready = prog >= target;
        if ("starter_iron".equals(kind)) {
            long sec = (contract.has("secondary_progress") ? contract.get("secondary_progress").getAsLong() : 0L)
                + getPendingQuestDelta(uuid, id, kind, true);
            ready = ready && sec >= target;
        }
        if (!ready) return;

        if (questReadyNotified.add(uuid + ":" + id)) {
            boolean en = isEnglish(player);
            String title = formatQuestDisplayName(kind, en);
            player.sendActionBar(Component.text(en
                ? "§a✔ Completed: §e" + title + " §7— delivering reward..."
                : "§a✔ Выполнен: §e" + title + " §7— начисляем награду..."));
            player.playSound(player.getLocation(), Sound.ENTITY_PLAYER_LEVELUP, 0.9f, 1.3f);
            getServer().getScheduler().runTaskAsynchronously(this, () -> {
                flushEconomy(requestTimeout);
            });
        }
    }

    private void autoAcceptAvailableQuestAsync(Player player) {
        if (player == null || !player.isOnline() || !isAuthenticated(player)) return;
        UUID uuid = player.getUniqueId();
        if (!autoQuestInFlight.add(uuid)) return;

        String username = player.getName();
        getServer().getScheduler().runTaskAsynchronously(this, () -> {
            try {
                flushEconomy(requestTimeout);
                var ovBody = new com.google.gson.JsonObject();
                ovBody.addProperty("uuid", uuid.toString());
                ovBody.addProperty("username", username);
                var ovResp = post(internalBase + "/economy/quests/overview", ovBody.toString(), requestTimeout);
                if (ovResp == null || ovResp.statusCode() != 200) return;
                var overview = com.google.gson.JsonParser.parseString(ovResp.body()).getAsJsonObject();
                if (overview.has("active_contract") && !overview.get("active_contract").isJsonNull()) {
                    var active = overview.getAsJsonObject("active_contract");
                    if (active.has("status") && "active".equals(active.get("status").getAsString())) {
                        contracts.put(uuid, active);
                        return;
                    }
                }
                boolean starterCompleted = overview.has("starter_completed") && overview.get("starter_completed").getAsBoolean();
                if (starterCompleted) return;
                int starterStep = overview.has("starter_step") ? overview.get("starter_step").getAsInt() : 1;
                if (starterStep < 1 || starterStep > QuestRules.STARTER_QUESTS.size()) return;
                String nextKind = QuestRules.STARTER_QUESTS.get(starterStep - 1).kind();

                var startBody = new com.google.gson.JsonObject();
                startBody.addProperty("uuid", uuid.toString());
                startBody.addProperty("username", username);
                startBody.addProperty("start", true);
                startBody.addProperty("kind", nextKind);
                var startResp = post(economyBase + "/contract", startBody.toString(), requestTimeout);
                if (startResp == null || startResp.statusCode() != 200) return;
                var contractJson = com.google.gson.JsonParser.parseString(startResp.body()).getAsJsonObject();
                contracts.put(uuid, contractJson);
                String acceptedKind = contractJson.has("kind") ? contractJson.get("kind").getAsString() : nextKind;
                int target = contractJson.has("target") ? contractJson.get("target").getAsInt() : 1;
                long reward = contractJson.has("reward") ? contractJson.get("reward").getAsLong() : 0L;
                getServer().getScheduler().runTask(this, () -> {
                    if (!player.isOnline() || !isAuthenticated(player)) return;
                    boolean en = isEnglish(player);
                    String title = formatQuestDisplayName(acceptedKind, en);
                    player.playSound(player.getLocation(), Sound.UI_TOAST_CHALLENGE_COMPLETE, 0.8f, 1.2f);
                    player.sendMessage(en
                        ? "§8[§6Quests§8] §aAuto-accepted starter quest: §f" + title + " §7(Target: §e" + target + "§7, Reward: §6" + reward + " coins§7)"
                        : "§8[§6Квесты§8] §aАвтоматически принят стартовый квест: §f" + title + " §7(Цель: §e" + target + "§7, Награда: §6" + reward + " монет§7)");
                });
            } catch (Exception ignored) {
            } finally {
                autoQuestInFlight.remove(uuid);
            }
        });
    }
    private boolean ironOre(org.bukkit.block.Block block) {
        return block.getType()==org.bukkit.Material.IRON_ORE||block.getType()==org.bukkit.Material.DEEPSLATE_IRON_ORE;
    }
    private boolean isMiningOre(org.bukkit.block.Block block) {
        String name = block.getType().name();
        return name.endsWith("_ORE") || name.equals("ANCIENT_DEBRIS");
    }
    private boolean isLog(org.bukkit.block.Block block) {
        String name = block.getType().name();
        return name.endsWith("_LOG") || name.endsWith("_WOOD") || name.endsWith("_STEM") || name.endsWith("_HYPHAE");
    }
    private long orePosition(org.bukkit.block.Block block) {return ((long)block.getY()<<8)|((block.getZ()&15)<<4)|(block.getX()&15);}
    private boolean placedOre(org.bukkit.block.Block block,boolean add,boolean remove) {
        var key=new NamespacedKey(this,"quest_placed_iron");var data=block.getChunk().getPersistentDataContainer();
        long[] saved=data.getOrDefault(key,org.bukkit.persistence.PersistentDataType.LONG_ARRAY,new long[0]);
        var positions=new java.util.HashSet<Long>();for(long position:saved)positions.add(position);
        boolean exists=positions.contains(orePosition(block));
        if(add)positions.add(orePosition(block));if(remove)positions.remove(orePosition(block));
        if(add||remove) {if(positions.isEmpty())data.remove(key);else data.set(key,org.bukkit.persistence.PersistentDataType.LONG_ARRAY,positions.stream().mapToLong(Long::longValue).toArray());}
        return exists;
    }
    private boolean placedLog(org.bukkit.block.Block block,boolean add,boolean remove) {
        var key=new NamespacedKey(this,"quest_placed_log");var data=block.getChunk().getPersistentDataContainer();
        long[] saved=data.getOrDefault(key,org.bukkit.persistence.PersistentDataType.LONG_ARRAY,new long[0]);
        var positions=new java.util.HashSet<Long>();for(long position:saved)positions.add(position);
        boolean exists=positions.contains(orePosition(block));
        if(add)positions.add(orePosition(block));if(remove)positions.remove(orePosition(block));
        if(add||remove) {if(positions.isEmpty())data.remove(key);else data.set(key,org.bukkit.persistence.PersistentDataType.LONG_ARRAY,positions.stream().mapToLong(Long::longValue).toArray());}
        return exists;
    }
    private boolean isTrackedPlacedBlock(org.bukkit.block.Block block) {
        return isMiningOre(block) || block.getType() == Material.OBSIDIAN;
    }
    @EventHandler(priority=EventPriority.MONITOR,ignoreCancelled=true)
    public void onQuestOrePlace(BlockPlaceEvent event) {
        if(isTrackedPlacedBlock(event.getBlockPlaced()))placedOre(event.getBlockPlaced(),true,false);
        if(isLog(event.getBlockPlaced()))placedLog(event.getBlockPlaced(),true,false);
        if(event.getBlockPlaced().getType().name().endsWith("_BED"))questProgress(event.getPlayer(),"starter_bed",7,1);
    }
    @EventHandler(priority=EventPriority.MONITOR,ignoreCancelled=true)
    public void onQuestBedEnter(org.bukkit.event.player.PlayerBedEnterEvent event) {
        if(event.getBedEnterResult()==org.bukkit.event.player.PlayerBedEnterEvent.BedEnterResult.OK) {
            Player player=event.getPlayer();
            if(isAuthenticated(player)) {
                lastActive.put(player.getUniqueId(),System.currentTimeMillis());
                questProgress(player,"starter_bed",7,1);
            }
        }
    }
    @EventHandler(priority=EventPriority.MONITOR,ignoreCancelled=true)
    public void onQuestPiston(org.bukkit.event.block.BlockPistonExtendEvent event) {
        for(var block:event.getBlocks()) {
            if(isTrackedPlacedBlock(block))placedOre(block.getRelative(event.getDirection()),true,false);
            if(isLog(block))placedLog(block.getRelative(event.getDirection()),true,false);
        }
    }
    @EventHandler(priority=EventPriority.MONITOR,ignoreCancelled=true)
    public void onQuestPistonRetract(org.bukkit.event.block.BlockPistonRetractEvent event) {
        for(var block:event.getBlocks()) {
            if(isTrackedPlacedBlock(block))placedOre(block.getRelative(event.getDirection()),true,false);
            if(isLog(block))placedLog(block.getRelative(event.getDirection()),true,false);
        }
    }
    @EventHandler(priority=EventPriority.MONITOR,ignoreCancelled=true)
    public void onQuestHarvest(BlockBreakEvent event) {
        Player player=event.getPlayer();var block=event.getBlock();
        boolean ore = isMiningOre(block);
        boolean tracked = isTrackedPlacedBlock(block);
        boolean placed = tracked && placedOre(block,false,true);
        if(!isAuthenticated(player)||player.getGameMode()!=org.bukkit.GameMode.SURVIVAL||!event.isDropItems())return;
        Material mat = block.getType();
        boolean hasDrops = !block.getDrops(player.getInventory().getItemInMainHand(), player).isEmpty();
        if(ironOre(block)&&!placed&&block.getDrops(player.getInventory().getItemInMainHand(),player).stream().anyMatch(item->item.getType()==org.bukkit.Material.RAW_IRON))questProgress(player,"starter_iron",4,1);
        if(ore && !placed && hasDrops) {
            questProgress(player,"mining",4,1);
            questProgress(player,"starter_36",11,1);
            if(mat==Material.COAL_ORE||mat==Material.DEEPSLATE_COAL_ORE) questProgress(player,"starter_09",11,1);
            if(mat==Material.COPPER_ORE||mat==Material.DEEPSLATE_COPPER_ORE) questProgress(player,"starter_13",11,1);
            if(mat==Material.REDSTONE_ORE||mat==Material.DEEPSLATE_REDSTONE_ORE) questProgress(player,"starter_25",11,1);
            if(mat==Material.LAPIS_ORE||mat==Material.DEEPSLATE_LAPIS_ORE) questProgress(player,"starter_26",11,1);
            if(mat==Material.GOLD_ORE||mat==Material.DEEPSLATE_GOLD_ORE||mat==Material.NETHER_GOLD_ORE) questProgress(player,"starter_27",11,1);
            if(mat==Material.DIAMOND_ORE||mat==Material.DEEPSLATE_DIAMOND_ORE) questProgress(player,"starter_29",11,1);
            if(mat==Material.NETHER_QUARTZ_ORE) questProgress(player,"starter_33",11,1);
        }
        if(mat==Material.OBSIDIAN && !placed && hasDrops) questProgress(player,"starter_32",11,1);
        if(QuestRules.stoneBlock(mat.name()) && hasDrops) questProgress(player,"starter_05",11,1);
        if(isLog(block)&&!placedLog(block,false,true)) {
            questProgress(player,"starter_wood",6,1);
            questProgress(player,"lumberjack",6,1);
            questProgress(player,"starter_19",11,1);
        }
        if(block.getBlockData() instanceof org.bukkit.block.data.Ageable crop&&QuestRules.harvest(block.getType().name(),crop.getAge(),crop.getMaximumAge())) {
            questProgress(player,"farming",3,1);
            questProgress(player,"starter_12",11,1);
            questProgress(player,"starter_22",11,1);
        }
    }
    @EventHandler(priority=EventPriority.MONITOR,ignoreCancelled=true)
    public void onQuestFish(PlayerFishEvent event) {
        if(event.getState()!=PlayerFishEvent.State.CAUGHT_FISH||!(event.getCaught() instanceof org.bukkit.entity.Item caught))return;
        if(!QuestRules.fish(caught.getItemStack().getType().name()))return;
        if(isAuthenticated(event.getPlayer()))lastActive.put(event.getPlayer().getUniqueId(),System.currentTimeMillis());
        questProgress(event.getPlayer(),"fishing",2,1);
        questProgress(event.getPlayer(),"starter_16",11,1);
        questProgress(event.getPlayer(),"starter_35",11,1);
    }
    @EventHandler(priority=EventPriority.MONITOR)
    public void onQuestSmelt(org.bukkit.event.inventory.FurnaceExtractEvent event) {
        Player player = event.getPlayer();
        int amt = event.getItemAmount();
        if(amt<=0)return;
        if(isAuthenticated(player))lastActive.put(player.getUniqueId(),System.currentTimeMillis());
        Material mat = event.getItemType();
        if(mat==org.bukkit.Material.IRON_INGOT) questProgress(player,"starter_iron",5,amt);
        if(QuestRules.smeltable(mat.name())) questProgress(player,"smelting",9,amt);
        if(mat==org.bukkit.Material.GLASS) questProgress(player,"starter_11",11,amt);
        if(QuestRules.cookedFood(mat.name())) questProgress(player,"starter_17",11,amt);
        if(mat==org.bukkit.Material.GOLD_INGOT) questProgress(player,"starter_28",11,amt);
    }
    private int craftedAmount(CraftItemEvent event, Player player) {
        if (player.getGameMode() != org.bukkit.GameMode.SURVIVAL) return 0;
        ItemStack result = event.getRecipe().getResult();
        if (result == null || result.getType().isAir()) return 0;
        int perCraft = result.getAmount();
        int maxStack = result.getMaxStackSize();
        ItemStack cursor = event.getCursor();
        boolean cursorEmpty = cursor == null || cursor.getType().isAir();
        boolean cursorMatches = !cursorEmpty && cursor.isSimilar(result);
        int cursorAmt = cursorEmpty ? 0 : cursor.getAmount();
        boolean hotbarEmpty = true;
        if (event.getClick() == org.bukkit.event.inventory.ClickType.NUMBER_KEY && event.getHotbarButton() >= 0) {
            ItemStack hotbarItem = player.getInventory().getItem(event.getHotbarButton());
            hotbarEmpty = hotbarItem == null || hotbarItem.getType().isAir();
        }
        int maxCrafts = 0;
        int space = 0;
        if (event.isShiftClick()) {
            maxCrafts = Integer.MAX_VALUE;
            for (ItemStack ing : event.getInventory().getMatrix()) {
                if (ing != null && !ing.getType().isAir()) {
                    maxCrafts = Math.min(maxCrafts, ing.getAmount());
                }
            }
            if (maxCrafts == Integer.MAX_VALUE) maxCrafts = 0;
            for (ItemStack slot : player.getInventory().getStorageContents()) {
                if (slot == null || slot.getType().isAir()) space += maxStack;
                else if (slot.isSimilar(result)) space += Math.max(0, maxStack - slot.getAmount());
            }
        }
        return QuestRules.computeCraftedAmount(
            event.isShiftClick(),
            event.getClick().name(),
            event.getAction().name(),
            perCraft,
            maxStack,
            cursorEmpty,
            cursorMatches,
            cursorAmt,
            hotbarEmpty,
            maxCrafts,
            space
        );
    }
    @EventHandler(priority=EventPriority.MONITOR,ignoreCancelled=true)
    public void onQuestCraft(CraftItemEvent event) {
        if (!(event.getWhoClicked() instanceof Player player)) return;
        ItemStack result = event.getRecipe().getResult();
        if (result == null || result.getType().isAir()) return;
        int amt = craftedAmount(event, player);
        if (amt <= 0) return;
        if (isAuthenticated(player)) lastActive.put(player.getUniqueId(), System.currentTimeMillis());
        Material mat = result.getType();
        String name = mat.name();
        if (mat == Material.TORCH || mat == Material.SOUL_TORCH) questProgress(player, "starter_06", 11, amt);
        else if (mat == Material.CHEST || mat == Material.TRAPPED_CHEST) questProgress(player, "starter_07", 11, amt);
        else if (mat == Material.FURNACE || mat == Material.BLAST_FURNACE || mat == Material.SMOKER) questProgress(player, "starter_08", 11, amt);
        else if (mat == Material.BREAD) questProgress(player, "starter_10", 11, amt);
        else if (mat == Material.SHIELD) questProgress(player, "starter_14", 11, amt);
        else if (QuestRules.ironArmor(name)) questProgress(player, "starter_15", 11, amt);
        else if (mat == Material.ARROW) questProgress(player, "starter_23", 11, amt);
        else if (QuestRules.diamondTool(name)) questProgress(player, "starter_30", 11, amt);
    }
    @EventHandler(priority=EventPriority.MONITOR,ignoreCancelled=true)
    public void onQuestBreed(EntityBreedEvent event) {
        if (!(event.getBreeder() instanceof Player player)) return;
        if (isAuthenticated(player)) lastActive.put(player.getUniqueId(), System.currentTimeMillis());
        questProgress(player, "ranching", 10, 1);
        questProgress(player, "starter_21", 11, 1);
    }
    @EventHandler(priority=EventPriority.MONITOR,ignoreCancelled=true)
    public void onQuestShear(org.bukkit.event.player.PlayerShearEntityEvent event) {
        Player player = event.getPlayer();
        if (isAuthenticated(player)) lastActive.put(player.getUniqueId(), System.currentTimeMillis());
        questProgress(player, "ranching", 10, 1);
        questProgress(player, "starter_20", 11, 1);
    }
    @EventHandler(priority=EventPriority.MONITOR,ignoreCancelled=true)
    public void onQuestTame(org.bukkit.event.entity.EntityTameEvent event) {
        if (!(event.getOwner() instanceof Player player)) return;
        if (isAuthenticated(player)) lastActive.put(player.getUniqueId(), System.currentTimeMillis());
        questProgress(player, "ranching", 10, 1);
        questProgress(player, "starter_24", 11, 1);
    }
    @EventHandler(priority=EventPriority.MONITOR,ignoreCancelled=true)
    public void onQuestEnchant(EnchantItemEvent event) {
        Player player = event.getEnchanter();
        if (isAuthenticated(player)) lastActive.put(player.getUniqueId(), System.currentTimeMillis());
        questProgress(player, "starter_31", 11, 1);
    }
    private boolean flushEconomy(Duration timeout) {
        synchronized (economyFlushLock) {
            if (economyPending!=null && !sendEconomyPending(timeout)) return false;
            // One immutable player batch at a time. Batches include zero activity
            // after authentication, so an idle newcomer still receives their grant.
            while (true) {
                com.google.gson.JsonObject body=new com.google.gson.JsonObject();
                Map<EconomyKey,long[]> snapshot=new LinkedHashMap<>();
                synchronized (economyLock) {
                    if (economyCounts.isEmpty()) return true;
                    UUID uuid=economyCounts.keySet().iterator().next().uuid();
                    String username=names.get(uuid); if (username==null) return false;
                    body.addProperty("id",UUID.randomUUID().toString()); body.addProperty("uuid",uuid.toString()); body.addProperty("username",username);
                    var days=new com.google.gson.JsonArray();
                    for (var entry:economyCounts.entrySet()) {
                        if (!entry.getKey().uuid().equals(uuid) || snapshot.size()>=1000) continue;
                        var key=entry.getKey(); var count=entry.getValue();
                        long[] captured=count.snapshot();
                        long seconds=captured[0],kills=captured[1],fish=captured[2],crops=captured[3],mined=captured[4],smelted=captured[5],wood=captured[6],beds=captured[7],privates=captured[8],smeltedAny=captured[9],ranching=captured[10],starterProg=captured[11];
                        var day=new com.google.gson.JsonObject(); day.addProperty("day",key.day()); day.addProperty("active_seconds",seconds); day.addProperty("kills",kills);
                        if (!key.contract().isEmpty()) day.addProperty("contract_id",key.contract());
                        day.addProperty("fish_caught",fish);day.addProperty("crops_harvested",crops);day.addProperty("iron_mined",mined);day.addProperty("iron_smelted",smelted);
                        if(wood>0) day.addProperty("wood_collected",wood);
                        if(beds>0) day.addProperty("bed_used",beds);
                        if(privates>0) day.addProperty("private_placed",privates);
                        if(smeltedAny>0) day.addProperty("smelted_any",smeltedAny);
                        if(ranching>0) day.addProperty("ranching_actions",ranching);
                        if(starterProg>0) day.addProperty("starter_progress",starterProg);
                        days.add(day); snapshot.put(key,captured);
                    }
                    body.add("days",days);
                }
                try {
                    Path temporary=economyOutbox.resolveSibling("pending-economy.tmp");
                    Files.writeString(temporary,body.toString());
                    Files.move(temporary,economyOutbox,StandardCopyOption.ATOMIC_MOVE,StandardCopyOption.REPLACE_EXISTING);
                    economyPending=body.toString(); economyPendingCounts=snapshot;
                } catch(IOException error) {getLogger().warning("Cannot persist economy report: "+error);return false;}
                if (!sendEconomyPending(timeout)) return false;
            }
        }
    }
    private boolean sendEconomyPending(Duration timeout) {
        String payload = economyPending;
        var response = post(economyBase + "/report", payload, timeout);
        if (response == null || response.statusCode() != 200) return false;
        try { Files.deleteIfExists(economyOutbox); } catch (IOException error) { return false; }
        synchronized (economyLock) {
            for (var entry : economyPendingCounts.entrySet()) {
                var count = economyCounts.get(entry.getKey()); if (count == null) continue;
                count.subtract(entry.getValue());
                if (count.empty()) economyCounts.remove(entry.getKey());
            }
        }
        economyPending = null; economyPendingCounts = Map.of();
        try {
            if (payload != null && response.body() != null && !response.body().isBlank()) {
                var sentJson = com.google.gson.JsonParser.parseString(payload).getAsJsonObject();
                var respJson = com.google.gson.JsonParser.parseString(response.body()).getAsJsonObject();
                if (sentJson.has("uuid") && !respJson.has("replayed")) {
                    UUID uuid = UUID.fromString(sentJson.get("uuid").getAsString());
                    if (respJson.has("coins") && !respJson.get("coins").isJsonNull()) {
                        cachedBalances.put(uuid, respJson.get("coins").getAsLong());
                    }
                    com.google.gson.JsonObject nextActive = null;
                    if (respJson.has("active_contract") && !respJson.get("active_contract").isJsonNull()) {
                        var candidate = respJson.getAsJsonObject("active_contract");
                        if (candidate.has("status") && "active".equals(candidate.get("status").getAsString())) {
                            contracts.put(uuid, candidate);
                            nextActive = candidate;
                        } else {
                            contracts.remove(uuid);
                        }
                    } else if (respJson.has("active_contract")) {
                        contracts.remove(uuid);
                    }
                    if (respJson.has("completed") && respJson.get("completed").isJsonArray()) {
                        var completedArr = respJson.getAsJsonArray("completed");
                        if (completedArr.size() > 0) {
                            com.google.gson.JsonObject finalNext = nextActive;
                            getServer().getScheduler().runTask(this, () -> {
                                Player p = getServer().getPlayer(uuid);
                                if (p == null || !p.isOnline() || !isAuthenticated(p)) return;
                                boolean en = isEnglish(p);
                                boolean finishedAllStarters = false;
                                for (var el : completedArr) {
                                    var c = el.getAsJsonObject();
                                    String cKind = c.has("kind") ? c.get("kind").getAsString() : "hunting";
                                    long cReward = c.has("reward") ? c.get("reward").getAsLong() : 0L;
                                    String cTitle = formatQuestDisplayName(cKind, en);
                                    if ("starter_36".equals(cKind)) finishedAllStarters = true;
                                    p.sendMessage(en
                                        ? "§8[§6Quests§8] §a✔ Quest completed: §f" + cTitle + " §8(§6+" + cReward + " coins§8)"
                                        : "§8[§6Квесты§8] §a✔ Квест выполнен: §f" + cTitle + " §8(§6+" + cReward + " монет§8)");
                                }
                                p.playSound(p.getLocation(), Sound.UI_TOAST_CHALLENGE_COMPLETE, 0.9f, 1.2f);
                                if (finalNext != null) {
                                    String nextKind = finalNext.has("kind") ? finalNext.get("kind").getAsString() : "";
                                    var nextStarter = QuestRules.starterByKind(nextKind);
                                    if (nextStarter != null) {
                                        p.sendMessage(en
                                            ? "§8[§6Quests§8] §b▶ Next Stage #" + nextStarter.stage() + ": §e" + nextStarter.title(true) + " §7(" + nextStarter.desc(true) + ", §6" + nextStarter.reward() + " coins§7)"
                                            : "§8[§6Квесты§8] §b▶ Следующий этап #" + nextStarter.stage() + ": §e" + nextStarter.title(false) + " §7(" + nextStarter.desc(false) + ", §6" + nextStarter.reward() + " монет§7)");
                                        p.sendActionBar(Component.text(en
                                            ? "§b▶ Stage #" + nextStarter.stage() + ": §e" + nextStarter.title(true)
                                            : "§b▶ Этап #" + nextStarter.stage() + ": §e" + nextStarter.title(false)));
                                    }
                                } else if (finishedAllStarters) {
                                    p.sendMessage(en
                                        ? "§8[§6Quests§8] §6★ All 36 Starter Stages complete! §aDaily Contracts are now unlocked in §f/quests§a!"
                                        : "§8[§6Квесты§8] §6★ Все 36 стартовых этапов пройдены! §aЕжедневные контракты теперь открыты в §f/quests§a!");
                                }
                            });
                        }
                    }
                }
            }
        } catch (Exception ignored) {}
        return true;
    }
    private void queryContract(Player player, boolean start, boolean announceResult) {queryContract(player,start,announceResult,"hunting");}
    private void queryContract(Player player, boolean start, boolean announceResult,String kind) {
        UUID uuid=player.getUniqueId(); String username=player.getName();
        boolean en = isEnglish(player);
        getServer().getScheduler().runTaskAsynchronously(this,() -> {
            String message;
            if (!flushEconomy(requestTimeout)) {
                message = en
                    ? "[Quests] Cannot sync activity. Try /quests again."
                    : "§c[Квесты] Не удалось синхронизировать прогресс. Повторите /quests позже.";
            } else {
                var body=new com.google.gson.JsonObject(); body.addProperty("uuid",uuid.toString()); body.addProperty("username",username);body.addProperty("start",start);body.addProperty("kind",kind);
                var response=post(economyBase+"/contract",body.toString(),requestTimeout);
                if(response==null) {
                    message = en ? "[Quests] The panel is unavailable. Try again." : "§c[Квесты] Сервер панели недоступен. Попробуйте чуть позже.";
                } else if(response.statusCode()==429) {
                    message = en ? "[Quests] Daily limit reached: two contracts per UTC day." : "§e[Квесты] Дневной лимит исчерпан: не более 2 контрактов в сутки (UTC).";
                } else if(response.statusCode()==402) {
                    message = en
                        ? "[Quests] No funded coin reward is available. Coin shares renew at UTC midnight after observed activity; your existing coins are unchanged."
                        : "§e[Квесты] Сейчас нет доступного фонда монет. Новые награды обновляются в 00:00 UTC; ваш баланс не изменился.";
                } else if(response.statusCode()!=200) {
                    message = en ? "[Quests] Cannot load your contract. Try again." : "§c[Квесты] Не удалось загрузить контракт. Повторите попытку.";
                } else {
                    try {
                        var json=com.google.gson.JsonParser.parseString(response.body());
                        if(json.isJsonNull()) {
                            contracts.remove(uuid);
                            autoAcceptAvailableQuestAsync(player);
                            message = en
                                ? "[Quests] Use /quests to open the Quests Board and begin your Starter Journey."
                                : "§b[Квесты] §7Откройте доску квестов через §f/quests§7, чтобы начать путь новичка!";
                        } else {
                            var contract=json.getAsJsonObject(); contracts.put(uuid,contract);
                            if (!contract.has("status") || !"active".equals(contract.get("status").getAsString())) {
                                autoAcceptAvailableQuestAsync(player);
                            } else {
                                getServer().getScheduler().runTask(this, () -> checkAndNotifyQuestReady(player));
                            }
                            String objective=contract.has("kind")?contract.get("kind").getAsString():"hunting";
                            int progress=contract.get("progress").getAsInt(),target=contract.get("target").getAsInt();
                            var starterMatch = QuestRules.starterByKind(objective);
                            String goal = ifStarterGoal(objective, starterMatch, progress, target, contract, en);
                            String legacy="";
                            if(contract.has("iron") && (contract.get("iron").getAsInt()>0||contract.get("bread").getAsInt()>0||contract.get("xp").getAsInt()>0)) {
                                legacy = en
                                    ? "; existing promised items: "+contract.get("iron")+" iron, "+contract.get("bread")+" bread, "+contract.get("xp")+" XP"
                                    : "; предметы в награду: "+contract.get("iron")+" железа, "+contract.get("bread")+" хлеба, "+contract.get("xp")+" опыта";
                            }
                            String rawStatus = contract.get("status").getAsString();
                            String statusLabel = en
                                ? (rawStatus.equals("paid") ? "completed" : rawStatus)
                                : switch (rawStatus) {
                                    case "paid" -> "выполнен";
                                    case "active" -> "активен";
                                    case "expired" -> "истёк";
                                    default -> rawStatus;
                                };
                            message = en
                                ? "[Quests] "+statusLabel+": "+goal+". Reward: "+contract.get("reward").getAsLong()+" coins"+legacy+". Two contracts per UTC day; 24-hour expiry. Use /quests (visual GUI) or /quests start [hunting|fishing|farming|mining|lumberjack|smelting|ranching]."
                                : "§b[Квесты] §7Статус — §f"+statusLabel+"§7: "+goal+". Награда: §6"+contract.get("reward").getAsLong()+" монет"+legacy+"§7. Доступно 2 контракта в сутки (срок 24 ч). Меню: §f/quests§7.";
                        }
                    }catch(Exception error) {message = en ? "[Quests] Could not read the contract. Try again." : "§c[Квесты] Ошибка чтения контракта. Попробуйте снова.";}
                }
            }
            if(announceResult) {
                String result=message;
                try {getServer().getScheduler().runTask(this,() -> {if(player.isOnline() && isAuthenticated(player))player.sendMessage(result);});}catch(Exception ignored){}
            }
        });
    }

    private String ifStarterGoal(String objective, QuestRules.StarterQuest starterMatch, int progress, int target, com.google.gson.JsonObject contract) {
        return ifStarterGoal(objective, starterMatch, progress, target, contract, true);
    }

    private String ifStarterGoal(String objective, QuestRules.StarterQuest starterMatch, int progress, int target, com.google.gson.JsonObject contract, boolean en) {
        if ("starter_iron".equals(objective)) {
            return en
                ? "Mine iron ore: " + progress + "/" + target + "; smelt/extract iron ingots: " + contract.get("secondary_progress").getAsInt() + "/" + target
                : "Добыть железной руды: " + progress + "/" + target + "; выплавить слитков: " + contract.get("secondary_progress").getAsInt() + "/" + target;
        }
        if (starterMatch != null) {
            return starterMatch.desc(en) + ": " + progress + "/" + target;
        }
        if (!en) {
            return switch (objective) {
                case "fishing" -> "Поймать рыбу удочкой: " + progress + "/" + target;
                case "farming" -> "Собрать спелый урожай: " + progress + "/" + target;
                case "mining" -> "Добыть природные руды: " + progress + "/" + target;
                case "lumberjack" -> "Срубить природные брёвна: " + progress + "/" + target;
                case "smelting" -> "Переплавить руду или еду в печи: " + progress + "/" + target;
                case "ranching" -> "Развести, постричь или приручить животных: " + progress + "/" + target;
                default -> "Природные враждебные мобы: " + progress + "/" + target;
            };
        }
        return switch (objective) {
            case "fishing" -> "Catch fish with a rod: " + progress + "/" + target;
            case "farming" -> "Harvest mature wheat, carrots, potatoes or beetroot: " + progress + "/" + target;
            case "mining" -> "Mine natural underground ores: " + progress + "/" + target;
            case "lumberjack" -> "Chop natural wood logs: " + progress + "/" + target;
            case "smelting" -> "Smelt ores, glass, or cook food in a furnace: " + progress + "/" + target;
            case "ranching" -> "Breed, shear, or tame animals: " + progress + "/" + target;
            default -> "Natural hostile mobs: " + progress + "/" + target;
        };
    }

    static final class QuestHolder implements org.bukkit.inventory.InventoryHolder {
        private final org.bukkit.inventory.Inventory inventory;
        private final com.google.gson.JsonObject overview;
        private final int chapter;
        QuestHolder(int size, String title, com.google.gson.JsonObject overview, int chapter) {
            this.inventory = org.bukkit.Bukkit.createInventory(this, size, net.kyori.adventure.text.Component.text(title));
            this.overview = overview;
            this.chapter = chapter;
        }
        @Override public org.bukkit.inventory.Inventory getInventory() { return inventory; }
        com.google.gson.JsonObject getOverview() { return overview; }
        int getChapter() { return chapter; }
    }

    static String formatQuestProgressBar(int current, int max, int barLength) {
        if (max <= 0) return "§8[§a" + "█".repeat(barLength) + "§8]";
        int filled = Math.min(barLength, Math.max(0, (int) Math.round(((double) current / max) * barLength)));
        int empty = barLength - filled;
        return "§8[§a" + "█".repeat(filled) + "§7" + "░".repeat(empty) + "§8]";
    }

    static String formatQuestExpiry(long expirySeconds) {
        return formatQuestExpiry(expirySeconds, true);
    }

    static String formatQuestExpiry(long expirySeconds, boolean en) {
        long remaining = Math.max(0, expirySeconds - (System.currentTimeMillis() / 1000));
        long hours = remaining / 3600;
        long minutes = (remaining % 3600) / 60;
        return en ? (hours + "h " + minutes + "m") : (hours + "ч " + minutes + "м");
    }

    private void openQuestsGui(Player player) {
        openQuestsGui(player, 0);
    }

    private void openQuestsGui(Player player, int requestedChapter) {
        UUID uuid = player.getUniqueId();
        String username = player.getName();
        player.sendMessage(tr(player, "§b[Квесты] §7Загружаем доску квестов...", "[Quests] Loading quest board..."));
        getServer().getScheduler().runTaskAsynchronously(this, () -> {
            flushEconomy(requestTimeout);
            String url = internalBase + "/economy/quests/overview";
            var body = new com.google.gson.JsonObject();
            body.addProperty("uuid", uuid.toString());
            body.addProperty("username", username);
            var response = post(url, body.toString(), requestTimeout);
            if (response == null || response.statusCode() != 200) {
                getServer().getScheduler().runTask(this, () -> {
                    if (player.isOnline() && isAuthenticated(player)) {
                        player.sendMessage(tr(player,
                            "§c[Квесты] Доска квестов временно недоступна. Попробуйте снова.",
                            "[Quests] The quest board is unavailable. Please try again."));
                    }
                });
                return;
            }
            try {
                var overview = com.google.gson.JsonParser.parseString(response.body()).getAsJsonObject();
                getServer().getScheduler().runTask(this, () -> {
                    if (!player.isOnline() || !isAuthenticated(player)) return;
                    buildAndOpenQuestsInventory(player, overview, requestedChapter);
                });
            } catch (Exception ex) {
                getLogger().warning("Failed to parse quests overview: " + ex);
            }
        });
    }

    private void startContractFromGui(Player player, String kind) {
        UUID uuid = player.getUniqueId();
        String username = player.getName();
        player.sendMessage(tr(player, "§b[Квесты] §7Активируем контракт: " + kind + "...", "[Quests] Starting contract: " + kind + "..."));
        getServer().getScheduler().runTaskAsynchronously(this, () -> {
            flushEconomy(requestTimeout);
            var body = new com.google.gson.JsonObject();
            body.addProperty("uuid", uuid.toString());
            body.addProperty("username", username);
            body.addProperty("start", true);
            body.addProperty("kind", kind);
            var response = post(economyBase + "/contract", body.toString(), requestTimeout);
            getServer().getScheduler().runTask(this, () -> {
                if (!player.isOnline() || !isAuthenticated(player)) return;
                boolean en = isEnglish(player);
                if (response == null) {
                    player.sendMessage(en ? "[Quests] The panel is unavailable. Try again." : "§c[Квесты] Сайт временно недоступен. Попробуйте снова.");
                    player.playSound(player.getLocation(), Sound.ENTITY_VILLAGER_NO, 1.0f, 1.0f);
                } else if (response.statusCode() == 429) {
                    player.sendMessage(en ? "[Quests] Daily limit reached: two contracts per UTC day." : "§e[Квесты] Дневной лимит исчерпан: 2 контракта в сутки (UTC).");
                    player.playSound(player.getLocation(), Sound.ENTITY_VILLAGER_NO, 1.0f, 1.0f);
                } else if (response.statusCode() == 402) {
                    player.sendMessage(en ? "[Quests] No funded coin reward is available. Coin shares renew at UTC midnight." : "§e[Квесты] Фонд монет на сегодня пуст. Обновление в 00:00 UTC.");
                    player.playSound(player.getLocation(), Sound.ENTITY_VILLAGER_NO, 1.0f, 1.0f);
                } else if (response.statusCode() != 200) {
                    player.sendMessage(en ? "[Quests] Cannot start this contract. Try again." : "§c[Квесты] Не удалось взять этот контракт. Попробуйте снова.");
                    player.playSound(player.getLocation(), Sound.ENTITY_VILLAGER_NO, 1.0f, 1.0f);
                } else {
                    try {
                        var json = com.google.gson.JsonParser.parseString(response.body()).getAsJsonObject();
                        contracts.put(uuid, json);
                        String startedKind = json.has("kind") ? json.get("kind").getAsString() : kind;
                        int target = json.get("target").getAsInt();
                        long reward = json.get("reward").getAsLong();
                        player.playSound(player.getLocation(), Sound.UI_TOAST_CHALLENGE_COMPLETE, 0.9f, 1.2f);
                        player.playSound(player.getLocation(), Sound.ENTITY_PLAYER_LEVELUP, 0.7f, 1.4f);
                        var starterMatch = QuestRules.starterByKind(startedKind);
                        String kindName = starterMatch != null
                            ? (en ? "Starter " : "Этап ") + starterMatch.stage() + ": " + starterMatch.title(en)
                            : switch (startedKind) {
                                case "hunting" -> en ? "Hunting" : "Охота";
                                case "fishing" -> en ? "Fishing" : "Рыбалка";
                                case "farming" -> en ? "Farming" : "Фермерство";
                                case "mining" -> en ? "Mining" : "Шахтёрство";
                                case "lumberjack" -> en ? "Lumberjack" : "Лесоруб";
                                case "smelting" -> en ? "Smelting" : "Плавка";
                                case "ranching" -> en ? "Ranching" : "Животноводство";
                                default -> startedKind;
                            };
                        player.sendMessage(en
                            ? "§8[§6Quests§8] §aAccepted §f" + kindName + " §aContract! §7Target: §e" + target + " §7| Reward: §6" + reward + " coins"
                            : "§8[§6Квесты§8] §aКонтракт принят: §f" + kindName + "§a! §7Цель: §e" + target + " §7| Награда: §6" + reward + " монет");
                        openQuestsGui(player, 0);
                    } catch (Exception ex) {
                        player.sendMessage(en ? "[Quests] Contract started!" : "§a[Квесты] Контракт взят!");
                    }
                }
            });
        });
    }

    private void buildAndOpenQuestsInventory(Player player, com.google.gson.JsonObject overview, int requestedChapter) {
        boolean en = isEnglish(player);
        int totalStarter = QuestRules.STARTER_QUESTS.size();
        boolean starterCompleted = overview.has("starter_completed") && overview.get("starter_completed").getAsBoolean();
        int starterStep = overview.has("starter_step") ? overview.get("starter_step").getAsInt() : (starterCompleted ? totalStarter + 1 : 1);
        int defaultChapter = starterCompleted ? 1 : Math.min(QuestRules.CHAPTER_TITLES.size(), Math.max(1, ((starterStep - 1) / 6) + 1));
        int chapter = (requestedChapter >= 1 && requestedChapter <= QuestRules.CHAPTER_TITLES.size()) ? requestedChapter : defaultChapter;

        QuestHolder holder = new QuestHolder(54, en ? ("§8Quests Board §7(Ch. " + chapter + "/6)") : ("§8Доска квестов §7(Гл. " + chapter + "/6)"), overview, chapter);
        org.bukkit.inventory.Inventory inv = holder.getInventory();

        int completedToday = overview.has("daily_completed_today") ? overview.get("daily_completed_today").getAsInt() : 0;
        int dailyLimit = overview.has("daily_limit") ? overview.get("daily_limit").getAsInt() : 2;
        long coins = overview.has("coins") ? overview.get("coins").getAsLong() : 0;
        long reward = overview.has("reward") ? overview.get("reward").getAsLong() : 0;
        long baseReward = overview.has("base_reward") ? overview.get("base_reward").getAsLong() : reward;
        int huntingTarget = overview.has("hunting_target") ? overview.get("hunting_target").getAsInt() : 10;
        int fishingTarget = overview.has("fishing_target") ? overview.get("fishing_target").getAsInt() : 5;
        int farmingTarget = overview.has("farming_target") ? overview.get("farming_target").getAsInt() : 16;
        int miningTarget = overview.has("mining_target") ? overview.get("mining_target").getAsInt() : 12;
        int lumberjackTarget = overview.has("lumberjack_target") ? overview.get("lumberjack_target").getAsInt() : 20;
        int smeltingTarget = overview.has("smelting_target") ? overview.get("smelting_target").getAsInt() : 16;
        int ranchingTarget = overview.has("ranching_target") ? overview.get("ranching_target").getAsInt() : 6;

        com.google.gson.JsonObject active = overview.has("active_contract") && !overview.get("active_contract").isJsonNull()
            ? overview.getAsJsonObject("active_contract") : null;
        if (active != null) {
            contracts.put(player.getUniqueId(), active);
        } else {
            contracts.remove(player.getUniqueId());
        }

        ItemStack border = new ItemStack(Material.GRAY_STAINED_GLASS_PANE);
        ItemMeta bm = border.getItemMeta();
        if (bm != null) {
            bm.displayName(net.kyori.adventure.text.Component.text("§7 "));
            border.setItemMeta(bm);
        }
        for (int i = 0; i < 54; i++) {
            inv.setItem(i, border.clone());
        }

        // Slot 4: Player Stats
        ItemStack stats = new ItemStack(Material.NETHER_STAR);
        ItemMeta sm = stats.getItemMeta();
        if (sm != null) {
            sm.displayName(net.kyori.adventure.text.Component.text(en ? "§e§l📜 Quests & Economy Status" : "§e§l📜 Статус квестов и экономики"));
            List<net.kyori.adventure.text.Component> lore = new ArrayList<>();
            lore.add(net.kyori.adventure.text.Component.text((en ? "§7Player: §f" : "§7Игрок: §f") + player.getName()));
            lore.add(net.kyori.adventure.text.Component.text(en
                ? String.format(Locale.ROOT, "§7Coin Balance: §6%,d coins", coins)
                : String.format(Locale.ROOT, "§7Баланс: §6%,d монет", coins)));
            lore.add(net.kyori.adventure.text.Component.text(en
                ? "§7Starter Journey: " + (starterCompleted ? "§a✔ Completed (" + totalStarter + "/" + totalStarter + ")" : "§e⭐ Stage " + starterStep + " of " + totalStarter)
                : "§7Путь новичка: " + (starterCompleted ? "§a✔ Пройден (" + totalStarter + "/" + totalStarter + ")" : "§e⭐ Этап " + starterStep + " из " + totalStarter)));
            lore.add(net.kyori.adventure.text.Component.text((en ? "§7Viewing Chapter: §b" : "§7Глава: §b") + QuestRules.chapterTitle(chapter - 1, en)));
            lore.add(net.kyori.adventure.text.Component.text(en
                ? "§7Daily Contracts Completed: §b" + completedToday + "/" + dailyLimit + " §7Today"
                : "§7Контрактов сегодня: §b" + completedToday + "/" + dailyLimit));
            lore.add(net.kyori.adventure.text.Component.text(en
                ? "§7Funded Daily Reward: §6" + reward + " coins" + (reward < baseReward ? " §8(Base: " + baseReward + ")" : "")
                : "§7Дневная награда: §6" + reward + " монет" + (reward < baseReward ? " §8(База: " + baseReward + ")" : "")));
            lore.add(net.kyori.adventure.text.Component.text("§8--------------------------------"));
            if (active != null && "active".equals(active.get("status").getAsString())) {
                String activeKind = active.get("kind").getAsString();
                var activeStarter = QuestRules.starterByKind(activeKind);
                String activeLabel = activeStarter != null
                    ? ((en ? "Stage " : "Этап ") + activeStarter.stage() + ": " + activeStarter.title(en))
                    : activeKind;
                lore.add(net.kyori.adventure.text.Component.text((en ? "§a▶ Active Quest: §e" : "§a▶ Активный квест: §e") + activeLabel));
            } else {
                lore.add(net.kyori.adventure.text.Component.text(en ? "§eClick an available contract to begin!" : "§eНажмите на доступный квест, чтобы начать!"));
            }
            sm.lore(lore);
            stats.setItemMeta(sm);
        }
        inv.setItem(4, stats);

        // Row 1: Chapter Pagination (Slots 9..17)
        if (chapter > 1) {
            inv.setItem(9, createChapterPageButton(false, chapter - 1, en));
        }
        int startStage = (chapter - 1) * 6 + 1;
        for (int offset = 0; offset < 6; offset++) {
            var sq = QuestRules.starterByStage(startStage + offset);
            if (sq != null) {
                Material icon = Material.matchMaterial(sq.iconName());
                if (icon == null) icon = Material.OAK_LOG;
                inv.setItem(10 + offset, createStarterStageItem(sq.stage(), sq.kind(), sq.title(en), sq.desc(en), sq.target(), sq.reward(), icon, active, starterStep, starterCompleted, en));
            }
        }
        if (chapter < QuestRules.CHAPTER_TITLES.size()) {
            inv.setItem(17, createChapterPageButton(true, chapter + 1, en));
        }

        // Row 2 (Slot 22): Chapter Indicator
        ItemStack chapterBanner = new ItemStack(Material.WRITABLE_BOOK);
        ItemMeta chm = chapterBanner.getItemMeta();
        if (chm != null) {
            chm.displayName(net.kyori.adventure.text.Component.text(en
                ? "§6§lChapter " + chapter + " of 6: §e" + QuestRules.chapterTitle(chapter - 1, true)
                : "§6§lГлава " + chapter + " из 6: §e" + QuestRules.chapterTitle(chapter - 1, false)));
            int doneInChapter = starterCompleted ? 6 : Math.max(0, Math.min(6, starterStep - startStage));
            chm.lore(List.of(
                net.kyori.adventure.text.Component.text((en ? "§7Stages in Chapter: §e" : "§7Этапы в главе: §e") + startStage + " – " + (startStage + 5)),
                net.kyori.adventure.text.Component.text((en ? "§7Chapter Progress: " : "§7Прогресс главы: ") + formatQuestProgressBar(doneInChapter, 6, 12) + " §a" + doneInChapter + "/6"),
                net.kyori.adventure.text.Component.text(en ? "§7Use the arrows on the sides to browse chapters." : "§7Листайте главы стрелками по бокам.")
            ));
            chapterBanner.setItemMeta(chm);
        }
        inv.setItem(22, chapterBanner);

        // Row 3: 7 Daily Contracts Board (Slots 28..34)
        if (!starterCompleted) {
            inv.setItem(28, createLockedContractItem(en ? "Hunting" : "Охота", huntingTarget, reward, Material.DIAMOND_SWORD, en));
            inv.setItem(29, createLockedContractItem(en ? "Fishing" : "Рыбалка", fishingTarget, reward, Material.FISHING_ROD, en));
            inv.setItem(30, createLockedContractItem(en ? "Farming" : "Фермерство", farmingTarget, reward, Material.GOLDEN_HOE, en));
            inv.setItem(31, createLockedContractItem(en ? "Mining" : "Шахтёрство", miningTarget, reward, Material.DIAMOND_PICKAXE, en));
            inv.setItem(32, createLockedContractItem(en ? "Lumberjack" : "Лесоруб", lumberjackTarget, reward, Material.IRON_AXE, en));
            inv.setItem(33, createLockedContractItem(en ? "Smelting" : "Плавка", smeltingTarget, reward, Material.FURNACE, en));
            inv.setItem(34, createLockedContractItem(en ? "Ranching" : "Животноводство", ranchingTarget, reward, Material.SHEARS, en));
        } else {
            inv.setItem(28, createDailyContractItem("hunting", en ? "🏹 Hunting Contract" : "🏹 Контракт: Охота", en ? "Track down and slay natural hostile monsters." : "Выслеживайте и убивайте природных враждебных мобов.", huntingTarget, reward, Material.DIAMOND_SWORD, active, completedToday >= dailyLimit, en));
            inv.setItem(29, createDailyContractItem("fishing", en ? "🎣 Fishing Contract" : "🎣 Контракт: Рыбалка", en ? "Cast your line and catch fish from rivers and seas." : "Закиньте удочку и поймайте рыбу в водоёмах.", fishingTarget, reward, Material.FISHING_ROD, active, completedToday >= dailyLimit, en));
            inv.setItem(30, createDailyContractItem("farming", en ? "🌾 Farming Contract" : "🌾 Контракт: Фермерство", en ? "Harvest mature wheat, carrots, potatoes, or beetroots." : "Соберите спелую пшеницу, морковь, картофель или свёклу.", farmingTarget, reward, Material.GOLDEN_HOE, active, completedToday >= dailyLimit, en));
            inv.setItem(31, createDailyContractItem("mining", en ? "⛏ Mining Contract" : "⛏ Контракт: Шахтёрство", en ? "Delve deep underground and mine natural ores." : "Спуститесь под землю и добудьте природные руды.", miningTarget, reward, Material.DIAMOND_PICKAXE, active, completedToday >= dailyLimit, en));
            inv.setItem(32, createDailyContractItem("lumberjack", en ? "🪓 Lumberjack Contract" : "🪓 Контракт: Лесоруб", en ? "Chop down natural forest logs and timber." : "Срубите природные стволы деревьев в лесу.", lumberjackTarget, reward, Material.IRON_AXE, active, completedToday >= dailyLimit, en));
            inv.setItem(33, createDailyContractItem("smelting", en ? "🔥 Smelting Contract" : "🔥 Контракт: Плавка", en ? "Smelt ores, glass, or cook food in a furnace." : "Переплавляйте руду, стекло или готовьте еду в печи.", smeltingTarget, reward, Material.FURNACE, active, completedToday >= dailyLimit, en));
            inv.setItem(34, createDailyContractItem("ranching", en ? "🐑 Ranching Contract" : "🐑 Контракт: Животноводство", en ? "Breed livestock, shear sheep, or tame companions." : "Разводите скот, стригите овец или приручайте питомцев.", ranchingTarget, reward, Material.SHEARS, active, completedToday >= dailyLimit, en));
        }

        // Slot 47: Refresh
        ItemStack refresh = new ItemStack(Material.CLOCK);
        ItemMeta rm = refresh.getItemMeta();
        if (rm != null) {
            rm.displayName(net.kyori.adventure.text.Component.text(en ? "§e§l⏱ Refresh Quests" : "§e§l⏱ Обновить квесты"));
            rm.lore(en
                ? List.of(
                    net.kyori.adventure.text.Component.text("§7Click to update live quest progress"),
                    net.kyori.adventure.text.Component.text("§7and synchronize counters with the server.")
                )
                : List.of(
                    net.kyori.adventure.text.Component.text("§7Нажмите, чтобы обновить текущий прогресс"),
                    net.kyori.adventure.text.Component.text("§7и синхронизировать счётчики с сервером.")
                ));
            refresh.setItemMeta(rm);
        }
        inv.setItem(47, refresh);

        // Slot 49: Active Tracker Compass
        ItemStack tracker = new ItemStack(Material.COMPASS);
        ItemMeta tm = tracker.getItemMeta();
        if (tm != null) {
            if (active != null && "active".equals(active.get("status").getAsString())) {
                String activeKind = active.get("kind").getAsString();
                int prog = active.get("progress").getAsInt();
                int tgt = active.get("target").getAsInt();
                var activeStarter = QuestRules.starterByKind(activeKind);
                tm.displayName(net.kyori.adventure.text.Component.text(en ? "§e§l🧭 Active Objective Tracker" : "§e§l🧭 Трекер текущей цели"));
                List<net.kyori.adventure.text.Component> tlore = new ArrayList<>();
                tlore.add(net.kyori.adventure.text.Component.text((en ? "§7Objective: §f" : "§7Цель: §f") + (activeStarter != null ? ((en ? "Stage " : "Этап ") + activeStarter.stage() + ": " + activeStarter.title(en)) : activeKind.toUpperCase(Locale.ROOT))));
                if ("starter_iron".equals(activeKind)) {
                    int mined = prog;
                    int smelted = active.get("secondary_progress").getAsInt();
                    tlore.add(net.kyori.adventure.text.Component.text((en ? "§f • Mine Iron Ore: §e" : "§f • Железная руда: §e") + mined + "/" + tgt));
                    tlore.add(net.kyori.adventure.text.Component.text((en ? "§f • Smelt Iron Ingots: §e" : "§f • Выплавлено слитков: §e") + smelted + "/" + tgt));
                    int total = mined + smelted;
                    int max = tgt * 2;
                    int pct = max > 0 ? (int) Math.round(((double) total / max) * 100) : 0;
                    tlore.add(net.kyori.adventure.text.Component.text((en ? "§7Progress: §e" : "§7Прогресс: §e") + total + "/" + max + " (" + pct + "%)"));
                    tlore.add(net.kyori.adventure.text.Component.text((en ? "§7Bar: " : "§7Шкала: ") + formatQuestProgressBar(total, max, 14)));
                } else {
                    int pct = tgt > 0 ? (int) Math.round(((double) prog / tgt) * 100) : 0;
                    tlore.add(net.kyori.adventure.text.Component.text((en ? "§7Progress: §e" : "§7Прогресс: §e") + prog + "/" + tgt + " (" + pct + "%)"));
                    tlore.add(net.kyori.adventure.text.Component.text((en ? "§7Bar: " : "§7Шкала: ") + formatQuestProgressBar(prog, tgt, 14)));
                }
                if (active.has("expires")) {
                    if (activeKind.startsWith("starter_")) {
                        tlore.add(net.kyori.adventure.text.Component.text(en ? "§7Time Limit: §aNo expiration" : "§7Срок: §aБез ограничения"));
                    } else {
                        tlore.add(net.kyori.adventure.text.Component.text((en ? "§7Time Remaining: §e" : "§7Осталось: §e") + formatQuestExpiry(active.get("expires").getAsLong(), en)));
                    }
                }
                tm.lore(tlore);
                tm.addEnchant(Enchantment.LURE, 1, true);
                tm.addItemFlags(ItemFlag.HIDE_ENCHANTS);
            } else {
                tm.displayName(net.kyori.adventure.text.Component.text(en ? "§7🧭 Objective Tracker" : "§7🧭 Трекер цели"));
                tm.lore(en
                    ? List.of(
                        net.kyori.adventure.text.Component.text("§7No active quest selected."),
                        net.kyori.adventure.text.Component.text("§eClick any available quest above to start.")
                    )
                    : List.of(
                        net.kyori.adventure.text.Component.text("§7Активный квест не выбран."),
                        net.kyori.adventure.text.Component.text("§eНажмите на любой доступный квест выше.")
                    ));
            }
            tracker.setItemMeta(tm);
        }
        inv.setItem(49, tracker);

        // Slot 51: Quest Guidelines
        ItemStack book = new ItemStack(Material.BOOK);
        ItemMeta bom = book.getItemMeta();
        if (bom != null) {
            bom.displayName(net.kyori.adventure.text.Component.text(en ? "§6§l⭐ Quest Guidelines" : "§6§l⭐ Правила квестов"));
            bom.lore(en
                ? List.of(
                    net.kyori.adventure.text.Component.text("§7• Complete the §e36 Starter Stages §7(6 chapters) to unlock Daily Contracts."),
                    net.kyori.adventure.text.Component.text("§7• 2 Daily Contracts allowed per UTC day."),
                    net.kyori.adventure.text.Component.text("§7• Daily types: Hunting, Fishing, Farming, Mining,"),
                    net.kyori.adventure.text.Component.text("§7  Lumberjack, Smelting, and Ranching."),
                    net.kyori.adventure.text.Component.text("§7• Contracts expire after 24 hours."),
                    net.kyori.adventure.text.Component.text("§7• Hostile monsters, ores, obsidian, and logs must be natural.")
                )
                : List.of(
                    net.kyori.adventure.text.Component.text("§7• Пройдите §e36 стартовых этапов §7(6 глав), чтобы открыть контракты дня."),
                    net.kyori.adventure.text.Component.text("§7• Доступно до 2 ежедневных контрактов в сутки (UTC)."),
                    net.kyori.adventure.text.Component.text("§7• Направления: охота, рыбалка, ферма, шахта,"),
                    net.kyori.adventure.text.Component.text("§7  лесозаготовка, плавка и животноводство."),
                    net.kyori.adventure.text.Component.text("§7• Срок выполнения контракта — 24 часа."),
                    net.kyori.adventure.text.Component.text("§7• Засчитываются только природные мобы, руды, брёвна и обсидиан.")
                ));
            book.setItemMeta(bom);
        }
        inv.setItem(51, book);

        // Slot 53: Close
        ItemStack close = new ItemStack(Material.BARRIER);
        ItemMeta cm = close.getItemMeta();
        if (cm != null) {
            cm.displayName(net.kyori.adventure.text.Component.text(en ? "§c§lClose Menu" : "§c§lЗакрыть меню"));
            cm.lore(List.of(net.kyori.adventure.text.Component.text(en ? "§7Click to exit the quest board." : "§7Нажмите, чтобы закрыть доску квестов.")));
            close.setItemMeta(cm);
        }
        inv.setItem(53, close);

        player.openInventory(inv);
        player.playSound(player.getLocation(), Sound.BLOCK_CHEST_OPEN, 0.8f, 1.2f);
    }

    private ItemStack createChapterPageButton(boolean next, int targetChapter, boolean en) {
        ItemStack item = new ItemStack(Material.ARROW);
        ItemMeta meta = item.getItemMeta();
        if (meta != null) {
            meta.displayName(net.kyori.adventure.text.Component.text(en
                ? (next ? ("§e§lNext Chapter ▶ §7(" + targetChapter + "/6)") : ("§e§l◀ Prev Chapter §7(" + targetChapter + "/6)"))
                : (next ? ("§e§lСледующая глава ▶ §7(" + targetChapter + "/6)") : ("§e§l◀ Предыдущая глава §7(" + targetChapter + "/6)"))));
            meta.lore(List.of(net.kyori.adventure.text.Component.text((en ? "§7Click to view Chapter " : "§7Открыть главу ") + targetChapter + ": §f" + QuestRules.chapterTitle(targetChapter - 1, en))));
            item.setItemMeta(meta);
        }
        return item;
    }

    private ItemStack createStarterStageItem(int stage, String kind, String title, String desc, int target, long stageReward, Material icon, com.google.gson.JsonObject active, int currentStep, boolean allCompleted, boolean en) {
        boolean isDone = allCompleted || currentStep > stage;
        boolean isCurrent = !allCompleted && currentStep == stage;
        boolean isActive = active != null && kind.equals(active.get("kind").getAsString()) && "active".equals(active.get("status").getAsString());

        ItemStack item = new ItemStack(icon);
        ItemMeta meta = item.getItemMeta();
        if (meta == null) return item;

        List<net.kyori.adventure.text.Component> lore = new ArrayList<>();
        lore.add(net.kyori.adventure.text.Component.text((en ? "§7Stage " : "§7Этап ") + stage + ": " + desc));
        lore.add(net.kyori.adventure.text.Component.text("§8--------------------------------"));

        if (isDone) {
            meta.displayName(net.kyori.adventure.text.Component.text(en
                ? "§a§l✔ Stage " + stage + ": " + title + " §2[DONE]"
                : "§a§l✔ Этап " + stage + ": " + title + " §2[ГОТОВО]"));
            lore.add(net.kyori.adventure.text.Component.text(en
                ? "§a✔ Completed! Reward: §6" + stageReward + " coins"
                : "§a✔ Выполнено! Награда: §6" + stageReward + " монет"));
            meta.addEnchant(Enchantment.LURE, 1, true);
            meta.addItemFlags(ItemFlag.HIDE_ENCHANTS);
        } else if (isCurrent) {
            meta.displayName(net.kyori.adventure.text.Component.text(en
                ? "§e§l⭐ Stage " + stage + ": " + title + (isActive ? " §a[ACTIVE]" : " §e[CURRENT]")
                : "§e§l⭐ Этап " + stage + ": " + title + (isActive ? " §a[АКТИВЕН]" : " §e[ДОСТУПЕН]")));
            if ("starter_iron".equals(kind)) {
                int mined = isActive ? active.get("progress").getAsInt() : 0;
                int smelted = isActive ? active.get("secondary_progress").getAsInt() : 0;
                int total = mined + smelted;
                int max = target * 2;
                int pct = max > 0 ? (int) Math.round(((double) total / max) * 100) : 0;
                lore.add(net.kyori.adventure.text.Component.text((en ? "§f • Mine Iron Ore: §e" : "§f • Железная руда: §e") + mined + "/" + target));
                lore.add(net.kyori.adventure.text.Component.text((en ? "§f • Smelt Iron Ingots: §e" : "§f • Слитки железа: §e") + smelted + "/" + target));
                lore.add(net.kyori.adventure.text.Component.text((en ? "§7Live Progress: " : "§7Прогресс: ") + formatQuestProgressBar(total, max, 12) + " §b" + pct + "%"));
            } else {
                int prog = isActive ? active.get("progress").getAsInt() : 0;
                int pct = target > 0 ? (int) Math.round(((double) prog / target) * 100) : 0;
                lore.add(net.kyori.adventure.text.Component.text((en ? "§f • Objective: §e" : "§f • Прогресс: §e") + prog + "/" + target));
                lore.add(net.kyori.adventure.text.Component.text((en ? "§7Live Progress: " : "§7Шкала: ") + formatQuestProgressBar(prog, target, 12) + " §b" + pct + "%"));
            }
            lore.add(net.kyori.adventure.text.Component.text(en ? "§7Stage Reward: §6" + stageReward + " coins" : "§7Награда за этап: §6" + stageReward + " монет"));
            lore.add(net.kyori.adventure.text.Component.text("§8--------------------------------"));
            if (isActive) {
                lore.add(net.kyori.adventure.text.Component.text(en ? "§a§l▶ Currently tracking progress" : "§a§l▶ Прогресс отслеживается"));
                meta.addEnchant(Enchantment.LURE, 1, true);
                meta.addItemFlags(ItemFlag.HIDE_ENCHANTS);
            } else {
                lore.add(net.kyori.adventure.text.Component.text(en ? "§e§lClick to Begin Stage " + stage + "!" : "§e§lНажмите, чтобы начать этап " + stage + "!"));
            }
        } else {
            meta.displayName(net.kyori.adventure.text.Component.text((en ? "§c§l🔒 Stage " : "§c§l🔒 Этап ") + stage + ": " + title));
            lore.add(net.kyori.adventure.text.Component.text(en ? "§cLocked! Complete Stage " + (stage - 1) + " first." : "§cЗакрыто! Сначала пройдите этап " + (stage - 1) + "."));
            lore.add(net.kyori.adventure.text.Component.text(en
                ? "§7Target: §e" + target + " §7| Reward: §6" + stageReward + " coins"
                : "§7Цель: §e" + target + " §7| Награда: §6" + stageReward + " монет"));
        }
        meta.lore(lore);
        item.setItemMeta(meta);
        return item;
    }

    private ItemStack createLockedContractItem(String kindName, int target, long reward, Material icon, boolean en) {
        ItemStack item = new ItemStack(Material.IRON_BARS);
        ItemMeta meta = item.getItemMeta();
        if (meta != null) {
            meta.displayName(net.kyori.adventure.text.Component.text(en ? "§c§l🔒 " + kindName + " Contract" : "§c§l🔒 Контракт: " + kindName));
            meta.lore(en
                ? List.of(
                    net.kyori.adventure.text.Component.text("§7Requirement: §eComplete all " + QuestRules.STARTER_QUESTS.size() + " Starter Stages"),
                    net.kyori.adventure.text.Component.text("§7Target: §e" + target + " §7| Daily Limit: §b2 contracts/day"),
                    net.kyori.adventure.text.Component.text(""),
                    net.kyori.adventure.text.Component.text("§8Graduate from the Starter Trials to unlock.")
                )
                : List.of(
                    net.kyori.adventure.text.Component.text("§7Условие: §eпройти все " + QuestRules.STARTER_QUESTS.size() + " стартовых этапов"),
                    net.kyori.adventure.text.Component.text("§7Цель: §e" + target + " §7| Лимит: §b2 контракта/день"),
                    net.kyori.adventure.text.Component.text(""),
                    net.kyori.adventure.text.Component.text("§8Откроется после прохождения пути новичка.")
                ));
            item.setItemMeta(meta);
        }
        return item;
    }

    private ItemStack createDailyContractItem(String kind, String displayName, String desc, int target, long reward,
                                              Material icon, com.google.gson.JsonObject active, boolean limitReached, boolean en) {
        ItemStack item = new ItemStack(icon);
        ItemMeta meta = item.getItemMeta();
        if (meta == null) return item;

        boolean isActive = active != null && kind.equals(active.get("kind").getAsString()) && "active".equals(active.get("status").getAsString());
        boolean otherActive = active != null && !kind.equals(active.get("kind").getAsString()) && "active".equals(active.get("status").getAsString());

        List<net.kyori.adventure.text.Component> lore = new ArrayList<>();
        lore.add(net.kyori.adventure.text.Component.text("§7" + desc));
        lore.add(net.kyori.adventure.text.Component.text("§8--------------------------------"));

        if (isActive) {
            int progress = active.get("progress").getAsInt();
            int actTarget = active.get("target").getAsInt();
            long actReward = active.get("reward").getAsLong();
            int pct = actTarget > 0 ? (int) Math.round(((double) progress / actTarget) * 100) : 0;

            meta.displayName(net.kyori.adventure.text.Component.text("§a§l" + displayName + (en ? " §2[ACTIVE]" : " §2[АКТИВЕН]")));
            lore.add(net.kyori.adventure.text.Component.text((en ? "§7Objective: §e" : "§7Прогресс: §e") + progress + "/" + actTarget));
            lore.add(net.kyori.adventure.text.Component.text((en ? "§7Live Progress: " : "§7Шкала: ") + formatQuestProgressBar(progress, actTarget, 12) + " §b" + pct + "%"));
            lore.add(net.kyori.adventure.text.Component.text(en ? "§7Contract Reward: §6" + actReward + " coins" : "§7Награда: §6" + actReward + " монет"));
            if (active.has("expires")) {
                lore.add(net.kyori.adventure.text.Component.text((en ? "§7Expires in: §e" : "§7Истекает через: §e") + formatQuestExpiry(active.get("expires").getAsLong(), en)));
            }
            lore.add(net.kyori.adventure.text.Component.text("§8--------------------------------"));
            lore.add(net.kyori.adventure.text.Component.text(en ? "§a§l▶ Currently in progress" : "§a§l▶ Выполняется сейчас"));
            meta.addEnchant(Enchantment.LURE, 1, true);
            meta.addItemFlags(ItemFlag.HIDE_ENCHANTS);
        } else {
            meta.displayName(net.kyori.adventure.text.Component.text(displayName));
            lore.add(net.kyori.adventure.text.Component.text((en ? "§7Objective Target: §e" : "§7Цель: §e") + target));
            lore.add(net.kyori.adventure.text.Component.text(en ? "§7Funded Reward: §6" + reward + " coins" : "§7Награда: §6" + reward + " монет"));
            lore.add(net.kyori.adventure.text.Component.text("§8--------------------------------"));
            if (otherActive) {
                lore.add(net.kyori.adventure.text.Component.text(en ? "§eAnother contract is currently in progress." : "§eУ вас уже активен другой контракт."));
            } else if (limitReached) {
                lore.add(net.kyori.adventure.text.Component.text(en ? "§cDaily limit of 2 contracts reached today." : "§cДневной лимит из 2 контрактов исчерпан."));
            } else {
                lore.add(net.kyori.adventure.text.Component.text(en ? "§a§lClick to Accept Contract!" : "§a§lНажмите, чтобы взять контракт!"));
            }
        }
        meta.lore(lore);
        item.setItemMeta(meta);
        return item;
    }

    private final Map<UUID, com.google.gson.JsonObject> repairQuotes = new ConcurrentHashMap<>();
    private final Map<UUID, String> pendingRepairs = new ConcurrentHashMap<>();
    private final java.util.concurrent.atomic.AtomicBoolean economyTasksRunning = new java.util.concurrent.atomic.AtomicBoolean();
    private Path repairDirectory;

    private void initializeEconomyServices() {
        repairDirectory = getDataFolder().toPath().resolve("pending-repairs");
        try {
            Files.createDirectories(repairDirectory);
            try (var files=Files.list(repairDirectory)) {
                for (Path file:files.filter(p -> p.getFileName().toString().endsWith(".json")).toList()) {
                    var body=com.google.gson.JsonParser.parseString(Files.readString(file)).getAsJsonObject();
                    UUID uuid=UUID.fromString(body.get("uuid").getAsString());
                    if(!file.getFileName().toString().equals(uuid+".json")) throw new IOException("Invalid repair receipt path");
                    pendingRepairs.put(uuid,body.toString());
                }
            }
        } catch(Exception error) {throw new IllegalStateException("Cannot recover repair requests",error);}
        if(getCommand("services")!=null) {
            getCommand("services").setExecutor(this);
            getCommand("services").setTabCompleter((sender,command,alias,args) -> {
                if(!(sender instanceof Player p)||!isAuthenticated(p))return List.of();
                if(args.length==1)return List.of("repair","travel").stream().filter(v->v.startsWith(args[0].toLowerCase(Locale.ROOT))).toList();
                if(args.length==2 && args[0].equalsIgnoreCase("repair") && "confirm".startsWith(args[1].toLowerCase(Locale.ROOT)))return List.of("confirm");
                return List.of();
            });
        }
        getServer().getScheduler().runTaskTimerAsynchronously(this,this::syncEconomyServices,100L,100L);
    }
    private void economyMessage(UUID uuid, String text) {
        economyMessage(uuid, text, text);
    }

    private void economyMessage(UUID uuid, String ru, String en) {
        try {getServer().getScheduler().runTask(this,()->{
            Player p=getServer().getPlayer(uuid);
            if(p!=null&&p.isOnline()&&isAuthenticated(p)) {
                p.sendMessage(tr(p, "§b[Услуги] §7" + ru, "[Economy] " + en));
            }
        });}catch(Exception ignored){}
    }
    private void serviceCommand(Player player,String[] args) {
        if(args.length==0) {
            player.sendMessage(tr(player,
                "§b[Услуги] §7/services repair оценивает починку железной экипировки или золотой/алмазной/незеритовой брони (35/50/200/600 монет за 25% прочности, до 3 единиц в сутки UTC; резерв 1 000 монет).",
                "[Economy] /services repair shows a quote for the held iron equipment or golden/diamond/netherite armor. Repairs cost 10 coins (iron), 15 coins (gold), 60 coins (diamond), or 175 coins (netherite) per quarter durability, at most three units per UTC day; keep 1,000 coins."));
            return;
        }
        if(args.length==1 && args[0].equalsIgnoreCase("travel")) {
            player.sendMessage(tr(player,
                "§b[Услуги] §7Телепортация к приватам доступна через §f/home [1-3]§7 или §f/ps tp <1-3>§7.",
                "[Economy] Use /home [1-3] or /ps tp <1-3> for private-block fast travel."));
            return;
        }
        if(!args[0].equalsIgnoreCase("repair")||args.length>2||(args.length==2&&!args[1].equalsIgnoreCase("confirm"))) {
            player.sendMessage(tr(player,
                "§e[Услуги] Использование: /services repair [confirm]",
                "[Economy] Usage: /services repair [confirm] or /services travel"));
            return;
        }
        UUID uuid=player.getUniqueId();
        if(pendingRepairs.containsKey(uuid)) {
            player.sendMessage(tr(player,
                "§e[Услуги] Заявка на починку уже ожидает подтверждения от сайта.",
                "[Economy] A saved repair request is awaiting confirmation from the panel. It will retry automatically."));
            return;
        }
        if(args.length==2) {
            var body=repairQuotes.remove(uuid);
            if(body==null || body.get("quote_expires").getAsLong()<System.currentTimeMillis()/1000) {
                player.sendMessage(tr(player,
                    "§e[Услуги] Расчёт истёк. Введите §f/services repair §eещё раз.",
                    "[Economy] Quote expired. Use /services repair again."));
                return;
            }
            try {
                Path file=repairDirectory.resolve(uuid+".json"),temporary=repairDirectory.resolve(uuid+".tmp");
                Files.writeString(temporary,body.toString());Files.move(temporary,file,StandardCopyOption.ATOMIC_MOVE,StandardCopyOption.REPLACE_EXISTING);
                pendingRepairs.put(uuid,body.toString());
                long price = body.get("expected_price").getAsLong();
                player.sendMessage(tr(player,
                    "§a[Услуги] Починка запрошена за " + price + " монет. Не убирайте предмет из слота — при подмене монеты вернутся.",
                    "[Economy] Repair requested for "+price+" coins. Keep the item in its slot; a changed item will be refunded."));
            }catch(IOException error) {
                player.sendMessage(tr(player,
                    "§c[Услуги] Не удалось сохранить заявку на починку.",
                    "[Economy] Cannot save your repair request. No request was sent."));
            }
            return;
        }
        ItemStack item=player.getInventory().getItemInMainHand();
        if(item.isEmpty()||item.getAmount()!=1||!RepairRules.isRepairableMaterial(item.getType().name())||!(item.getItemMeta() instanceof org.bukkit.inventory.meta.Damageable damage)||damage.getDamage()<=0) {
            player.sendMessage(tr(player,
                "§e[Услуги] Возьмите в руку повреждённую железную экипировку или золотую/алмазную/незеритовую броню.",
                "[Economy] Hold a damaged iron tool, weapon or armor item, or a golden/diamond/netherite armor item."));
            return;
        }
        int max=damage.hasMaxDamage()?damage.getMaxDamage():item.getType().getMaxDurability();
        var body=new com.google.gson.JsonObject();body.addProperty("uuid",uuid.toString());body.addProperty("username",player.getName());body.addProperty("id",UUID.randomUUID().toString());body.addProperty("slot",player.getInventory().getHeldItemSlot());
        try {body.addProperty("fingerprint",InventoryNbt.fingerprint(item.serializeAsBytes()));}
        catch(Exception error){
            player.sendMessage(tr(player,
                "§c[Услуги] Не удалось прочитать этот предмет.",
                "[Economy] Cannot read this item. No repair request was sent."));
            return;
        }
        body.addProperty("key",item.getType().getKey().toString());body.addProperty("damage",damage.getDamage());body.addProperty("max_damage",max);
        getServer().getScheduler().runTaskAsynchronously(this,()->{
            var response=post(economyBase+"/repair/quote",body.toString(),requestTimeout);
            if(response==null||response.statusCode()!=200) {
                if (response!=null&&response.statusCode()==429) {
                    economyMessage(uuid, "Лимит на сегодня исчерпан (все 3 единицы починки использованы).", "All three repair units are used today.");
                } else {
                    economyMessage(uuid, "Не удалось оценить починку. Монеты не списаны.", "Cannot quote this repair. No coins were charged.");
                }
                return;
            }
            try {
                var quote=com.google.gson.JsonParser.parseString(response.body()).getAsJsonObject();
                body.addProperty("expected_price",quote.get("price").getAsLong());body.addProperty("expected_units",quote.get("units").getAsInt());body.addProperty("quote_expires",quote.get("quote_expires").getAsLong());
                repairQuotes.put(uuid,body);
                long qPrice = quote.get("price").getAsLong();
                int qUnits = quote.get("units").getAsInt();
                economyMessage(uuid,
                    "Стоимость починки: " + qPrice + " монет за " + qUnits + " ед. (по 25% прочности). На счету должно остаться не менее 1 000 монет. Подтвердите в течение 60 с: /services repair confirm.",
                    "Repair quote: "+qPrice+" coins for "+qUnits+" quarter-durability units. Keep at least 1,000 coins after payment. Use /services repair confirm within 60 seconds.");
            }catch(Exception error){
                economyMessage(uuid, "Не удалось прочитать ответ оценки. Монеты не списаны.", "Cannot read the repair quote. No coins were charged.");
            }
        });
    }
    private void syncEconomyServices() {
        if(!economyTasksRunning.compareAndSet(false,true))return;
        try {
            int sent=0;
            for(var entry:pendingRepairs.entrySet()) {
                if(sent++>=25)break;
                var response=post(economyBase+"/repair",entry.getValue(),requestTimeout);
                if(response==null||response.statusCode()>=500)break;
                int code=response.statusCode();
                String msgRu;
                String msgEn;
                if(code==200) {
                    String status=com.google.gson.JsonParser.parseString(response.body()).getAsJsonObject().get("status").getAsString();
                    switch(status) {
                        case "done" -> {
                            msgRu = "Эта починка уже выполнена. Повторного списания не было.";
                            msgEn = "This repair was already delivered. Your request was recovered without another charge.";
                        }
                        case "conflict" -> {
                            msgRu = "Предмет изменился — монеты за починку возвращены.";
                            msgEn = "This repair was refunded because the item changed. Your request was recovered without another charge.";
                        }
                        case "pending" -> {
                            msgRu = "Починка поставлена в очередь. Не убирайте предмет из слота.";
                            msgEn = "Repair is queued. Keep the original item in its slot until delivery.";
                        }
                        default -> throw new IOException("Unknown repair receipt status");
                    }
                }
                else if(code==402) { msgRu = "Недостаточно монет: после оплаты должен оставаться резерв 1 000 монет."; msgEn = "Repair was not purchased: it must leave 1,000 coins in your wallet."; }
                else if(code==412) { msgRu = "Расчёт починки изменился или истёк. Запросите /services repair заново."; msgEn = "Repair quote changed or expired. Use /services repair for a new quote."; }
                else if(code==409) { msgRu = "Другая починка уже выполняется или возник конфликт."; msgEn = "A repair is already pending, or this request conflicts. Check the original request."; }
                else if(code==429) { msgRu = "Лимит 3 единицы починки на сегодня исчерпан."; msgEn = "All three repair units are used today."; }
                else { msgRu = "Запрос починки отклонён. Повторите /services repair."; msgEn = "Repair request rejected. Use /services repair again."; }
                // Remove only after a definitive result. A lost response retains
                // the exact immutable ID, fields and quote for receipt recovery.
                Files.deleteIfExists(repairDirectory.resolve(entry.getKey()+".json"));
                pendingRepairs.remove(entry.getKey(),entry.getValue());economyMessage(entry.getKey(), msgRu, msgEn);
            }
            var response=post(economyBase+"/tasks/sync","{}",requestTimeout);
            if(response==null||response.statusCode()!=200||response.body().length()>1_000_000)return;
            for(var element:com.google.gson.JsonParser.parseString(response.body()).getAsJsonArray()) {
                String report=getServer().getScheduler().callSyncMethod(this,()->applyEconomyTask(element.getAsJsonObject())).get();
                if(report!=null) {
                    var accepted=post(economyBase+"/tasks/report",report,requestTimeout);
                    if(accepted==null||accepted.statusCode()!=200)break;
                }
            }
        }catch(Exception error){getLogger().warning("Economy delivery deferred: "+error.getClass().getSimpleName());}
        finally{economyTasksRunning.set(false);}
    }
    private String applyEconomyTask(com.google.gson.JsonObject task)throws Exception {
        UUID uuid=UUID.fromString(task.get("uuid").getAsString());
        String id=UUID.fromString(task.get("id").getAsString()).toString();
        Player player=getServer().getPlayer(uuid);
        if(player==null||!player.isOnline()||!isAuthenticated(player))return null;
        var key=new NamespacedKey(this,"economy_task");
        String saved=player.getPersistentDataContainer().getOrDefault(key,org.bukkit.persistence.PersistentDataType.STRING,"");
        com.google.gson.JsonObject result;
        boolean fresh=saved.isEmpty()||!com.google.gson.JsonParser.parseString(saved).getAsJsonObject().get("id").getAsString().equals(id);
        if(!fresh) result=com.google.gson.JsonParser.parseString(saved).getAsJsonObject();
        else {
            result=new com.google.gson.JsonObject();result.addProperty("id",id);result.addProperty("uuid",uuid.toString());result.addProperty("status","done");
            String kind=task.get("kind").getAsString();
            if(kind.equals("reward")) {
                int iron=task.get("iron").getAsInt(),bread=task.get("bread").getAsInt(),xp=task.get("xp").getAsInt();
                if(iron<0||iron>8||bread<0||bread>16||xp<0||xp>5)throw new IOException("Invalid economy reward");
                var empty=new ArrayList<Integer>();
                for(int i=0;i<36;i++){ItemStack existing=player.getInventory().getItem(i);if(existing==null||existing.isEmpty())empty.add(i);}
                if(empty.size()<(iron>0?1:0)+(bread>0?1:0))return null;
                int index=0;
                if(iron>0)player.getInventory().setItem(empty.get(index++),new ItemStack(org.bukkit.Material.IRON_INGOT,iron));
                if(bread>0)player.getInventory().setItem(empty.get(index),new ItemStack(org.bukkit.Material.BREAD,bread));
                if(xp>0)player.giveExp(xp);
            } else if(kind.equals("repair")) {
                int slot=task.get("slot").getAsInt(),before=task.get("damage").getAsInt(),max=task.get("max_damage").getAsInt(),units=task.get("units").getAsInt();
                if(slot<0||slot>40||max<1||max>10000||units<1||units>3)throw new IOException("Invalid repair task");
                ItemStack current=player.getInventory().getItem(slot);
                boolean matches=current!=null&&!current.isEmpty()&&current.getAmount()==1
                    &&current.getType().getKey().toString().equals(task.get("key").getAsString())
                    &&InventoryNbt.fingerprint(current.serializeAsBytes()).equals(task.get("fingerprint").getAsString());
                if(matches && current.getItemMeta() instanceof org.bukkit.inventory.meta.Damageable damage
                    &&damage.getDamage()==before && (damage.hasMaxDamage()?damage.getMaxDamage():current.getType().getMaxDurability())==max) {
                    ItemStack repaired=current.clone();var meta=(org.bukkit.inventory.meta.Damageable)repaired.getItemMeta();
                    meta.setDamage(Math.max(0,before-units*((max+3)/4)));repaired.setItemMeta(meta);player.getInventory().setItem(slot,repaired);
                }else result.addProperty("status","conflict");
            }else throw new IOException("Unknown economy task");
            player.getPersistentDataContainer().set(key,org.bukkit.persistence.PersistentDataType.STRING,result.toString());
        }
        player.saveData();
        Path file=getServer().getLevelDirectory().resolve("players/data").resolve(uuid+".dat");
        if(!result.toString().equals(InventoryNbt.read(Files.readAllBytes(file)).economyReceipt()))throw new IOException("Economy receipt not saved");
        inventoryPending.remove(uuid);inventoryAccepted.remove(uuid);inventoryAcceptedAt.remove(uuid);
        if(fresh) {
            boolean ok = result.get("status").getAsString().equals("done");
            player.sendMessage(ok
                ? tr(player, "§a[Экономика] Награда за квест или починка доставлена!", "[Economy] Your quest rewards or repair were delivered.")
                : tr(player, "§e[Экономика] Предмет для починки изменился — оплата будет возвращена.", "[Economy] The repair item changed. Your payment will be refunded."));
            refreshPlayerBalanceNow(player.getUniqueId());
        }
        return result.toString();
    }

    // --- Measuring and reporting statistics -----------------------------------

    /**
     * Fails closed, like the /website gate: until AuthMe has proved who the player
     * is, their activity is not credited to the linked account.
     */
    private boolean isAuthenticated(Player player) {
        AuthMeApi authMe = AuthMeApi.getInstance();
        return authMe != null && authMe.isAuthenticated(player);
    }

    /**
     * Adds the time since the last tick to every player who is online and
     * authenticated. The elapsed time is measured, not assumed, so a slow
     * server neither over- nor under-counts.
     */
    private void tickPlayTime() {
        long now = System.currentTimeMillis();
        long seconds = (now - lastTickAt) / 1000L;
        lastTickAt = now;
        if (seconds <= 0) {
            return;
        }
        for (Player player : getServer().getOnlinePlayers()) {
            if (isAuthenticated(player) && !isStaffCharacter(player)) {
                addCapped(countersFor(player).playSeconds, seconds);
            }
        }
    }

    @EventHandler(priority = EventPriority.MONITOR)
    public void onBlockPlaced(BlockPlaceEvent event) {
        Player player = event.getPlayer();
        if (!isAuthenticated(player) || event.isCancelled()) {
            return;
        }
        lastActive.put(player.getUniqueId(),System.currentTimeMillis());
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
        if (!isAuthenticated(player) || event.isCancelled()) {
            return;
        }
        lastActive.put(player.getUniqueId(),System.currentTimeMillis());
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
        if (activeTeleportWarmups.containsKey(event.getPlayer().getUniqueId())) {
            cancelTeleportWarmup(event.getPlayer(), "Fast travel cancelled because you moved!");
        }
        double blocks = from.distance(to);
        if (blocks <= 0.0 || blocks > MAX_WALK_BLOCKS) {
            return;
        }
        Player player = event.getPlayer();
        if (!isAuthenticated(player)) {
            return;
        }
        // Centi-blocks: a walk of a fraction of a block must still count, and an
        // integer counter survives the flush retries without losing the fraction.
        lastActive.put(player.getUniqueId(),System.currentTimeMillis());
        addCapped(countersFor(player).distanceCm, Math.round(blocks * 100.0));
    }

    @EventHandler(priority = EventPriority.MONITOR)
    public void onEntityDeath(EntityDeathEvent event) {
        Player killer = event.getEntity().getKiller();
        if (killer != null && isAuthenticated(killer)) {
            addCapped(countersFor(killer).mobsKilled, 1);
            economyKill(event,killer);
        }
    }

    @EventHandler(priority = EventPriority.HIGHEST)
    public void onPlayerDeath(PlayerDeathEvent event) {
        Player player = event.getEntity();
        UUID deadUuid = player.getUniqueId();
        PvpCombatTag deadTag = pvpCombatTags.remove(deadUuid);
        hidePvpBossBar(player);
        if (deadTag != null) {
            clearOpponentPvpIfSoleTarget(deadTag.opponentUuid(), deadUuid,
                "§a⚔ Противник повержен — PvP режим снят!",
                "§a⚔ Opponent defeated — PvP combat ended!");
        }
        if (isAuthenticated(player)) {
            addCapped(countersFor(player).deaths, 1);
        }
        event.getDrops().removeIf(this::isProtectionCoreItem);

        if (player.getWorld().getName().equals("mine_world") || activeMineExpeditions.containsKey(player.getUniqueId())) {
            UUID u = player.getUniqueId();
            // Retain mineReturnLocations so onPlayerRespawn can return the player to where they were before the expedition
            activeMineExpeditions.remove(u);
            var bar = expeditionBossBars.remove(u);
            if (bar != null) {
                player.hideBossBar(bar);
            }
            event.getDrops().clear();
            event.setDroppedExp(0);
            player.getInventory().clear();
            player.sendMessage(tr(player,
                "§c[Шахта] Вы погибли в шахте! Все предметы утеряны.",
                "§c[Mine] You perished in the Mining Caverns! All items were lost."));
        }
    }

    @EventHandler(priority = EventPriority.HIGHEST)
    public void onPlayerRespawn(org.bukkit.event.player.PlayerRespawnEvent event) {
        Player player = event.getPlayer();
        UUID u = player.getUniqueId();
        Location returnLoc = mineReturnLocations.remove(u);
        if (returnLoc != null && returnLoc.getWorld() != null && !returnLoc.getWorld().getName().equals("mine_world")) {
            event.setRespawnLocation(returnLoc);
            final Location target = returnLoc.clone();
            getServer().getScheduler().runTask(this, () -> {
                if (player.isOnline()) {
                    player.teleport(target);
                    player.sendMessage(tr(player,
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
                World overworld = getServer().getWorlds().getFirst();
                event.setRespawnLocation(overworld.getSpawnLocation());
            }
        }
    }

    /** Damage the player lands on something: melee, projectile, mobs they punch. */
    @EventHandler(priority = EventPriority.MONITOR)
    public void onDamageDealt(EntityDamageByEntityEvent event) {
        if (!(event.getDamager() instanceof Player player) || !isAuthenticated(player)) {
            return;
        }
        if (event.isCancelled() || event.getFinalDamage() <= 0.0) {
            return;
        }
        lastCombatMillis.put(player.getUniqueId(), System.currentTimeMillis());
        addCapped(countersFor(player).damageDealt, centiHearts(event.getFinalDamage()));
    }

    /** Damage that lands on the player, whatever the cause. */
    @EventHandler(priority = EventPriority.MONITOR)
    public void onDamageTaken(EntityDamageEvent event) {
        if (!(event.getEntity() instanceof Player player) || !isAuthenticated(player)) {
            return;
        }
        if (event.isCancelled() || event.getFinalDamage() <= 0.0) {
            return;
        }
        lastCombatMillis.put(player.getUniqueId(), System.currentTimeMillis());
        if (activeTeleportWarmups.containsKey(player.getUniqueId())) {
            cancelTeleportWarmup(player, tr(player,
                "Телепортация отменена — вы получили урон!",
                "Fast travel cancelled because you took damage!"));
        }
        addCapped(countersFor(player).damageTaken, centiHearts(event.getFinalDamage()));
    }

    // --- PvP Combat Mode (30-second CombatLog & Anti-Escape) ----------------

    private static Player resolvePlayerAttacker(Entity damager) {
        if (damager instanceof Player p) {
            return p;
        }
        if (damager instanceof Projectile proj && proj.getShooter() instanceof Player p) {
            return p;
        }
        if (damager instanceof Tameable tame && tame.getOwner() instanceof Player p) {
            return p;
        }
        if (damager instanceof TNTPrimed tnt && tnt.getSource() instanceof Player p) {
            return p;
        }
        return null;
    }

    private PvpCombatTag activePvpTag(UUID uuid) {
        PvpCombatTag tag = pvpCombatTags.get(uuid);
        if (tag == null) return null;
        if (PvpCombatRules.remainingMillis(tag.expiresAtMs(), System.currentTimeMillis()) <= 0L) {
            pvpCombatTags.remove(uuid, tag);
            Player online = getServer().getPlayer(uuid);
            if (online != null) {
                hidePvpBossBar(online);
            } else {
                pvpBossBars.remove(uuid);
            }
            return null;
        }
        return tag;
    }

    private boolean isInPvpCombat(Player player) {
        return player != null && activePvpTag(player.getUniqueId()) != null;
    }

    private void hidePvpBossBar(Player player) {
        if (player == null) return;
        net.kyori.adventure.bossbar.BossBar bar = pvpBossBars.remove(player.getUniqueId());
        if (bar != null) {
            try {
                player.hideBossBar(bar);
            } catch (Exception ignored) {}
        }
    }

    private void clearOpponentPvpIfSoleTarget(UUID opponentUuid, UUID defeatedUuid, String ruMessage, String enMessage) {
        if (opponentUuid == null || defeatedUuid == null) return;
        PvpCombatTag oppTag = pvpCombatTags.get(opponentUuid);
        if (oppTag != null && oppTag.opponentUuid().equals(defeatedUuid)) {
            if (pvpCombatTags.remove(opponentUuid, oppTag)) {
                Player oppPlayer = getServer().getPlayer(opponentUuid);
                if (oppPlayer != null && oppPlayer.isOnline()) {
                    hidePvpBossBar(oppPlayer);
                    oppPlayer.sendActionBar(Component.text(tr(oppPlayer, ruMessage, enMessage)));
                    oppPlayer.playSound(oppPlayer.getLocation(), Sound.BLOCK_NOTE_BLOCK_CHIME, 0.7f, 1.35f);
                } else {
                    pvpBossBars.remove(opponentUuid);
                }
            }
        }
    }

    private void clearAllPvpCombatTags() {
        for (UUID uuid : new ArrayList<>(pvpBossBars.keySet())) {
            Player player = getServer().getPlayer(uuid);
            if (player != null) {
                hidePvpBossBar(player);
            } else {
                pvpBossBars.remove(uuid);
            }
        }
        pvpCombatTags.clear();
    }

    private void enterOrRefreshPvpCombat(Player player, Player opponent) {
        if (player == null || opponent == null || !player.isOnline()) return;
        if (player.getGameMode() == GameMode.CREATIVE || player.getGameMode() == GameMode.SPECTATOR) {
            return;
        }
        UUID uuid = player.getUniqueId();
        long now = System.currentTimeMillis();
        boolean freshEntry = activePvpTag(uuid) == null;
        long expiresAt = now + PvpCombatRules.DURATION_MS;
        pvpCombatTags.put(uuid, new PvpCombatTag(expiresAt, opponent.getUniqueId(), opponent.getName()));

        if (activeTeleportWarmups.containsKey(uuid)) {
            cancelTeleportWarmup(player, tr(player,
                "Телепортация отменена — вы вступили в PvP!",
                "Fast travel cancelled — you entered PvP combat!"));
        }
        if (player.isFlying()) {
            player.setFlying(false);
        }
        if (player.getAllowFlight()) {
            player.setAllowFlight(false);
        }
        if (player.isGliding()) {
            player.setGliding(false);
        }

        net.kyori.adventure.bossbar.BossBar bar = pvpBossBars.get(uuid);
        Component title = Component.text(tr(player,
            "⚔ PvP Режим • 30с • Противник: " + opponent.getName() + " (НЕ ВЫХОДИ!)",
            "⚔ PvP Combat • 30s • Opponent: " + opponent.getName() + " (DO NOT LOG OUT!)"));
        if (bar == null) {
            bar = net.kyori.adventure.bossbar.BossBar.bossBar(
                title,
                1.0f,
                net.kyori.adventure.bossbar.BossBar.Color.RED,
                net.kyori.adventure.bossbar.BossBar.Overlay.NOTCHED_10
            );
            pvpBossBars.put(uuid, bar);
            player.showBossBar(bar);
        } else {
            bar.name(title);
            bar.progress(1.0f);
        }

        if (freshEntry) {
            player.sendMessage(tr(player,
                "§c⚔ Вы вошли в PvP режим с §f" + opponent.getName()
                    + " §cна 30 секунд! Выход из игры приведёт к смерти и потере вещей.",
                "§c⚔ You entered PvP combat with §f" + opponent.getName()
                    + " §cfor 30 seconds! Logging out will kill you and drop your items."));
            player.playSound(player.getLocation(), Sound.BLOCK_NOTE_BLOCK_PLING, 0.9f, 0.7f);
        }
    }

    private void tickPvpCombat() {
        long now = System.currentTimeMillis();
        for (Map.Entry<UUID, PvpCombatTag> entry : new ArrayList<>(pvpCombatTags.entrySet())) {
            UUID uuid = entry.getKey();
            PvpCombatTag tag = entry.getValue();
            long rem = PvpCombatRules.remainingMillis(tag.expiresAtMs(), now);
            Player player = getServer().getPlayer(uuid);
            if (rem <= 0L) {
                if (pvpCombatTags.remove(uuid, tag)) {
                    if (player != null && player.isOnline()) {
                        hidePvpBossBar(player);
                        player.sendActionBar(Component.text(tr(player,
                            "§a✔ PvP режим окончен — можно безопасно выходить.",
                            "§a✔ PvP combat ended — you may safely log out.")));
                        player.playSound(player.getLocation(), Sound.BLOCK_NOTE_BLOCK_CHIME, 0.7f, 1.4f);
                    } else {
                        pvpBossBars.remove(uuid);
                    }
                }
                continue;
            }
            if (player == null || !player.isOnline()) {
                continue;
            }
            long secs = PvpCombatRules.remainingSecondsCeil(tag.expiresAtMs(), now);
            float progress = PvpCombatRules.progressFraction(tag.expiresAtMs(), now, PvpCombatRules.DURATION_MS);
            net.kyori.adventure.bossbar.BossBar bar = pvpBossBars.get(uuid);
            if (bar != null) {
                bar.name(Component.text(tr(player,
                    "⚔ PvP Режим • " + secs + "с • Противник: " + tag.opponentName() + " (НЕ ВЫХОДИ!)",
                    "⚔ PvP Combat • " + secs + "s • Opponent: " + tag.opponentName() + " (DO NOT LOG OUT!)")));
                bar.progress(progress);
            }
        }
    }

    @EventHandler(priority = EventPriority.MONITOR, ignoreCancelled = true)
    public void onPvpDamage(EntityDamageByEntityEvent event) {
        if (!(event.getEntity() instanceof Player victim) || !isAuthenticated(victim)) {
            return;
        }
        if (event.getFinalDamage() <= 0.0) {
            return;
        }
        Player attacker = resolvePlayerAttacker(event.getDamager());
        if (attacker == null || attacker.getUniqueId().equals(victim.getUniqueId()) || !isAuthenticated(attacker)) {
            return;
        }
        enterOrRefreshPvpCombat(victim, attacker);
        enterOrRefreshPvpCombat(attacker, victim);
    }

    @EventHandler(priority = EventPriority.LOW)
    public void onPvpPlayerQuit(PlayerQuitEvent event) {
        Player player = event.getPlayer();
        UUID uuid = player.getUniqueId();
        PvpCombatTag tag = pvpCombatTags.remove(uuid);
        hidePvpBossBar(player);
        if (tag == null || pluginShuttingDown) {
            return;
        }
        long rem = PvpCombatRules.remainingMillis(tag.expiresAtMs(), System.currentTimeMillis());
        if (rem <= 0L || player.isDead()) {
            return;
        }
        clearOpponentPvpIfSoleTarget(tag.opponentUuid(), uuid,
            "§a⚔ Противник вышел и погиб — PvP режим снят!",
            "§a⚔ Opponent logged out and died — PvP combat ended!");
        player.setHealth(0.0);
        for (Player recipient : getServer().getOnlinePlayers()) {
            recipient.sendMessage(Component.text(tr(recipient,
                "§c☠ §f" + player.getName() + " §cвышел из игры во время PvP с §f" + tag.opponentName() + " §cи погиб!",
                "§c☠ §f" + player.getName() + " §clogged out during PvP combat with §f" + tag.opponentName() + " §cand died!")));
        }
    }

    private volatile boolean trustedConsoleDispatch = false;
    private volatile long consoleUnlockedUntilMs = 0L;

    private void enforceOpAllowlist() {
        for (org.bukkit.OfflinePlayer op : getServer().getOperators()) {
            if (!ConsoleGuardRules.isAllowedOpName(op.getName())) {
                op.setOp(false);
            }
        }
    }

    @EventHandler(priority = EventPriority.HIGHEST, ignoreCancelled = true)
    public void onOpCommandGuard(PlayerCommandPreprocessEvent event) {
        Player player = event.getPlayer();
        if (ConsoleGuardRules.isOpGrantCommand(event.getMessage())
            && !ConsoleGuardRules.isAllowedOpName(player.getName())) {
            event.setCancelled(true);
            player.sendMessage(tr(player,
                "§cУ вас нет прав изменять статус оператора.",
                "§cYou are not permitted to modify operator status."));
            return;
        }
        if (isStaffCharacter(player) && !isStaffAdmin(player) && isGameModeCommand(event.getMessage())) {
            event.setCancelled(true);
            player.sendMessage(tr(player,
                "§c[Staff] Служебный персонаж модератора может находиться только в режиме Spectator.",
                "§c[Staff] Moderator staff characters are locked to Spectator mode."));
        }
    }

    @EventHandler(priority = EventPriority.HIGHEST)
    public void onServerCommand(org.bukkit.event.server.ServerCommandEvent event) {
        if (trustedConsoleDispatch) {
            return;
        }
        String raw = event.getCommand() != null ? event.getCommand().trim() : "";
        if (ConsoleGuardRules.isConsoleUnlockCommand(raw)) {
            event.setCancelled(true);
            consoleUnlockedUntilMs = System.currentTimeMillis() + 15 * 60_000L;
            event.getSender().sendMessage("Console unlocked for 15 minutes.");
            return;
        }
        if (ConsoleGuardRules.isOpGrantCommand(raw)) {
            event.setCancelled(true);
            event.getSender().sendMessage("Operator commands are disabled on this server.");
            return;
        }
        if (!raw.isEmpty()) {
            String sanitized = raw.length() > 500 ? raw.substring(0, 500) : raw;
            getLogger().info("[Console][SSH] " + sanitized);
            getServer().getScheduler().runTaskAsynchronously(this, () ->
                post(internalBase + "/admin/console/audit", "{\"command\":\"" + jsonEscape(sanitized) + "\"}", requestTimeout));
        }
    }

    @EventHandler(priority = EventPriority.HIGHEST, ignoreCancelled = true)
    public void onPvpCommand(PlayerCommandPreprocessEvent event) {
        Player player = event.getPlayer();
        PvpCombatTag tag = activePvpTag(player.getUniqueId());
        if (tag == null) return;
        if (PvpCombatRules.isBlockedCommand(event.getMessage())) {
            long secs = PvpCombatRules.remainingSecondsCeil(tag.expiresAtMs(), System.currentTimeMillis());
            event.setCancelled(true);
            player.sendActionBar(Component.text(tr(player,
                "§c⚔ Команда заблокирована в PvP (" + secs + "с)!",
                "§c⚔ Command blocked during PvP (" + secs + "s)!")));
            player.sendMessage(tr(player,
                "§c⚔ Нельзя использовать эту команду в PvP режиме! Осталось: §f" + secs + "с§c.",
                "§c⚔ You cannot use that command during PvP combat! Remaining: §f" + secs + "s§c."));
        }
    }

    @EventHandler(priority = EventPriority.HIGHEST, ignoreCancelled = true)
    public void onPvpToggleGlide(EntityToggleGlideEvent event) {
        if (!event.isGliding() || !(event.getEntity() instanceof Player player)) {
            return;
        }
        PvpCombatTag tag = activePvpTag(player.getUniqueId());
        if (tag != null) {
            long secs = PvpCombatRules.remainingSecondsCeil(tag.expiresAtMs(), System.currentTimeMillis());
            event.setCancelled(true);
            player.sendActionBar(Component.text(tr(player,
                "§c⚔ Элитры отключены в PvP режиме (" + secs + "с)!",
                "§c⚔ Elytra gliding is disabled during PvP (" + secs + "s)!")));
        }
    }

    @EventHandler(priority = EventPriority.HIGHEST, ignoreCancelled = true)
    public void onPvpPortal(PlayerPortalEvent event) {
        Player player = event.getPlayer();
        PvpCombatTag tag = activePvpTag(player.getUniqueId());
        if (tag != null) {
            long secs = PvpCombatRules.remainingSecondsCeil(tag.expiresAtMs(), System.currentTimeMillis());
            event.setCancelled(true);
            player.sendActionBar(Component.text(tr(player,
                "§c⚔ Порталы недоступны в PvP режиме (" + secs + "с)!",
                "§c⚔ Portals are disabled during PvP (" + secs + "s)!")));
        }
    }

    @EventHandler(priority = EventPriority.HIGHEST, ignoreCancelled = true)
    public void onPvpInventoryOpen(InventoryOpenEvent event) {
        if (event.getInventory().getType() != InventoryType.ENDER_CHEST) {
            return;
        }
        if (!(event.getPlayer() instanceof Player player)) {
            return;
        }
        PvpCombatTag tag = activePvpTag(player.getUniqueId());
        if (tag != null) {
            long secs = PvpCombatRules.remainingSecondsCeil(tag.expiresAtMs(), System.currentTimeMillis());
            event.setCancelled(true);
            player.sendActionBar(Component.text(tr(player,
                "§c⚔ Эндер-сундук недоступен в PvP режиме (" + secs + "с)!",
                "§c⚔ Ender Chest is disabled during PvP (" + secs + "s)!")));
        }
    }

    @EventHandler(priority = EventPriority.MONITOR, ignoreCancelled = true)
    public void onPvpEnderPearl(ProjectileLaunchEvent event) {
        if (!(event.getEntity() instanceof EnderPearl) || !(event.getEntity().getShooter() instanceof Player shooter)) {
            return;
        }
        if (!isInPvpCombat(shooter)) {
            return;
        }
        getServer().getScheduler().runTask(this, () -> {
            if (shooter.isOnline() && isInPvpCombat(shooter)) {
                shooter.setCooldown(Material.ENDER_PEARL, PvpCombatRules.ENDER_PEARL_COOLDOWN_TICKS);
            }
        });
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
        if (player == null || !isAuthenticated(player)) {
            return;
        }
        ItemStack result = event.getRecipe().getResult();
        if (result != null) {
            addCapped(countersFor(player).itemsCrafted, result.getAmount());
        }
    }

    @EventHandler(priority = EventPriority.MONITOR)
    public void onPickup(EntityPickupItemEvent event) {
        if (!(event.getEntity() instanceof Player player) || !isAuthenticated(player)) {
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
        if (isAuthenticated(player)) {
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
        if (isAuthenticated(player) && event.getEntity() instanceof Sheep) {
            addCapped(countersFor(player).sheepSheared, 1);
        }
    }

    @EventHandler(priority = EventPriority.MONITOR, ignoreCancelled = true)
    public void onFarmingInteract(PlayerInteractEvent event) {
        if (event.getAction() != org.bukkit.event.block.Action.RIGHT_CLICK_BLOCK) return;
        Block clicked = event.getClickedBlock();
        if (clicked == null) return;
        Player player = event.getPlayer();
        if (!isAuthenticated(player)) return;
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
        if (isAuthenticated(player) && event.getItem().getType().isEdible()) {
            addCapped(countersFor(player).foodEaten, 1);
        }
    }

    @EventHandler(priority = EventPriority.MONITOR)
    public void onFurnaceExtract(FurnaceExtractEvent event) {
        Player player = event.getPlayer();
        if (isAuthenticated(player) && event.getItemAmount() > 0) {
            addCapped(countersFor(player).itemsSmelted, event.getItemAmount());
        }
    }

    @EventHandler(priority = EventPriority.MONITOR, ignoreCancelled = true)
    public void onPlayerStatIncrement(PlayerStatisticIncrementEvent event) {
        Player player = event.getPlayer();
        if (!isAuthenticated(player)) return;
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
        if (isAuthenticated(player)) {
            addCapped(countersFor(player).itemsEnchanted, 1);
        }
    }

    @EventHandler(priority = EventPriority.MONITOR)
    public void onToolBreak(PlayerItemBreakEvent event) {
        Player player = event.getPlayer();
        if (isAuthenticated(player)) {
            addCapped(countersFor(player).toolsBroken, 1);
        }
    }

    @EventHandler(priority = EventPriority.MONITOR)
    public void onBreed(EntityBreedEvent event) {
        if (!(event.getBreeder() instanceof Player player) || !isAuthenticated(player)) {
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
        if (isAuthenticated(player)) {
            sleeping.add(player.getUniqueId());
        }
    }

    @EventHandler(priority = EventPriority.MONITOR)
    public void onBedLeave(PlayerBedLeaveEvent event) {
        Player player = event.getPlayer();
        if (isAuthenticated(player) && sleeping.remove(player.getUniqueId())) {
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
        if (isAuthenticated(player)) {
            addCapped(countersFor(player).advancements, 1);
        }
    }

    @EventHandler(priority = EventPriority.MONITOR)
    public void onPlayerQuit(PlayerQuitEvent event) {
        Player player = event.getPlayer();
        UUID uuid = player.getUniqueId();
        if (isStaffCharacter(player)) {
            event.quitMessage(null);
            clearStaffAttachment(uuid);
            vanishedStaff.remove(uuid);
            return;
        }
        repairQuotes.remove(uuid);
        contracts.remove(uuid);
        autoQuestInFlight.remove(uuid);
        org.bukkit.scheduler.BukkitTask warmup = activeTeleportWarmups.remove(uuid);
        if (warmup != null) {
            warmup.cancel();
        }
        // A quit is a good moment to hand in the pending activity, so "last active"
        // in the panel tracks the disconnect. The panel may be unreachable; the
        // periodic flush still owns the data.
        getServer().getScheduler().runTaskAsynchronously(this, () -> flush(uuid, requestTimeout));
    }

    private Counters countersFor(Player player) {
        names.put(player.getUniqueId(), player.getName());
        return totals.computeIfAbsent(player.getUniqueId(), id -> new Counters());
    }

    /** Adds to a counter, saturating at the panel's unsigned 32-bit ceiling. */
    private static void addCapped(AtomicLong counter, long delta) {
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
    private boolean flush(UUID only, Duration timeout) {
        if (statsUrl.isBlank()) return false;
        synchronized (flushLock) {
            // On restart this body is recovered from disk, with no in-memory
            // counters to mark. Retries always reuse the exact body and ID.
            if (pendingBody != null && !sendPending(timeout)) return false;
            List<Delta> batch = pendingDeltas(only);
            for (int start = 0; start < batch.size(); start += 1000) {
                pendingBatch = new ArrayList<>(batch.subList(start, Math.min(start + 1000, batch.size())));
                String body = reportBody(pendingBatch);
                try {
                    Path temporary = outbox.resolveSibling("pending-report.tmp");
                    Files.writeString(temporary, body);
                    Files.move(temporary, outbox, StandardCopyOption.ATOMIC_MOVE, StandardCopyOption.REPLACE_EXISTING);
                    pendingBody = body;
                } catch (IOException error) {
                    getLogger().warning("Cannot save coin report; activity remains pending: " + error);
                    pendingBatch = List.of();
                    return false;
                }
                if (!sendPending(timeout)) return false;
            }
            return true;
        }
    }

    private boolean sendPending(Duration timeout) {
        HttpResponse<String> response = post(statsUrl, pendingBody, timeout);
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
            getLogger().warning(
                "Dropping a statistics report the panel rejected (" + code + ")"
                    + (pendingBatch.isEmpty()
                        ? ": recovered from disk, nothing to re-count."
                        : ": " + pendingBatch.size() + " player(s) of activity lost."));
            markReported(pendingBatch);
            pendingBatch = List.of();
            pendingBody = null;
            try {
                Files.deleteIfExists(outbox);
            } catch (IOException error) {
                getLogger().warning("Cannot clear rejected statistics report: " + error);
            }
            return true;
        }
        try {
            Files.deleteIfExists(outbox);
        } catch (IOException error) {
            getLogger().warning("Cannot clear accepted statistics report; will safely retry: " + error);
            return false;
        }
        markReported(pendingBatch);
        pendingBatch = List.of();
        pendingBody = null;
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
            String username = names.get(entry.getKey());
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
            body.append("{\"uuid\":\"").append(jsonEscape(delta.uuid().toString()))
                .append("\",\"username\":\"").append(jsonEscape(delta.username()))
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
    private static final class Counters {
        private final AtomicLong playSeconds = new AtomicLong();
        private final AtomicLong blocksPlaced = new AtomicLong();
        private final AtomicLong blocksBroken = new AtomicLong();
        private final AtomicLong mobsKilled = new AtomicLong();
        private final AtomicLong deaths = new AtomicLong();
        private final AtomicLong distanceCm = new AtomicLong();
        private final AtomicLong itemsCrafted = new AtomicLong();
        private final AtomicLong fishCaught = new AtomicLong();
        private final AtomicLong damageDealt = new AtomicLong();
        private final AtomicLong damageTaken = new AtomicLong();
        private final AtomicLong logins = new AtomicLong();
        private final AtomicLong itemsPickedUp = new AtomicLong();
        private final AtomicLong itemsEnchanted = new AtomicLong();
        private final AtomicLong toolsBroken = new AtomicLong();
        private final AtomicLong animalsBred = new AtomicLong();
        private final AtomicLong timesSlept = new AtomicLong();
        private final AtomicLong advancements = new AtomicLong();
        private final AtomicLong oresMined = new AtomicLong();
        private final AtomicLong logsChopped = new AtomicLong();
        private final AtomicLong foragedItems = new AtomicLong();
        private final AtomicLong cropsHarvested = new AtomicLong();
        private final AtomicLong cropsPlanted = new AtomicLong();
        private final AtomicLong sheepSheared = new AtomicLong();
        private final AtomicLong honeyCollected = new AtomicLong();
        private final AtomicLong composterUsed = new AtomicLong();
        private final AtomicLong fishingTreasures = new AtomicLong();
        private final AtomicLong fishingJunk = new AtomicLong();
        private final AtomicLong jumps = new AtomicLong();
        private final AtomicLong foodEaten = new AtomicLong();
        private final AtomicLong itemsSmelted = new AtomicLong();
        private final AtomicLong villagerTrades = new AtomicLong();
        private final AtomicLong raidsWon = new AtomicLong();
    }

    /**
     * The growth for one player since the last accepted report. The username is
     * filled in before the batch is sent, because a player measured before they
     * are named must wait for the name rather than ship a report the panel would
     * reject; the accessors the flush uses do not require the name yet.
     */
    private record Delta(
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

    // --- Measuring and reporting inventories ---------------------------------

    /**
     * Samples the live inventories of authenticated players on the server
     * thread (Bukkit inventories may only be read there) and queues anything
     * new for the asynchronous sender.
     *
     * <p>A snapshot is current state, not a delta: the panel keeps only the
     * newest one. A changed inventory is queued at once, and the same snapshot
     * is re-sent once a while even without changes, so the panel's "last seen"
     * stays honest and a lost send repairs itself.
     */
    private void snapshotInventories() {
        long now = System.currentTimeMillis();
        for (Player player : getServer().getOnlinePlayers()) {
            if (!isAuthenticated(player) || isStaffCharacter(player)) {
                continue;
            }
            UUID uuid = player.getUniqueId();
            try {
                String snapshot = inventorySnapshot(player);
                Long acceptedAt = inventoryAcceptedAt.get(uuid);
                boolean changed = !snapshot.equals(inventoryAccepted.get(uuid));
                boolean stale = acceptedAt == null || now - acceptedAt >= inventoryReportSeconds * 1000L;
                if (changed || stale) {
                    inventoryPending.put(uuid, snapshot);
                }
                queueIconKeys(player.getInventory());
                for (ItemStack ecItem : player.getEnderChest().getContents()) {
                    queueIconKey(ecItem);
                }
            } catch (Exception error) {
                getLogger().warning("Could not read an inventory snapshot: " + error.getClass().getSimpleName());
            }
        }
    }

    /** Reads the 41-slot player layout + 27-slot ender chest. */
    private String inventorySnapshot(Player player) {
        PlayerInventory inventory = player.getInventory();
        StringBuilder body = new StringBuilder("{\"uuid\":\"").append(player.getUniqueId())
            .append("\",\"username\":\"").append(jsonEscape(player.getName()))
            .append("\",\"slots\":[");
        int index = 0;
        for (ItemStack item : inventory.getStorageContents()) {
            if (index++ > 0) body.append(',');
            body.append(slotJson(item));
        }
        for (ItemStack item : inventory.getArmorContents()) {
            if (index++ > 0) body.append(',');
            body.append(slotJson(item));
        }
        if (index++ > 0) body.append(',');
        body.append(slotJson(inventory.getItemInOffHand()));
        body.append("],\"ender_chest\":[");
        ItemStack[] ec = player.getEnderChest().getContents();
        for (int i = 0; i < 27; i++) {
            if (i > 0) body.append(',');
            body.append(slotJson(i < ec.length ? ec[i] : null));
        }
        body.append("]}");
        return body.toString();
    }

    private Path playerDataFile(UUID uuid) {
        return getServer().getLevelDirectory().resolve("players/data").resolve(uuid + ".dat");
    }

    private void inspectCommand(Player viewer, String[] args) {
        if (!viewer.hasPermission("linkbridge.inspect")) {
            viewer.sendMessage(tr(viewer,
                "§c[Инспекция] У вас нет прав для просмотра чужого инвентаря.",
                "§c[Inspect] You do not have permission to inspect players."));
            return;
        }
        if (args.length < 1 || args.length > 2) {
            viewer.sendMessage(tr(viewer,
                "§e[Инспекция] Использование: §f/inspect <игрок> [inv|ec]",
                "§e[Inspect] Usage: §f/inspect <player> [inv|ec]"));
            return;
        }
        String targetArg = args[0].trim();
        if (targetArg.isEmpty() || targetArg.length() > 64) {
            viewer.sendMessage(tr(viewer,
                "§c[Инспекция] Укажите корректный ник или UUID игрока.",
                "§c[Inspect] Specify a valid player name or UUID."));
            return;
        }
        String mode = "inv";
        if (args.length == 2) {
            String rawMode = args[1].trim().toLowerCase(Locale.ROOT);
            if (rawMode.equals("ec") || rawMode.equals("ender") || rawMode.equals("enderchest")) {
                mode = "ec";
            } else if (rawMode.equals("inv") || rawMode.equals("inventory")) {
                mode = "inv";
            } else {
                viewer.sendMessage(tr(viewer,
                    "§e[Инспекция] Использование: §f/inspect <игрок> [inv|ec]",
                    "§e[Inspect] Usage: §f/inspect <player> [inv|ec]"));
                return;
            }
        }

        Player online = getServer().getPlayerExact(targetArg);
        if (online == null) {
            String bare = targetArg.startsWith(".") ? targetArg.substring(1) : targetArg;
            for (Player p : getServer().getOnlinePlayers()) {
                String pName = p.getName();
                if (pName.equalsIgnoreCase(targetArg) || (pName.startsWith(".") && pName.substring(1).equalsIgnoreCase(bare))) {
                    online = p;
                    break;
                }
            }
        }
        if (online != null && online.isOnline()) {
            openInspectByUuid(viewer, online.getUniqueId(), online.getName(), mode);
            return;
        }

        String finalMode = mode;
        viewer.sendMessage(tr(viewer,
            "§7[Инспекция] Ищем сохранённые данные игрока " + targetArg + "...",
            "§7[Inspect] Looking up saved data for " + targetArg + "..."));
        getServer().getScheduler().runTaskAsynchronously(this, () -> {
            UUID foundUuid = null;
            String foundName = targetArg;
            try {
                foundUuid = UUID.fromString(targetArg);
            } catch (IllegalArgumentException ignored) {
                var cached = getServer().getOfflinePlayerIfCached(targetArg);
                if (cached == null && !targetArg.startsWith(".")) {
                    cached = getServer().getOfflinePlayerIfCached("." + targetArg);
                }
                if (cached == null) {
                    cached = getServer().getOfflinePlayer(targetArg);
                }
                if (cached != null) {
                    foundUuid = cached.getUniqueId();
                    if (cached.getName() != null && !cached.getName().isBlank()) {
                        foundName = cached.getName();
                    }
                }
            }
            if (foundUuid == null || !Files.exists(playerDataFile(foundUuid))) {
                getServer().getScheduler().runTask(this, () -> {
                    if (viewer.isOnline()) {
                        viewer.sendMessage(tr(viewer,
                            "§c[Инспекция] Сохранённые данные игрока «" + targetArg + "» не найдены.",
                            "§c[Inspect] No saved player data found for \"" + targetArg + "\"."));
                    }
                });
                return;
            }
            UUID resolvedUuid = foundUuid;
            String resolvedName = foundName;
            getServer().getScheduler().runTask(this, () -> {
                if (viewer.isOnline()) {
                    openInspectByUuid(viewer, resolvedUuid, resolvedName, finalMode);
                }
            });
        });
    }

    private void openInspectByUuid(Player viewer, UUID targetUuid, String targetName, String mode) {
        if (!viewer.isOnline()) return;
        Player online = getServer().getPlayer(targetUuid);
        boolean en = isEnglish(getPlayerLang(viewer));
        if (online != null && online.isOnline()) {
            String displayTarget = online.getName();
            String title = en
                ? ("ec".equals(mode) ? "Ender Chest: " + displayTarget : "Inventory: " + displayTarget)
                : ("ec".equals(mode) ? "Эндер-сундук: " + displayTarget : "Инвентарь: " + displayTarget);
            InspectGuiHolder holder = new InspectGuiHolder(targetUuid, displayTarget, mode, false);
            Inventory gui = getServer().createInventory(holder, "ec".equals(mode) ? 36 : 54, Component.text(title));
            holder.setInventory(gui);
            populateInspectGuiFromOnline(viewer, gui, online, mode);
            viewer.openInventory(gui);
            return;
        }

        getServer().getScheduler().runTaskAsynchronously(this, () -> {
            Path file = playerDataFile(targetUuid);
            if (!Files.exists(file)) {
                getServer().getScheduler().runTask(this, () -> {
                    if (viewer.isOnline()) {
                        viewer.sendMessage(tr(viewer,
                            "§c[Инспекция] Файл данных игрока не найден на диске.",
                            "§c[Inspect] Player data file not found on disk."));
                    }
                });
                return;
            }
            try {
                InventoryNbt nbt = InventoryNbt.read(Files.readAllBytes(file));
                Map<Integer, Map<String, InventoryNbt.Tag>> rawMap = "ec".equals(mode) ? nbt.enderSlots() : nbt.slots();
                List<Map.Entry<Integer, byte[]>> serialized = new ArrayList<>();
                for (Map.Entry<Integer, Map<String, InventoryNbt.Tag>> entry : rawMap.entrySet()) {
                    try {
                        serialized.add(Map.entry(entry.getKey(), nbt.itemBytes(entry.getValue())));
                    } catch (Exception ignored) {}
                }
                getServer().getScheduler().runTask(this, () -> {
                    if (!viewer.isOnline()) return;
                    boolean enNow = isEnglish(getPlayerLang(viewer));
                    String title = enNow
                        ? ("ec".equals(mode) ? "Ender Chest (Offline): " + targetName : "Inventory (Offline): " + targetName)
                        : ("ec".equals(mode) ? "Эндер-сундук (Офлайн): " + targetName : "Инвентарь (Офлайн): " + targetName);
                    InspectGuiHolder holder = new InspectGuiHolder(targetUuid, targetName, mode, true);
                    Inventory gui = getServer().createInventory(holder, "ec".equals(mode) ? 36 : 54, Component.text(title));
                    holder.setInventory(gui);
                    ItemStack[] decoded = new ItemStack["ec".equals(mode) ? 27 : 41];
                    for (Map.Entry<Integer, byte[]> e : serialized) {
                        int idx = e.getKey();
                        if (idx >= 0 && idx < decoded.length) {
                            try {
                                decoded[idx] = ItemStack.deserializeBytes(e.getValue());
                            } catch (Exception ignored) {}
                        }
                    }
                    populateInspectGuiArrays(viewer, gui, decoded, targetName, mode, true);
                    viewer.openInventory(gui);
                });
            } catch (Exception err) {
                getServer().getScheduler().runTask(this, () -> {
                    if (viewer.isOnline()) {
                        viewer.sendMessage(tr(viewer,
                            "§c[Инспекция] Не удалось прочитать сохранённый инвентарь игрока.",
                            "§c[Inspect] Failed to read saved player inventory."));
                    }
                });
            }
        });
    }

    private void refreshInspectGuis() {
        for (Player viewer : getServer().getOnlinePlayers()) {
            InventoryHolder topHolder = viewer.getOpenInventory().getTopInventory().getHolder();
            if (!(topHolder instanceof InspectGuiHolder holder)) continue;
            Player target = getServer().getPlayer(holder.targetUuid);
            if (target != null && target.isOnline()) {
                holder.offline = false;
                populateInspectGuiFromOnline(viewer, holder.getInventory(), target, holder.mode);
            } else if (!holder.offline) {
                holder.offline = true;
                ItemStack info = buildInspectInfoItem(viewer, holder.targetName, holder.mode, true);
                holder.getInventory().setItem("ec".equals(holder.mode) ? 27 : 45, info);
            }
        }
    }

    private void populateInspectGuiFromOnline(Player viewer, Inventory gui, Player target, String mode) {
        if ("ec".equals(mode)) {
            ItemStack[] ec = target.getEnderChest().getContents();
            ItemStack[] arr = new ItemStack[27];
            for (int i = 0; i < 27 && i < ec.length; i++) {
                if (ec[i] != null && !ec[i].getType().isAir()) arr[i] = ec[i].clone();
            }
            populateInspectGuiArrays(viewer, gui, arr, target.getName(), "ec", false);
        } else {
            PlayerInventory pinv = target.getInventory();
            ItemStack[] arr = new ItemStack[41];
            ItemStack[] storage = pinv.getStorageContents();
            for (int i = 0; i < 36 && i < storage.length; i++) {
                if (storage[i] != null && !storage[i].getType().isAir()) arr[i] = storage[i].clone();
            }
            ItemStack[] armor = pinv.getArmorContents();
            for (int i = 0; i < 4 && i < armor.length; i++) {
                if (armor[i] != null && !armor[i].getType().isAir()) arr[36 + i] = armor[i].clone();
            }
            ItemStack offhand = pinv.getItemInOffHand();
            if (!offhand.getType().isAir()) arr[40] = offhand.clone();
            populateInspectGuiArrays(viewer, gui, arr, target.getName(), "inv", false);
        }
    }

    private void populateInspectGuiArrays(Player viewer, Inventory gui, ItemStack[] data, String targetName, String mode, boolean offline) {
        boolean en = isEnglish(getPlayerLang(viewer));
        ItemStack filler = new ItemStack(Material.GRAY_STAINED_GLASS_PANE);
        ItemMeta fm = filler.getItemMeta();
        if (fm != null) {
            fm.displayName(Component.text(" "));
            filler.setItemMeta(fm);
        }

        if ("ec".equals(mode)) {
            for (int i = 0; i < 27; i++) {
                ItemStack it = i < data.length ? data[i] : null;
                gui.setItem(i, (it != null && !it.getType().isAir()) ? it.clone() : null);
            }
            for (int i = 27; i < 36; i++) {
                gui.setItem(i, filler.clone());
            }
            gui.setItem(27, buildInspectInfoItem(viewer, targetName, "ec", offline));
            ItemStack toInv = new ItemStack(Material.CHEST);
            ItemMeta im = toInv.getItemMeta();
            if (im != null) {
                im.displayName(Component.text(en ? "§b§lSwitch to Inventory" : "§b§lОткрыть инвентарь"));
                im.lore(List.of(Component.text(en ? "§7Click to view main inventory, armor & hotbar" : "§7Нажмите, чтобы посмотреть инвентарь и броню")));
                toInv.setItemMeta(im);
            }
            gui.setItem(31, toInv);
        } else {
            // Slots 0-26: main storage (Bukkit slots 9-35)
            for (int i = 0; i < 27; i++) {
                int src = i + 9;
                ItemStack it = src < data.length ? data[src] : null;
                gui.setItem(i, (it != null && !it.getType().isAir()) ? it.clone() : null);
            }
            // Slots 27-35: hotbar (Bukkit slots 0-8)
            for (int i = 0; i < 9; i++) {
                ItemStack it = i < data.length ? data[i] : null;
                gui.setItem(27 + i, (it != null && !it.getType().isAir()) ? it.clone() : null);
            }
            // Slots 36-39: helmet, chestplate, leggings, boots (Bukkit 39, 38, 37, 36)
            gui.setItem(36, (data.length > 39 && data[39] != null && !data[39].getType().isAir()) ? data[39].clone() : null);
            gui.setItem(37, (data.length > 38 && data[38] != null && !data[38].getType().isAir()) ? data[38].clone() : null);
            gui.setItem(38, (data.length > 37 && data[37] != null && !data[37].getType().isAir()) ? data[37].clone() : null);
            gui.setItem(39, (data.length > 36 && data[36] != null && !data[36].getType().isAir()) ? data[36].clone() : null);
            // Slot 40: offhand (Bukkit 40)
            gui.setItem(40, (data.length > 40 && data[40] != null && !data[40].getType().isAir()) ? data[40].clone() : null);
            for (int i = 41; i < 54; i++) {
                gui.setItem(i, filler.clone());
            }
            gui.setItem(45, buildInspectInfoItem(viewer, targetName, "inv", offline));
            ItemStack toEc = new ItemStack(Material.ENDER_CHEST);
            ItemMeta ecm = toEc.getItemMeta();
            if (ecm != null) {
                ecm.displayName(Component.text(en ? "§d§lSwitch to Ender Chest" : "§d§lОткрыть эндер-сундук"));
                ecm.lore(List.of(Component.text(en ? "§7Click to view player's ender chest" : "§7Нажмите, чтобы посмотреть эндер-сундук игрока")));
                toEc.setItemMeta(ecm);
            }
            gui.setItem(49, toEc);
        }
    }

    private ItemStack buildInspectInfoItem(Player viewer, String targetName, String mode, boolean offline) {
        boolean en = isEnglish(getPlayerLang(viewer));
        ItemStack info = new ItemStack(Material.PAPER);
        ItemMeta pm = info.getItemMeta();
        if (pm != null) {
            pm.displayName(Component.text(en ? "§e§lRead-Only Inspection" : "§e§lПросмотр (только чтение)"));
            pm.lore(en ? List.of(
                Component.text("§7Player: §f" + targetName),
                Component.text("§7Mode: §b" + ("ec".equals(mode) ? "Ender Chest" : "Inventory")),
                Component.text("§7Status: " + (offline ? "§cOffline (saved playerdata)" : "§aOnline (live)")),
                Component.text("§8Items cannot be taken or modified.")
            ) : List.of(
                Component.text("§7Игрок: §f" + targetName),
                Component.text("§7Раздел: §b" + ("ec".equals(mode) ? "Эндер-сундук" : "Инвентарь")),
                Component.text("§7Статус: " + (offline ? "§cОфлайн (сохранённые данные)" : "§aОнлайн (в реальном времени)")),
                Component.text("§8Предметы нельзя забрать или изменить.")
            ));
            info.setItemMeta(pm);
        }
        return info;
    }

    private String slotJson(ItemStack item) {
        return slotJson(item, 0, null);
    }

    @SuppressWarnings("UnstableApiUsage")
    private String slotJson(ItemStack item, int depth, Integer containerSlot) {
        if (item == null || item.getType() == Material.AIR) {
            return "null";
        }
        StringBuilder slot = new StringBuilder("{");
        if (containerSlot != null) {
            slot.append("\"slot\":").append(containerSlot).append(',');
        }
        if (depth == 0) {
            String fingerprint;
            try { fingerprint = InventoryNbt.fingerprint(item.serializeAsBytes()); }
            catch (Exception error) { throw new IllegalStateException("Cannot fingerprint inventory item", error); }
            slot.append("\"fingerprint\":\"").append(fingerprint).append("\",");
        } else {
            slot.append("\"fingerprint\":null,");
        }
        String itemKey = item.getType().key().asString();
        slot.append("\"key\":\"").append(jsonEscape(itemKey))
            .append("\",\"amount\":").append(item.getAmount());
        ItemMeta meta = item.getItemMeta();
        if (meta instanceof Damageable damageable && item.getType().getMaxDurability() > 0) {
            int max = damageable.hasMaxDamage() ? damageable.getMaxDamage() : item.getType().getMaxDurability();
            int damage = Math.min(Math.max(0, damageable.getDamage()), max);
            slot.append(",\"damage\":").append(damage)
                .append(",\"max_damage\":").append(max);
        } else {
            slot.append(",\"damage\":null,\"max_damage\":null");
        }
        String display = null;
        try {
            var displayComponent = meta != null && meta.hasDisplayName()
                ? meta.displayName()
                : null;
            if (displayComponent != null) {
                display = net.kyori.adventure.text.serializer.plain.PlainTextComponentSerializer.plainText().serialize(displayComponent);
            }
        } catch (Exception error) {
            display = null;
        }
        if (display != null) {
            display = display.trim();
            if (display.isEmpty()) {
                display = null;
            } else if (display.length() > 128) {
                display = display.substring(0, 128);
            }
        }
        slot.append(",\"display_name\":").append(display == null ? "null" : "\"" + jsonEscape(display) + "\"");
        int verifiedFuelTier = getFuelCrystalTier(item);
        slot.append(",\"fuel_tier\":").append(verifiedFuelTier);

        Map<String, Integer> enchants = new LinkedHashMap<>();
        for (Map.Entry<Enchantment, Integer> entry : item.getEnchantments().entrySet()) {
            NamespacedKey key = entry.getKey().getKey();
            if (key != null && entry.getValue() != null && entry.getValue() > 0) {
                enchants.put(key.asString(), entry.getValue());
            }
        }
        if (meta instanceof EnchantmentStorageMeta storageMeta) {
            for (Map.Entry<Enchantment, Integer> entry : storageMeta.getStoredEnchants().entrySet()) {
                NamespacedKey key = entry.getKey().getKey();
                if (key != null && entry.getValue() != null && entry.getValue() > 0) {
                    enchants.putIfAbsent(key.asString(), entry.getValue());
                }
            }
        }
        slot.append(",\"enchantments\":{");
        int enchantIndex = 0;
        for (Map.Entry<String, Integer> entry : enchants.entrySet()) {
            if (enchantIndex++ > 0) slot.append(',');
            slot.append('"').append(jsonEscape(entry.getKey())).append("\":").append(entry.getValue());
        }
        slot.append('}');

        if (depth < 2) {
            if (meta instanceof BlockStateMeta blockStateMeta && itemKey.endsWith("shulker_box")) {
                slot.append(",\"contents\":[");
                try {
                    if (blockStateMeta.hasBlockState() && blockStateMeta.getBlockState() instanceof ShulkerBox shulker) {
                        ItemStack[] boxContents = shulker.getInventory().getContents();
                        int written = 0;
                        int limit = Math.min(27, boxContents.length);
                        for (int i = 0; i < limit; i++) {
                            ItemStack child = boxContents[i];
                            if (child == null || child.getType() == Material.AIR) {
                                continue;
                            }
                            if (written++ > 0) slot.append(',');
                            slot.append(slotJson(child, depth + 1, i));
                        }
                    }
                } catch (Exception ignored) {}
                slot.append(']');
            } else if (meta instanceof BundleMeta bundleMeta) {
                slot.append(",\"contents\":[");
                try {
                    int written = 0;
                    for (ItemStack child : bundleMeta.getItems()) {
                        if (child == null || child.getType() == Material.AIR) {
                            continue;
                        }
                        if (written >= 64) {
                            break;
                        }
                        if (written++ > 0) slot.append(',');
                        slot.append(slotJson(child, depth + 1, null));
                    }
                } catch (Exception ignored) {}
                slot.append(']');
            }
        }

        slot.append('}');
        return slot.toString();
    }

    /** Every item key whose texture the panel has not accepted yet. */
    private void queueIconKeys(PlayerInventory inventory) {
        for (ItemStack item : inventory.getStorageContents()) {
            queueIconKey(item);
        }
        for (ItemStack item : inventory.getArmorContents()) {
            queueIconKey(item);
        }
        queueIconKey(inventory.getItemInOffHand());
    }

    private void queueIconKey(ItemStack item) {
        queueIconKey(item, 0);
    }

    @SuppressWarnings("UnstableApiUsage")
    private void queueIconKey(ItemStack item, int depth) {
        if (item == null || item.getType() == Material.AIR) {
            return;
        }
        String key = item.getType().key().asString();
        if (!iconsAccepted.contains(key)) {
            iconsQueued.add(key);
        }
        if (depth >= 2) {
            return;
        }
        ItemMeta meta = item.getItemMeta();
        if (meta instanceof BlockStateMeta blockStateMeta && key.endsWith("shulker_box")) {
            try {
                if (blockStateMeta.hasBlockState() && blockStateMeta.getBlockState() instanceof ShulkerBox shulker) {
                    for (ItemStack child : shulker.getInventory().getContents()) {
                        queueIconKey(child, depth + 1);
                    }
                }
            } catch (Exception ignored) {}
        } else if (meta instanceof BundleMeta bundleMeta) {
            try {
                for (ItemStack child : bundleMeta.getItems()) {
                    queueIconKey(child, depth + 1);
                }
            } catch (Exception ignored) {}
        }
    }

    /**
     * Sends queued item textures and inventory snapshots. Runs off-thread and
     * never overlaps itself, because the scheduler re-arms it after it
     * returns. One pass handles a bounded number of each, so a busy server or
     * a slow panel keeps the pass short instead of starving the main loop.
     */
    private void flushInventories() {
        if (!inventoryFlushRunning.compareAndSet(false, true)) return;
        try {
            syncInventoryDeletions();
            syncFuelDeliveries();
            syncMarketplace();
            loadAllPlacedPrivateBlocks();
            sendInventories();
        } finally { inventoryFlushRunning.set(false); }
    }

    private void syncFuelDeliveries() {
        if (internalBase == null || internalBase.isBlank() || serviceToken == null || serviceToken.isBlank()) return;
        try {
            List<String> onlineUuids = getServer().getScheduler().callSyncMethod(this, () -> {
                List<String> list = new ArrayList<>();
                for (Player p : getServer().getOnlinePlayers()) {
                    if (p.isOnline() && isAuthenticated(p)) {
                        list.add(p.getUniqueId().toString());
                    }
                }
                return list;
            }).get();
            if (onlineUuids.isEmpty()) return;

            var reqBody = new com.google.gson.JsonObject();
            var uuidArr = new com.google.gson.JsonArray();
            for (String u : onlineUuids) uuidArr.add(u);
            reqBody.add("uuids", uuidArr);

            var resp = post(internalBase + "/private/fuel-deliveries", reqBody.toString(), requestTimeout);
            if (resp == null || resp.statusCode() != 200) return;
            var arr = com.google.gson.JsonParser.parseString(resp.body()).getAsJsonArray();
            if (arr.isEmpty()) return;

            List<String> ackIds = getServer().getScheduler().callSyncMethod(this, () -> {
                List<String> delivered = new ArrayList<>();
                for (var el : arr) {
                    var obj = el.getAsJsonObject();
                    String id = obj.get("id").getAsString();
                    UUID uuid = UUID.fromString(obj.get("uuid").getAsString());
                    int tier = obj.get("tier").getAsInt();
                    int amount = obj.get("amount").getAsInt();
                    if (tier < 1 || tier > 4 || amount < 1 || amount > 64) continue;
                    Player player = getServer().getPlayer(uuid);
                    if (player == null || !player.isOnline() || !isAuthenticated(player)) continue;

                    ItemStack proto = createFuelCrystalItem(tier, getPlayerLang(player));
                    int maxStack = Math.max(1, proto.getMaxStackSize());
                    int remaining = amount;
                    while (remaining > 0) {
                        ItemStack chunk = proto.clone();
                        int take = Math.min(maxStack, remaining);
                        chunk.setAmount(take);
                        remaining -= take;
                        var leftovers = player.getInventory().addItem(chunk);
                        for (ItemStack drop : leftovers.values()) {
                            player.getWorld().dropItemNaturally(player.getLocation(), drop);
                        }
                    }
                    player.saveData();
                    player.playSound(player.getLocation(), Sound.ENTITY_ITEM_PICKUP, 1.0f, 1.2f);
                    player.sendMessage(isEnglish(player)
                        ? String.format(Locale.ROOT, "§a[Private] Received %dx Tier %d Fuel Crystal(s) withdrawn from the web panel!", amount, tier)
                        : String.format(Locale.ROOT, "§a[Приват] Получен кристалл топлива %d ур. (%dx) с сайта!", tier, amount));
                    delivered.add(id);
                }
                return delivered;
            }).get();

            if (!ackIds.isEmpty()) {
                var ackBody = new com.google.gson.JsonObject();
                var idArr = new com.google.gson.JsonArray();
                for (String id : ackIds) idArr.add(id);
                ackBody.add("ids", idArr);
                post(internalBase + "/private/fuel-deliveries/ack", ackBody.toString(), requestTimeout);
            }
        } catch (Exception error) {
            getLogger().warning("Fuel delivery sync failed: " + error.getClass().getSimpleName());
        }
    }

    /** HTTP stays off-thread; live and offline changes run on the server thread,
     * so login/logout and disk changes cannot overlap one another. */
    private void syncInventoryDeletions() {
        try {
            var response = post(inventoryDeletesUrl, "{}", requestTimeout);
            if(response == null || response.statusCode() != 200 || response.body().length() > 65536) return;
            for(var element : com.google.gson.JsonParser.parseString(response.body()).getAsJsonArray()) {
                try {
                var task = element.getAsJsonObject();
                var result = getServer().getScheduler().callSyncMethod(this, () -> applyInventoryDeletion(task)).get();
                if(result != null) {
                    boolean refresh = task.get("request_id").isJsonNull();
                    var accepted = post(refresh ? inventoryUrl : inventoryDeletesUrl + "/report", result, requestTimeout);
                    if(accepted == null || accepted.statusCode() != 200) break;
                }
                } catch(Exception error) {
                    // One unsupported player file must not block the rest of the batch.
                    Throwable cause = (error instanceof java.util.concurrent.ExecutionException && error.getCause() != null)
                        ? error.getCause() : error;
                    getLogger().warning("Could not process an inventory task: " + cause.getClass().getSimpleName()
                        + (cause.getMessage() != null ? " (" + cause.getMessage() + ")" : ""));
                }
            }
        } catch(Exception error) {
            getLogger().warning("Inventory deletion synchronization unavailable: " + error.getClass().getSimpleName());
        }
    }

    private String applyInventoryDeletion(com.google.gson.JsonObject task) throws Exception {
        UUID uuid = UUID.fromString(task.get("uuid").getAsString());
        boolean refresh = task.get("request_id").isJsonNull();
        String id = refresh ? "" : task.get("request_id").getAsString();
        int index = refresh ? -1 : task.get("slot").getAsInt();
        String expected = refresh ? "" : task.get("fingerprint").getAsString();
        int qty = refresh || !task.has("quantity") || task.get("quantity").isJsonNull()
            ? 1 : Math.max(1, task.get("quantity").getAsInt());
        if(!refresh && (index < 0 || index > 40 || !id.matches("[0-9a-f]{64}"))) throw new IOException("Invalid deletion task");
        Player player = getServer().getPlayer(uuid);
        boolean deleted;
        String itemBytesB64 = null;
        String snapshot;
        if(player != null) {
            if(!player.isOnline() || !isAuthenticated(player)) return null;
            var key = new NamespacedKey(this,"inventory_delete");
            var data = player.getPersistentDataContainer();
            String receipt = data.get(key,org.bukkit.persistence.PersistentDataType.STRING);
            boolean replayDeleted = receipt != null && ((id + ":deleted").equals(receipt) || receipt.startsWith(id + ":deleted:"));
            boolean replayConflict = (id + ":conflict").equals(receipt);
            boolean replay = replayDeleted || replayConflict;
            deleted = !refresh && replayDeleted;
            if (replayDeleted && receipt.startsWith(id + ":deleted:")) {
                itemBytesB64 = receipt.substring((id + ":deleted:").length());
            }
            if(!refresh && !replay) {
                ItemStack current = player.getInventory().getItem(index);
                deleted = current != null && !current.isEmpty()
                    && current.getAmount() >= qty
                    && expected.equals(InventoryNbt.fingerprint(current.serializeAsBytes()));
                if(deleted) {
                    ItemStack sentStack = current.clone();
                    sentStack.setAmount(qty);
                    String encoded = java.util.Base64.getEncoder().encodeToString(sentStack.serializeAsBytes());
                    if (encoded.length() > 60_000) {
                        deleted = false;
                    } else {
                        itemBytesB64 = encoded;
                        if (current.getAmount() > qty) {
                            current.setAmount(current.getAmount() - qty);
                        } else {
                            player.getInventory().setItem(index, null);
                        }
                    }
                }
                String newReceipt = deleted
                    ? (itemBytesB64 != null ? id + ":deleted:" + itemBytesB64 : id + ":deleted")
                    : (id + ":conflict");
                data.set(key, org.bukkit.persistence.PersistentDataType.STRING, newReceipt);
            }
            // Item and receipt are saved together. A retry after a lost response
            // sees the receipt and never removes a replacement stack.
            if(!refresh) {
                player.saveData();
                // saveData logs some disk failures instead of throwing them.
                // Verify the receipt on disk before telling the panel it saved.
                Path saved = getServer().getLevelDirectory()
                    .resolve("players/data").resolve(uuid + ".dat");
                String savedReceipt = InventoryNbt.read(Files.readAllBytes(saved)).receipt();
                boolean savedMatches = deleted
                    ? ((id + ":deleted").equals(savedReceipt) || (savedReceipt != null && savedReceipt.startsWith(id + ":deleted:")))
                    : (id + ":conflict").equals(savedReceipt);
                if(!savedMatches) throw new IOException("Inventory was not saved");
            }
            snapshot = inventorySnapshot(player);
        } else {
            Path file = getServer().getLevelDirectory()
                .resolve("players/data").resolve(uuid + ".dat");
            if(!Files.isRegularFile(file)) return null;
            var nbt = InventoryNbt.read(Files.readAllBytes(file));
            // Decode the complete snapshot before writing, so unknown item
            // formats fail closed without changing the player file.
            var items = new java.util.TreeMap<Integer,ItemStack>();
            for(var entry:nbt.slots().entrySet()) {
                items.put(entry.getKey(),ItemStack.deserializeBytes(nbt.itemBytes(entry.getValue())));
            }
            String receipt = nbt.receipt();
            boolean replayDeleted = receipt != null && ((id + ":deleted").equals(receipt) || receipt.startsWith(id + ":deleted:"));
            boolean replayConflict = (id + ":conflict").equals(receipt);
            boolean replay = replayDeleted || replayConflict;
            deleted = !refresh && replayDeleted;
            if (replayDeleted && receipt.startsWith(id + ":deleted:")) {
                itemBytesB64 = receipt.substring((id + ":deleted:").length());
            }
            if(!refresh && !replay) {
                ItemStack it = items.get(index);
                if (it != null && it.getAmount() >= qty && expected.equals(InventoryNbt.fingerprint(it.serializeAsBytes()))) {
                    ItemStack sentStack = it.clone();
                    sentStack.setAmount(qty);
                    String encoded = java.util.Base64.getEncoder().encodeToString(sentStack.serializeAsBytes());
                    if (encoded.length() > 60_000) {
                        deleted = false;
                        nbt.receipt(id + ":conflict");
                    } else {
                        itemBytesB64 = encoded;
                        if (it.getAmount() > qty) {
                            it.setAmount(it.getAmount() - qty);
                            nbt.replaceMarketItem(index, InventoryNbt.read(it.serializeAsBytes()).root);
                            nbt.receipt(id + ":deleted:" + encoded);
                            deleted = true;
                        } else {
                            deleted = nbt.delete(index, expected, id);
                            if (deleted) {
                                items.remove(index);
                                nbt.receipt(id + ":deleted:" + encoded);
                            }
                        }
                    }
                } else {
                    deleted = false;
                    nbt.receipt(id + ":conflict");
                }
            }
            if(!refresh && !replay) nbt.save(file);
            String[] slots = new String[41];
            java.util.Arrays.fill(slots,"null");
            for(var entry:items.entrySet()) slots[entry.getKey()] = slotJson(entry.getValue());
            snapshot = "{\"slots\":[" + String.join(",",slots) + "]}";
        }
        // Discard an older queued sample before acknowledging this operation.
        // The sender and deletion synchronizer share one serial HTTP pass.
        inventoryPending.remove(uuid);
        inventoryAccepted.remove(uuid);
        inventoryAcceptedAt.remove(uuid);
        var result = com.google.gson.JsonParser.parseString(snapshot).getAsJsonObject();
        result.addProperty("uuid",uuid.toString()); result.addProperty("request_id",id);
        result.addProperty("username",task.get("username").getAsString());
        result.addProperty("status",deleted ? "deleted" : "conflict");
        if (deleted && itemBytesB64 != null && !itemBytesB64.isEmpty()) {
            result.addProperty("item_bytes", itemBytesB64);
        }
        return result.toString();
    }

    /** Escrow and delivery use a saved receipt containing the withdrawn item.
     * A lost HTTP acknowledgement therefore cannot remove or deliver it twice.
     *
     * Never run this on the server thread: it waits for `callSyncMethod` below,
     * and only the server thread can execute that task. A caller on the server
     * thread (for example a purchase callback) would deadlock the tick loop until
     * the watchdog kills the server, so such a call just hands the work over. */
    private void syncMarketplace() {
        if (getServer().isPrimaryThread()) {
            getServer().getScheduler().runTaskAsynchronously(this, this::syncMarketplace);
            return;
        }
        try {
            var response = post(marketplaceUrl + "/sync", "{}", requestTimeout);
            if(response == null || response.statusCode()!=200 || response.body().length()>40_000_000) return;
            for(var element:com.google.gson.JsonParser.parseString(response.body()).getAsJsonArray()) {
                try {
                    var result = getServer().getScheduler().callSyncMethod(this, () -> applyMarketTask(element.getAsJsonObject())).get();
                    if(result != null) {
                        var accepted = post(marketplaceUrl + "/report", result, requestTimeout);
                        if(accepted == null || accepted.statusCode()!=200) break;
                    }
                } catch(Exception error) {
                    Throwable cause = (error instanceof java.util.concurrent.ExecutionException && error.getCause() != null)
                        ? error.getCause() : error;
                    getLogger().warning("Marketplace synchronization deferred: " + cause.getClass().getSimpleName()
                        + (cause.getMessage() != null ? " (" + cause.getMessage() + ")" : ""));
                }
            }
        } catch(Exception error) {
            getLogger().warning("Marketplace unavailable: " + error.getClass().getSimpleName());
        }
    }

    private String applyMarketTask(com.google.gson.JsonObject task) throws Exception {
        UUID uuid=UUID.fromString(task.get("uuid").getAsString());
        String id=task.get("id").getAsString(), kind=task.get("kind").getAsString();
        int quantity=task.get("quantity").getAsInt();
        if(!id.matches("[0-9a-f]{64}") || quantity<1 || quantity>230 || !(kind.equals("withdraw") || kind.equals("deliver"))) throw new IOException("Invalid market task");
        Player player=getServer().getPlayer(uuid);
        if(player!=null && (!player.isOnline() || !isAuthenticated(player))) return null;
        Path file=getServer().getLevelDirectory().resolve("players/data").resolve(uuid+".dat");
        InventoryNbt nbt=null;
        String receipt;
        var key=new NamespacedKey(this,"marketplace");
        if(player!=null) receipt=player.getPersistentDataContainer().getOrDefault(key,org.bukkit.persistence.PersistentDataType.STRING,"");
        else {
            if(!Files.isRegularFile(file)) return null;
            nbt=InventoryNbt.read(Files.readAllBytes(file));
            receipt=nbt.marketReceipt();
        }
        com.google.gson.JsonObject result;
        if(!receipt.isEmpty() && com.google.gson.JsonParser.parseString(receipt).getAsJsonObject().get("id").getAsString().equals(id)) {
            result=com.google.gson.JsonParser.parseString(receipt).getAsJsonObject();
        } else {
            result=new com.google.gson.JsonObject(); result.addProperty("id",id); result.addProperty("uuid",uuid.toString());
            result.addProperty("status","done");
            int slot;
            ItemStack current;
            if(kind.equals("withdraw")) {
                slot=task.get("slot").getAsInt();
                if(slot<0 || slot>40) throw new IOException("Invalid market slot");
                current=player!=null ? player.getInventory().getItem(slot) : nbt.slots().containsKey(slot) ? ItemStack.deserializeBytes(nbt.itemBytes(nbt.slots().get(slot))) : null;
                String expected=task.get("fingerprint").getAsString();
                if(current==null || current.isEmpty() || current.getAmount()<quantity || !expected.equals(InventoryNbt.fingerprint(current.serializeAsBytes()))) {
                    result.addProperty("status","conflict");
                } else {
                    ItemStack escrow=current.clone(); escrow.setAmount(quantity);
                    String bytes=java.util.Base64.getEncoder().encodeToString(escrow.serializeAsBytes());
                    // NBT strings have a 65535-byte encoding limit, including
                    // our receipt. Fail before changing an oversized stack.
                    if(bytes.length()>60000) result.addProperty("status","conflict");
                    else {
                        result.addProperty("item_bytes",bytes);
                        ItemStack left=current.clone(); left.setAmount(current.getAmount()-quantity);
                        if(player!=null) player.getInventory().setItem(slot,left.isEmpty()?null:left);
                        else nbt.replaceMarketItem(slot,left.isEmpty()?null:InventoryNbt.read(left.serializeAsBytes()).root);
                    }
                }
            } else {
                String bytes=task.get("item_bytes").getAsString();
                if(bytes.length()>60000) throw new IOException("Market item too large");
                current=ItemStack.deserializeBytes(java.util.Base64.getDecoder().decode(bytes));
                if(current.isEmpty() || current.getMaxStackSize()<1) throw new IOException("Invalid market stack");
                var empty=new ArrayList<Integer>();
                var offlineSlots=nbt==null?null:nbt.slots();
                int needed=(quantity+current.getMaxStackSize()-1)/current.getMaxStackSize();
                for(int i=0;i<36;i++) {
                    ItemStack existing=player!=null ? player.getInventory().getItem(i) : null;
                    if(player!=null ? existing==null || existing.isEmpty() : !offlineSlots.containsKey(i)) empty.add(i);
                }
                // Never drop or overwrite items. Reserve all needed storage
                // slots before making the first change, then save one receipt.
                if(empty.size()<needed) return null;
                int left=quantity;
                for(int i=0;i<needed;i++) {
                    ItemStack part=current.clone(); part.setAmount(Math.min(left,current.getMaxStackSize()));
                    left-=part.getAmount(); slot=empty.get(i);
                    if(player!=null) player.getInventory().setItem(slot,part);
                    else nbt.replaceMarketItem(slot,InventoryNbt.read(part.serializeAsBytes()).root);
                }
            }
            if(player!=null) player.getPersistentDataContainer().set(key,org.bukkit.persistence.PersistentDataType.STRING,result.toString());
            else { nbt.marketReceipt(result.toString()); nbt.save(file); }
        }
        String snapshot;
        if(player!=null) {
            player.saveData();
            if(!result.toString().equals(InventoryNbt.read(Files.readAllBytes(file)).marketReceipt())) throw new IOException("Market receipt not saved");
            snapshot=inventorySnapshot(player);
        } else {
            String[] slots=new String[41]; java.util.Arrays.fill(slots,"null");
            // Build from the committed file, retaining every unrelated item.
            for(var entry:nbt.slots().entrySet()) slots[entry.getKey()]=slotJson(ItemStack.deserializeBytes(nbt.itemBytes(entry.getValue())));
            snapshot="{\"slots\":["+String.join(",",slots)+"]}";
        }
        inventoryPending.remove(uuid); inventoryAccepted.remove(uuid); inventoryAcceptedAt.remove(uuid);
        result.add("slots",com.google.gson.JsonParser.parseString(snapshot).getAsJsonObject().get("slots"));
        return result.toString();
    }

    private void sendInventories() {
        if (!inventoryUrl.isBlank()) {
            drainQueuedIcons(requestTimeout);
            Map<UUID, String> pending = new LinkedHashMap<>();
            for (Map.Entry<UUID, String> entry : inventoryPending.entrySet()) {
                pending.put(entry.getKey(), entry.getValue());
                if (pending.size() >= 25) {
                    break;
                }
            }
            for (Map.Entry<UUID, String> entry : pending.entrySet()) {
                HttpResponse<String> response = post(inventoryUrl, entry.getValue(), requestTimeout);
                if (response != null && response.statusCode() == 200) {
                    inventoryPending.remove(entry.getKey(), entry.getValue());
                    inventoryAccepted.put(entry.getKey(), entry.getValue());
                    inventoryAcceptedAt.put(entry.getKey(), System.currentTimeMillis());
                } else if (response == null) {
                    // The panel is unreachable; keep everything for the next pass.
                    break;
                }
            }
        }
    }

    /**
     * Queues all pre-rendered item/block icons bundled inside the plugin jar
     * and uploads them in batches so offline inventories, marketplace listings,
     * and shulkers never miss textures after a cache refresh.
     */
    private void seedBundledIcons() {
        if (iconsUrl.isBlank() || pluginShuttingDown) {
            return;
        }
        java.io.File pluginFile = getFile();
        if (pluginFile == null || !pluginFile.isFile()) {
            return;
        }
        String prefix = "assets/minecraft/rendered/";
        int queued = 0;
        try (java.util.jar.JarFile jar = new java.util.jar.JarFile(pluginFile)) {
            java.util.Enumeration<java.util.jar.JarEntry> entries = jar.entries();
            while (entries.hasMoreElements()) {
                String entryName = entries.nextElement().getName();
                if (!entryName.startsWith(prefix) || !entryName.endsWith(".png")) {
                    continue;
                }
                String base = entryName.substring(prefix.length(), entryName.length() - 4).toLowerCase(Locale.ROOT);
                if (base.isEmpty() || base.contains("/") || base.length() > 54 || !base.matches("[a-z0-9_.-]+")) {
                    continue;
                }
                String key = "minecraft:" + base;
                if (!iconsAccepted.contains(key) && iconsQueued.add(key)) {
                    queued++;
                }
            }
        } catch (IOException error) {
            getLogger().warning("Could not scan bundled item icons: " + error.getMessage());
        }
        if (queued > 0) {
            drainQueuedIcons(requestTimeout);
        }
    }

    private void drainQueuedIcons(Duration timeout) {
        if (iconsUrl.isBlank() || iconsQueued.isEmpty()) {
            return;
        }
        synchronized (iconUploadLock) {
            while (!iconsQueued.isEmpty() && !pluginShuttingDown) {
                if (!sendIconBatch(new ArrayList<>(iconsQueued), timeout)) {
                    break;
                }
            }
        }
    }

    /**
     * Uploads one batch of item textures from the official version-matched
     * client PNGs packaged in this plugin, so an icon always matches the version that produced
     * the snapshot. Keys without a texture file are marked accepted so they
     * are never retried; the panel then answers no icon and the website shows
     * its fallback artwork with the item name. Failed batches stay in
     * {@code iconsQueued} so the next flush pass retries them, and keys beyond the
     * 40-item batch cap remain queued instead of being dropped.
     */
    private boolean sendIconBatch(List<String> keys, Duration timeout) {
        Map<String, String> encoded = new LinkedHashMap<>();
        List<String> missing = new ArrayList<>();
        for (String key : keys) {
            if (encoded.size() >= 40) {
                break;
            }
            byte[] bytes = iconBytes(key);
            if (bytes == null || bytes.length == 0 || bytes.length > 48 * 1024) {
                missing.add(key);
            } else {
                encoded.put(key, java.util.Base64.getEncoder().encodeToString(bytes));
            }
        }
        if (!missing.isEmpty()) {
            iconsAccepted.addAll(missing);
            iconsQueued.removeAll(missing);
        }
        if (encoded.isEmpty()) {
            return true;
        }
        StringBuilder body = new StringBuilder("{\"items\":[");
        boolean first = true;
        for (Map.Entry<String, String> entry : encoded.entrySet()) {
            if (!first) body.append(',');
            first = false;
            body.append("{\"key\":\"").append(jsonEscape(entry.getKey()))
                .append("\",\"icon\":\"").append(entry.getValue()).append("\"}");
        }
        body.append("]}");
        HttpResponse<String> response = post(iconsUrl, body.toString(), timeout);
        if (response != null && response.statusCode() == 200) {
            iconsAccepted.addAll(encoded.keySet());
            iconsQueued.removeAll(encoded.keySet());
            return true;
        }
        if (response != null) {
            getLogger().warning("Panel rejected item icon batch (" + encoded.size() + " items) with HTTP " + response.statusCode());
        }
        return false;
    }

    /**
     * The item's texture from the version-matched client assets in this plugin jar: most items live under
     * {@code textures/item}, most blocks under {@code textures/block}, and
     * armor under {@code textures/item/armor}. The first readable PNG wins;
     * nothing here is generated or substituted.
     */
    private byte[] iconBytes(String key) {
        String name = key.startsWith("minecraft:") ? key.substring("minecraft:".length()) : key;
        for (String path : List.of(
            "assets/minecraft/rendered/" + name + ".png",
            "assets/minecraft/textures/item/" + name + ".png",
            "assets/minecraft/textures/block/" + name + ".png",
            "assets/minecraft/textures/block/" + name + "_top.png",
            "assets/minecraft/textures/block/" + name + "_side.png",
            "assets/minecraft/textures/block/" + name + "_front.png",
            "assets/minecraft/textures/block/" + name + "_side0.png",
            "assets/minecraft/textures/item/armor/" + name + ".png")) {
            try (InputStream stream = getResource(path)) {
                if (stream == null) {
                    continue;
                }
                byte[] bytes = stream.readAllBytes();
                if (bytes.length >= 4 && (bytes[0] & 0xFF) == 0x89 && bytes[1] == 'P' && bytes[2] == 'N' && bytes[3] == 'G') {
                    return bytes;
                }
            } catch (IOException error) {
                // Try the next candidate path.
            }
        }
        return null;
    }

    // --- Panel calls ----------------------------------------------------------

    /**
     * Allows one attempt per player per cooldown window. Every player reaches the
     * panel from the same source address (this container), so the panel's per-IP
     * claim budget is shared by the whole server — an unmetered /website would let a
     * single player spend all of it.
     */
    private boolean allowAttempt(UUID uuid) {
        if (cooldownMillis <= 0) {
            return true;
        }
        long now = System.currentTimeMillis();
        lastAttempt.entrySet().removeIf(entry -> now - entry.getValue() >= cooldownMillis);
        return lastAttempt.putIfAbsent(uuid, now) == null;
    }

    /**
     * {@code 200} when the UUID is linked, {@code 404} when it is not; the panel
     * answers both endpoints with a bare status code, so this never parses JSON.
     * Returns {@code -1} when the panel could not be reached at all.
     */
    private int status(String uuid) {
        HttpResponse<String> response = post(statusUrl, "{\"uuid\":\"" + jsonEscape(uuid) + "\"}", requestTimeout);
        return response == null ? -1 : response.statusCode();
    }

    private int claim(String code, String uuid, String username) {
        String body = "{\"code\":\"" + jsonEscape(code) + "\""
            + ",\"uuid\":\"" + jsonEscape(uuid) + "\""
            + ",\"username\":\"" + jsonEscape(username) + "\"}";
        HttpResponse<String> response = post(claimUrl, body, requestTimeout);
        return response == null ? -1 : response.statusCode();
    }

    /**
     * POSTs a JSON body and returns the response, or null when the panel could not
     * be reached. Everything is inside the try so that a malformed URL, a bad header
     * or a dead panel all end in a reply rather than in a player staring at
     * "Checking that code..." forever. The token travels as a header, so it never
     * appears in a log line.
     */
    private HttpResponse<String> post(String url, String body, Duration timeout) {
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

    private HttpResponse<String> get(String url, Duration timeout) {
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

    private void respond(Player player, int status) {
        if (!isEnabled()) {
            return;
        }
        boolean en = isEnglish(player);
        String message = switch (status) {
            case 200 -> en
                ? PREFIX + "Linked! This Minecraft account now belongs to your panel account."
                : "§a[Привязка] Готово! Этот Minecraft-аккаунт теперь привязан к вашему профилю на сайте.";
            case 400 -> en
                ? PREFIX + "The panel rejected that request."
                : "§c[Привязка] Сайт отклонил этот запрос.";
            case 401 -> en
                ? PREFIX + "The panel refused this server's credentials. Tell an administrator."
                : "§c[Привязка] Сайт не принял токен сервера. Сообщите администратору.";
            case 404 -> en
                ? PREFIX + "That code is unknown, already used, or expired. Codes are valid for 5 minutes."
                : "§c[Привязка] Код не найден, уже использован или истёк (коды действуют 5 минут).";
            case 409 -> en
                ? PREFIX + "This Minecraft account is already linked to a panel account."
                : "§e[Привязка] Этот Minecraft-аккаунт уже привязан к профилю на сайте.";
            case 422 -> en
                ? PREFIX + "That website account already has four linked Minecraft accounts. Unlink one on the website, then retry."
                : "§c[Привязка] На этом веб-аккаунте уже привязаны 4 аккаунта Minecraft. Отвяжите один на сайте и повторите.";
            case 503 -> en
                ? PREFIX + "Linking is switched off on this server. Tell an administrator."
                : "§c[Привязка] Привязка аккаунтов на сервере отключена. Сообщите администратору.";
            case -1 -> en
                ? PREFIX + "Could not reach the panel. Try again in a moment."
                : "§c[Привязка] Нет связи с сайтом. Попробуйте через пару секунд.";
            default -> en
                ? PREFIX + "Unexpected answer from the panel (" + status + ")."
                : "§c[Привязка] Неожиданный ответ сайта (" + status + ").";
        };
        player.sendMessage(message);
        if (status == 200) {
            syncPlayerLocaleFromPanel(player);
        }
    }

    private void respondEmail(Player player, int status, String hint) {
        boolean en = isEnglish(player);
        // The server already masks the address. Never echo an unexpected body
        // into chat, and never log the address or broadcast it to other players.
        if (status == 200 && hint.matches("[A-Za-z0-9]?\\*{3}@[A-Za-z0-9.-]+")) {
            player.sendMessage(en
                ? PREFIX + "Your linked website email: " + hint
                : "§b[Привязка] §7Привязанная почта на сайте: §f" + hint);
            return;
        }
        String message = switch (status) {
            case 404 -> en
                ? PREFIX + "This Minecraft account is not linked to a website account yet."
                : "§e[Привязка] Этот Minecraft-аккаунт ещё не привязан к сайту.";
            case 401, 503 -> en
                ? PREFIX + "Website commands are unavailable. Tell an administrator."
                : "§c[Привязка] Веб-команды временно недоступны. Сообщите администратору.";
            case -1 -> en
                ? PREFIX + "Could not reach the website. Try again in a moment."
                : "§c[Привязка] Нет связи с сайтом. Попробуйте чуть позже.";
            default -> en
                ? PREFIX + "Could not look up your linked website email. Try again later."
                : "§c[Привязка] Не удалось проверить привязанную почту. Попробуйте позже.";
        };
        player.sendMessage(message);
    }

    private static String jsonEscape(String value) {
        return value.replace("\\", "\\\\").replace("\"", "\\\"");
    }

    public ItemStack createProtectionCoreItem(int blockIndex) {
        return createProtectionCoreItem(blockIndex, null, null, "ru");
    }

    public ItemStack createProtectionCoreItem(int blockIndex, UUID ownerUuid, String ownerName) {
        return createProtectionCoreItem(blockIndex, ownerUuid, ownerName, "ru");
    }

    public ItemStack createProtectionCoreItem(int blockIndex, UUID ownerUuid, String ownerName, String lang) {
        boolean en = isEnglish(lang);
        ItemStack item = new ItemStack(Material.LODESTONE, 1);
        ItemMeta meta = item.getItemMeta();
        meta.displayName(Component.text(en ? "§6§l[Protection Core]" : "§6§l[Ядро привата]"));
        List<Component> lore = new ArrayList<>();
        lore.add(Component.text((en ? "§7Private Block #" : "§7Приватный блок №") + blockIndex));
        if (ownerName != null && !ownerName.isBlank()) {
            lore.add(Component.text(en
                ? "§7Owner: §f" + ownerName + " §8(Soulbound)"
                : "§7Владелец: §f" + ownerName + " §8(Привязан к аккаунту)"));
        }
        lore.add(Component.text(en
            ? "§ePlace on the ground to establish a private zone."
            : "§eПоставьте на землю, чтобы создать приватную зону."));
        lore.add(Component.text(en
            ? "§7Deposit fuel crystals to power and expand (1x1 up to 30x30 chunks)."
            : "§7Загружайте кристаллы топлива для питания и расширения (до 30×30 чанков)."));
        meta.lore(lore);
        var pdc = meta.getPersistentDataContainer();
        pdc.set(new NamespacedKey(this, "private_core"), org.bukkit.persistence.PersistentDataType.INTEGER, blockIndex);
        if (ownerUuid != null) {
            pdc.set(new NamespacedKey(this, "private_core_owner"), org.bukkit.persistence.PersistentDataType.STRING, ownerUuid.toString());
        }
        item.setItemMeta(meta);
        return item;
    }

    private boolean isProtectionCoreItem(ItemStack item) {
        return getProtectionCoreIndex(item) > 0;
    }

    private int getProtectionCoreIndex(ItemStack item) {
        if (item == null || !item.hasItemMeta()) return 0;
        var pdc = item.getItemMeta().getPersistentDataContainer();
        var key = new NamespacedKey(this, "private_core");
        if (pdc.has(key, org.bukkit.persistence.PersistentDataType.INTEGER)) {
            Integer val = pdc.get(key, org.bukkit.persistence.PersistentDataType.INTEGER);
            return val != null ? val : 0;
        }
        return 0;
    }

    private UUID getProtectionCoreOwner(ItemStack item) {
        if (item == null || !item.hasItemMeta()) return null;
        var pdc = item.getItemMeta().getPersistentDataContainer();
        var key = new NamespacedKey(this, "private_core_owner");
        if (pdc.has(key, org.bukkit.persistence.PersistentDataType.STRING)) {
            String raw = pdc.get(key, org.bukkit.persistence.PersistentDataType.STRING);
            if (raw != null && !raw.isBlank()) {
                try { return UUID.fromString(raw); } catch (IllegalArgumentException ignored) {}
            }
        }
        return null;
    }

    public ItemStack createFuelCrystalItem(int tier) {
        return createFuelCrystalItem(tier, "ru");
    }

    public ItemStack createFuelCrystalItem(int tier, String lang) {
        boolean en = isEnglish(lang);
        Material mat = switch (tier) {
            case 1 -> Material.RAW_COPPER;
            case 2 -> Material.PRISMARINE_CRYSTALS;
            case 3 -> Material.REDSTONE;
            case 4 -> Material.ECHO_SHARD;
            default -> Material.COAL;
        };
        String name = en
            ? switch (tier) {
                case 1 -> "§6[Tier 1 Fuel: Ember Shard]";
                case 2 -> "§b[Tier 2 Fuel: Cobalt Crystal]";
                case 3 -> "§c[Tier 3 Fuel: Crimson Core]";
                case 4 -> "§d[Tier 4 Fuel: Astral Void Crystal]";
                default -> "§f[Fuel Crystal]";
            }
            : switch (tier) {
                case 1 -> "§6[Топливо 1 ур.: Угольный осколок]";
                case 2 -> "§b[Топливо 2 ур.: Кобальтовый кристалл]";
                case 3 -> "§c[Топливо 3 ур.: Багровое ядро]";
                case 4 -> "§d[Топливо 4 ур.: Астральный кристалл пустоты]";
                default -> "§f[Кристалл топлива]";
            };
        List<Component> lore = en
            ? switch (tier) {
                case 1 -> List.of(Component.text("§7Deposit in Protection Core:"), Component.text("§a+2 Hours Fuel (2x2 chunks / 32x32)"), Component.text("§8Exclusive Private Fuel"));
                case 2 -> List.of(Component.text("§7Deposit in Protection Core:"), Component.text("§a+3 Hours Fuel (5x5 chunks / 80x80)"), Component.text("§8Exclusive Private Fuel"));
                case 3 -> List.of(Component.text("§7Deposit in Protection Core:"), Component.text("§a+4 Hours Fuel (10x10 chunks / 160x160)"), Component.text("§8Exclusive Private Fuel"));
                case 4 -> List.of(Component.text("§7Deposit in Protection Core:"), Component.text("§a+6 Hours Fuel (16x16 chunks / 256x256 - MAX)"), Component.text("§8Exclusive Private Fuel"));
                default -> List.of(Component.text("§7Deposit in Protection Core for fuel"));
            }
            : switch (tier) {
                case 1 -> List.of(Component.text("§7Загрузите в Ядро привата:"), Component.text("§a+2 ч топлива (2×2 чанка / 32×32)"), Component.text("§8Топливо для приватов"));
                case 2 -> List.of(Component.text("§7Загрузите в Ядро привата:"), Component.text("§a+3 ч топлива (5×5 чанков / 80×80)"), Component.text("§8Топливо для приватов"));
                case 3 -> List.of(Component.text("§7Загрузите в Ядро привата:"), Component.text("§a+4 ч топлива (10×10 чанков / 160×160)"), Component.text("§8Топливо для приватов"));
                case 4 -> List.of(Component.text("§7Загрузите в Ядро привата:"), Component.text("§a+6 ч топлива (16×16 чанков / 256×256 — МАКС)"), Component.text("§8Топливо для приватов"));
                default -> List.of(Component.text("§7Загрузите в Ядро привата как топливо"));
            };
        ItemStack item = new ItemStack(mat, 1);
        ItemMeta meta = item.getItemMeta();
        meta.displayName(Component.text(name));
        meta.lore(lore);
        var pdc = meta.getPersistentDataContainer();
        pdc.set(new NamespacedKey(this, "fuel_tier"), org.bukkit.persistence.PersistentDataType.INTEGER, tier);
        item.setItemMeta(meta);
        return item;
    }

    public ItemStack createProspectorPickaxeItem(int tier) {
        return createProspectorPickaxeItem(tier, "ru");
    }

    public ItemStack createProspectorPickaxeItem(int tier, String lang) {
        boolean en = isEnglish(lang);
        Material mat = switch (tier) {
            case 1 -> Material.GOLDEN_PICKAXE;
            case 2 -> Material.IRON_PICKAXE;
            case 3 -> Material.DIAMOND_PICKAXE;
            case 4 -> Material.NETHERITE_PICKAXE;
            default -> Material.IRON_PICKAXE;
        };
        String name = PickaxeRules.pickaxeName(tier, en);
        ItemStack item = new ItemStack(mat, 1);
        ItemMeta meta = item.getItemMeta();
        meta.displayName(Component.text(name));
        meta.lore(en
            ? List.of(
                Component.text("§7Prospector Mining Tool"),
                Component.text("§eCan harvest up to Tier " + tier + " fuel crystals."),
                Component.text("§8Exclusive Mining Dimension Tool")
            )
            : List.of(
                Component.text("§7Инструмент шахтёрской вылазки"),
                Component.text("§eДобывает кристаллы топлива до " + tier + " ур."),
                Component.text("§8Только для шахты (/mine)")
            ));
        var pdc = meta.getPersistentDataContainer();
        pdc.set(new NamespacedKey(this, "prospector_tier"), org.bukkit.persistence.PersistentDataType.INTEGER, tier);
        item.setItemMeta(meta);
        return item;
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
                mineWorld.setGameRule(org.bukkit.GameRule.DO_MOB_SPAWNING, true);
                getSafeCaveSpawn(mineWorld);
                for (Chunk c : mineWorld.getLoadedChunks()) {
                    sanitizeMineChunk(c);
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
                    endMineExpedition(p, tr(p,
                        "Время вылазки истекло! Вы возвращены на поверхность.",
                        "Expedition time expired! You have been returned to the surface."));
                } else {
                    var bar = expeditionBossBars.get(u);
                    if (bar != null) {
                        float progress = Math.max(0.0f, Math.min(1.0f, (float) leftSeconds / 300.0f));
                        bar.progress(progress);
                        bar.name(Component.text(tr(p,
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
                enforceOpAllowlist();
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
                            owner.sendMessage(isEnglish(owner)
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

    private void endMineExpedition(Player player, String message) {
        UUID uuid = player.getUniqueId();
        activeMineExpeditions.remove(uuid);
        var bar = expeditionBossBars.remove(uuid);
        if (bar != null) {
            player.hideBossBar(bar);
        }
        Location returnLoc = mineReturnLocations.remove(uuid);
        if (returnLoc != null && returnLoc.getWorld() != null && !returnLoc.getWorld().getName().equals("mine_world")) {
            player.teleport(returnLoc);
        } else {
            World overworld = getServer().getWorlds().getFirst();
            player.teleport(overworld.getSpawnLocation());
        }
        player.playSound(player.getLocation(), org.bukkit.Sound.BLOCK_CHEST_CLOSE, 1.0f, 1.0f);
        if (message != null && !message.isBlank()) {
            player.sendMessage(tr(player, "§e[Шахта] ", "§e[Mine] ") + message);
        }
    }

    private String blockKey(Location loc) {
        return loc.getWorld().getName() + ":" + loc.getBlockX() + ":" + loc.getBlockY() + ":" + loc.getBlockZ();
    }

    private PlacedPrivateBlock getPlacedCoreAt(Location loc) {
        return placedPrivateBlocks.get(blockKey(loc));
    }

    private PlacedPrivateBlock getProtectingBlock(Location loc) {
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
        var leftovers = player.getInventory().addItem(createProtectionCoreItem(core.blockIndex, player.getUniqueId(), player.getName(), getPlayerLang(player)));
        if (!leftovers.isEmpty()) {
            for (ItemStack leftover : leftovers.values()) {
                loc.getWorld().dropItemNaturally(loc.clone().add(0.5, 0.5, 0.5), leftover);
            }
        }
        player.sendMessage(tr(player,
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

    private boolean hasCoreItemInInventory(Player player, int blockIndex) {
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
        int idx = getProtectionCoreIndex(item);
        if (idx != blockIndex) return false;
        UUID owner = getProtectionCoreOwner(item);
        return owner == null || owner.equals(playerUuid);
    }

    private void loadAllPlacedPrivateBlocks() {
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
            event.getPlayer().sendMessage("§b[Спавн] §7Территория спавна (200×200) защищена от разрушения.");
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
            event.getPlayer().sendMessage("§b[Спавн] §7Территория спавна (200×200) защищена от строительства.");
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
                player.sendMessage("§c[RTP] Не удалось найти безопасное место, попробуйте ещё раз.");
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
                player.sendMessage("§a[RTP] §7Вы телепортированы на §f" + tx + " " + (hy + 1) + " " + tz);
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
        if (isInPvpCombat(player)) {
            player.sendMessage("§c[Телепорт] §7Нельзя телепортироваться в режиме PvP!");
            return false;
        }
        Long until = map.get(id);
        long now = System.currentTimeMillis();
        if (until != null && now < until) {
            long left = (until - now + 999L) / 1000L;
            long mins = left / 60L;
            long secs = left % 60L;
            String timeStr = mins > 0 ? (mins + " мин " + secs + " сек") : (secs + " сек");
            player.sendMessage("§e[" + label + "] §7Перезарядка! Повторно через §f" + timeStr + "§7.");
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
        player.sendMessage("§b[Телепорт] §7Стойте на месте! Перенос на §f" + targetName + "§7 через §f5 сек§7...");

        final org.bukkit.scheduler.BukkitTask[] holder = new org.bukkit.scheduler.BukkitTask[1];
        holder[0] = getServer().getScheduler().runTaskTimer(this, () -> {
            if (!player.isOnline()) {
                if (holder[0] != null) holder[0].cancel();
                activeWarmups.remove(id);
                return;
            }
            if (isInPvpCombat(player)) {
                player.sendMessage("§c[Телепорт] §7Отменено: вы вступили в бой!");
                if (holder[0] != null) holder[0].cancel();
                activeWarmups.remove(id);
                return;
            }
            org.bukkit.Location cur = player.getLocation();
            if (cur.getWorld() != start.getWorld()
                    || cur.distanceSquared(start) > 0.04
                    || player.getHealth() < startHealth - 0.01) {
                player.sendMessage("§c[Телепорт] §7Отменено: вы сдвинулись или получили урон.");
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
            player.sendActionBar(net.kyori.adventure.text.Component.text("Телепортация через " + secondsLeft[0] + " сек..."));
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

    private record LocalizedHoloSpec(
            double x, double y, double z, float yaw, float pitch,
            float scale, boolean shadow, org.bukkit.entity.Display.Billboard billboard,
            String ruMini, String enMini) {}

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
            td.setLineWidth(400);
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

    private void refreshLocalizedHologramsForPlayer(Player player) {
        if (player == null || !player.isOnline()) return;
        boolean en = "en".equals(getPlayerLang(player));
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
        if (nowInArena && !wasInArena) {
            if (insideSpawnArenaPlayers.add(player.getUniqueId())) {
                player.sendMessage("§c[PvP Арена] §7Вы вошли на PvP-арену! Вещи и опыт сохраняются.");
                player.playSound(to, org.bukkit.Sound.ITEM_ARMOR_EQUIP_IRON, 0.8f, 1.0f);
            }
        } else if (!nowInArena && wasInArena) {
            if (insideSpawnArenaPlayers.remove(player.getUniqueId())) {
                player.sendMessage("§a[PvP Арена] §7Вы вышли с PvP-арены.");
            }
        }
        if (from.getBlockX() == to.getBlockX() && from.getBlockZ() == to.getBlockZ()) {
            return;
        }
        if (isInSpawnZone(from.getWorld(), from.getBlockX(), from.getBlockZ())
                && !isInSpawnZone(to.getWorld(), to.getBlockX(), to.getBlockZ())) {
            spawnBackLocations.remove(player.getUniqueId());
        }
        if (!isInSpawnZone(to.getWorld(), to.getBlockX(), to.getBlockZ())
                || isInSpawnZone(from.getWorld(), from.getBlockX(), from.getBlockZ())
                || nowInArena) {
            return;
        }
        if (!isInPvpCombat(player)) {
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
            player.sendMessage("§c[Спавн] §7Нельзя зайти на спавн в режиме PvP!");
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

    private long tabTick = 0;
    private record PlayerPrefixInfo(String prefix, String color, int priority) {}
    private final Map<String, PlayerPrefixInfo> playerPrefixes = new ConcurrentHashMap<>();

    private long scoreboardTick = 0;
    private NamespacedKey scoreboardOffKey;
    private NamespacedKey playerLangKey;
    private final Map<UUID, String> playerLanguage = new ConcurrentHashMap<>();
    private final Map<UUID, org.bukkit.scoreboard.Scoreboard> playerScoreboards = new ConcurrentHashMap<>();
    private final Map<UUID, Long> cachedBalances = new ConcurrentHashMap<>();
    private final Set<UUID> scoreboardDisabled = ConcurrentHashMap.newKeySet();

    private static final String[] AERO_PALETTE = {
        "#38bdf8", "#0ea5e9", "#0284c7", "#2563eb",
        "#3b82f6", "#60a5fa", "#38bdf8", "#06b6d4",
        "#14b8a6", "#0ea5e9"
    };

    private static final String[] SPARKLES = {
        "✦", "✧", "★", "✧", "✦", "✶", "✷", "✸"
    };

    private static final String[] AERO_MOTDS = {
        "Your world, connected.",
        "Interactive 2000×2000 3D Web Map",
        "Live Marketplace & Auction House",
        "Craftable Breach Charges & Raiding",
        "Tiered Base Protection Cores",
        "Regenerating Fuel Ores in the Mine Dimension",
        "Live Web & Server Bidirectional Chat"
    };

    private static final String[] AERO_MOTDS_RU = {
        "Ваш мир на связи с сайтом.",
        "Интерактивная 3D-карта 2000×2000",
        "Живой Маркетплейс и Аукцион",
        "Рейды приватов и пробивные заряды",
        "Развиваемые Ядра привата с топливом",
        "Добыча кристаллов в Шахте (/mine)",
        "Синхронный чат: Игра ↔ Сайт"
    };

    private String buildAeroDivider(long step, int width) {
        StringBuilder sb = new StringBuilder();
        int wavePos = (int) (step % width);
        for (int i = 0; i < width; i++) {
            int dist = Math.abs(i - wavePos);
            if (dist == 0) {
                sb.append("<color:#ffffff><bold>═</bold></color>");
            } else if (dist == 1) {
                sb.append("<color:#7dd3fc><bold>─</bold></color>");
            } else if (dist == 2) {
                sb.append("<color:#0284c7>─</color>");
            } else {
                sb.append("<color:#1e293b>─</color>");
            }
        }
        return sb.toString();
    }

    private void updateTabList() {
        if (!isEnabled()) return;
        var players = getServer().getOnlinePlayers();
        if (players.isEmpty()) return;

        tabTick++;
        net.kyori.adventure.text.minimessage.MiniMessage mm = net.kyori.adventure.text.minimessage.MiniMessage.miniMessage();
        int online = players.size();
        int visibleOnline = (int) players.stream()
            .filter(pl -> !vanishedStaff.contains(pl.getUniqueId()))
            .count();
        int hiddenOnline = Math.max(0, online - visibleOnline);
        int max = getServer().getMaxPlayers();

        // 1. Shifting animated title gradient
        int colorIdx1 = (int) (tabTick % AERO_PALETTE.length);
        int colorIdx2 = (int) ((tabTick + 4) % AERO_PALETTE.length);
        String titleColor1 = AERO_PALETTE[colorIdx1];
        String titleColor2 = AERO_PALETTE[colorIdx2];

        // 2. Animated twinkling star sparks
        String sparkL = SPARKLES[(int) (tabTick % SPARKLES.length)];
        String sparkR = SPARKLES[(int) ((tabTick + 4) % SPARKLES.length)];

        // 3. Rotating MOTD slogan
        int motdIdx = (int) ((tabTick / 25) % AERO_MOTDS.length);
        String motdEn = AERO_MOTDS[motdIdx];
        String motdRu = AERO_MOTDS_RU[motdIdx];
        String motdColor = (tabTick % 8 < 4) ? "#7dd3fc" : "#bae6fd";

        // 4. Moving reflection shimmer across glass divider line
        String divider = buildAeroDivider(tabTick, 36);

        // 5. Pulsing live online status indicator
        String pulseDot = (tabTick % 6 < 3) ? "<color:#4ade80>●</color>" : "<color:#22c55e>○</color>";

        // 6. Blinking colon clock in Moscow Time (MSK, UTC+3)
        boolean colonBlink = (tabTick % 4 < 2);
        String timeFormat = colonBlink ? "HH:mm:ss" : "HH mm ss";
        String mskTime = java.time.format.DateTimeFormatter.ofPattern(timeFormat)
                .withZone(java.time.ZoneId.of("Europe/Moscow"))
                .format(java.time.Instant.now());

        String site = (panelUrl == null || panelUrl.isBlank() || panelUrl.contains("${"))
                ? "https://localhost"
                : panelUrl.replaceAll("/+$", "");

        // 7. Shimmering website link
        int siteColorIdx = (int) ((tabTick + 2) % AERO_PALETTE.length);
        String siteColor = AERO_PALETTE[siteColorIdx];

        for (Player p : players) {
            boolean en = isEnglish(p);
            String motd = en ? motdEn : motdRu;
            boolean viewerIsStaff = isStaffCharacter(p);
            String onlineDisplay = (viewerIsStaff && hiddenOnline > 0)
                ? visibleOnline + " <color:#94a3b8>(+" + hiddenOnline + ")</color>"
                : String.valueOf(visibleOnline);
            String headerText = "<newline>"
                    + "<gradient:" + titleColor1 + ":" + titleColor2 + "><bold>" + sparkL + " OASIS AERO " + sparkR + "</bold></gradient><newline>"
                    + "<color:" + motdColor + "><i>✦ " + motd + " ✦</i></color><newline>"
                    + divider + "<newline>"
                    + "<color:#94a3b8>" + (en ? "Online Players:" : "Онлайн:") + "</color> " + pulseDot + " <color:#38bdf8><bold>" + onlineDisplay + "</bold></color><color:#475569>/</color><color:#94a3b8>" + max + "</color><newline>";

            int ping = p.getPing();
            String pingColor = ping < 60 ? "#4ade80" : (ping < 130 ? "#facc15" : "#f87171");
            String pingDot = ping < 60 ? "<color:#4ade80>●</color>" : "<color:#facc15>▲</color>";

            String timeStr = mskTime + (en ? " MSK" : " МСК");
            String questHud = formatActiveQuestHud(p, en, 24);
            String questLine = questHud != null
                    ? "<color:#94a3b8>" + (en ? "Active Quest:" : "Активный квест:") + "</color> " + questHud + "<newline>"
                    : "";

            String footerText = "<newline>"
                    + divider + "<newline>"
                    + "<color:#94a3b8>" + (en ? "Your Ping:" : "Ваш пинг:") + "</color> " + pingDot + " <color:" + pingColor + "><bold>" + ping + (en ? "ms" : "мс") + "</bold></color>   "
                    + "<color:#475569>•</color>   "
                    + "<color:#94a3b8>" + (en ? "Server Time:" : "Время сервера:") + "</color> <color:#38bdf8>" + timeStr + "</color><newline>"
                    + questLine
                    + "<color:#94a3b8>" + (en ? "Website & 3D Map:" : "Сайт и 3D-карта:") + "</color> <gradient:" + siteColor + ":#38bdf8><u>" + site + "</u></gradient><newline>";

            p.sendPlayerListHeaderAndFooter(mm.deserialize(headerText), mm.deserialize(footerText));

            // Animated asynchronous twinkling star next to each player's nickname + custom visual prefix
            String playerStar = SPARKLES[(int) ((tabTick + Math.abs(p.getName().hashCode())) % SPARKLES.length)];
            PlayerPrefixInfo pfx = playerPrefixes.get(p.getName().toLowerCase(Locale.ROOT));
            String prefixTag = "";
            if (isStaffCharacter(p)) {
                boolean isAdm = "admin".equalsIgnoreCase(staffRanks.get(p.getUniqueId()));
                String rankTag = isAdm
                    ? "<color:#ef4444><bold>[Admin]</bold></color> "
                    : "<color:#38bdf8><bold>[Moder]</bold></color> ";
                String hiddenTag = vanishedStaff.contains(p.getUniqueId())
                    ? "<color:#94a3b8>[Скрыт]</color> "
                    : "";
                prefixTag = rankTag + hiddenTag;
            } else if (pfx != null && pfx.prefix() != null && !pfx.prefix().isBlank()) {
                String safePrefix = pfx.prefix().replace("<", "").replace(">", "");
                String safeColor = (pfx.color() != null && pfx.color().matches("^#[0-9a-fA-F]{6}$")) ? pfx.color() : "#38bdf8";
                prefixTag = "<color:" + safeColor + "><bold>" + safePrefix + "</bold></color> ";
            }
            String nameFormat = "<color:#38bdf8>" + playerStar + "</color> " + prefixTag + "<color:#f8fafc>" + p.getName() + "</color> <color:#475569>[</color><color:" + pingColor + ">" + ping + (en ? "ms" : "мс") + "</color><color:#475569>]</color>";
            p.playerListName(mm.deserialize(nameFormat));
        }
    }

    private void scoreboardCommand(Player player, String[] args) {
        UUID uuid = player.getUniqueId();
        boolean enable;
        if (args.length == 0) {
            enable = scoreboardDisabled.contains(uuid);
        } else if (args.length == 1 && args[0].equalsIgnoreCase("on")) {
            enable = true;
        } else if (args.length == 1 && args[0].equalsIgnoreCase("off")) {
            enable = false;
        } else {
            player.sendMessage(tr(player,
                "§b[HUD] §7Использование: §f/scoreboard [on|off] §7(или §f/sb§7)",
                "§b[HUD] §7Usage: §f/scoreboard [on|off] §7(or §f/sb§7)"));
            return;
        }

        if (enable) {
            scoreboardDisabled.remove(uuid);
            if (scoreboardOffKey != null) {
                player.getPersistentDataContainer().remove(scoreboardOffKey);
            }
            refreshBalanceForPlayerAsync(uuid);
            updatePlayerAeroScoreboard(player, net.kyori.adventure.text.minimessage.MiniMessage.miniMessage());
            player.sendMessage(tr(player,
                "§b[HUD] §aБоковая панель (Scoreboard) включена.",
                "§b[HUD] §aHUD Scoreboard enabled."));
            player.playSound(player.getLocation(), Sound.BLOCK_NOTE_BLOCK_CHIME, 0.8f, 1.4f);
        } else {
            scoreboardDisabled.add(uuid);
            if (scoreboardOffKey != null) {
                player.getPersistentDataContainer().set(scoreboardOffKey, org.bukkit.persistence.PersistentDataType.BYTE, (byte) 1);
            }
            playerScoreboards.remove(uuid);
            var mgr = getServer().getScoreboardManager();
            if (mgr != null) {
                player.setScoreboard(mgr.getMainScoreboard());
            }
            player.sendMessage(tr(player,
                "§b[HUD] §eБоковая панель (Scoreboard) скрыта. §7Вернуть: §f/sb",
                "§b[HUD] §eHUD Scoreboard hidden. §7Restore: §f/sb"));
            player.playSound(player.getLocation(), Sound.BLOCK_NOTE_BLOCK_BASS, 0.8f, 1.0f);
        }
    }

    private String getPlayerLang(Player player) {
        if (player == null) return "ru";
        String cached = playerLanguage.get(player.getUniqueId());
        if ("en".equalsIgnoreCase(cached) || "ru".equalsIgnoreCase(cached)) {
            return cached.toLowerCase(Locale.ROOT);
        }
        if (playerLangKey != null) {
            String saved = player.getPersistentDataContainer().get(playerLangKey, org.bukkit.persistence.PersistentDataType.STRING);
            if ("en".equalsIgnoreCase(saved)) return "en";
        }
        return "ru";
    }

    private static boolean isEnglish(String lang) {
        return "en".equalsIgnoreCase(lang);
    }

    private boolean isEnglish(Player player) {
        return "en".equals(getPlayerLang(player));
    }

    private String tr(Player player, String ru, String en) {
        return isEnglish(player) ? en : ru;
    }

    private static String tr(String lang, String ru, String en) {
        return isEnglish(lang) ? en : ru;
    }

    private String tr(CommandSender sender, String ru, String en) {
        return (sender instanceof Player player) ? tr(player, ru, en) : ru;
    }

    private void syncPlayerLocaleFromPanel(Player player) {
        if (player == null || localeUrl == null || localeUrl.isBlank() || serviceToken == null || serviceToken.isBlank()) return;
        UUID uuid = player.getUniqueId();
        getServer().getScheduler().runTaskAsynchronously(this, () -> {
            HttpResponse<String> response = post(localeUrl, "{\"uuid\":\"" + jsonEscape(uuid.toString()) + "\"}", requestTimeout);
            if (response == null || response.statusCode() != 200) return;
            String raw = response.body() == null ? "" : response.body().trim().toLowerCase(Locale.ROOT);
            if (!"ru".equals(raw) && !"en".equals(raw)) return;
            final String resolved = raw;
            try {
                if (!isEnabled()) return;
                getServer().getScheduler().runTask(this, () -> {
                    playerLanguage.put(uuid, resolved);
                    if (player.isOnline()) {
                        if (playerLangKey != null) {
                            player.getPersistentDataContainer().set(playerLangKey, org.bukkit.persistence.PersistentDataType.STRING, resolved);
                        }
                        if (!scoreboardDisabled.contains(uuid)) {
                            updatePlayerAeroScoreboard(player, net.kyori.adventure.text.minimessage.MiniMessage.miniMessage());
                        }
                        refreshCustomItemsForPlayer(player);
        refreshLocalizedHologramsForPlayer(player);
                    }
                });
            } catch (Exception ignored) {}
        });
    }

    private void refreshCustomItemsForPlayer(Player player) {
        if (player == null || !player.isOnline()) return;
        String lang = getPlayerLang(player);
        var inv = player.getInventory();
        ItemStack[] contents = inv.getContents();
        boolean changed = false;
        NamespacedKey coreKey = new NamespacedKey(this, "private_core");
        NamespacedKey coreOwnerKey = new NamespacedKey(this, "private_core_owner");
        NamespacedKey fuelKey = new NamespacedKey(this, "fuel_tier");
        NamespacedKey pickKey = new NamespacedKey(this, "prospector_tier");
        NamespacedKey chargeKey = new NamespacedKey(this, "breach_charge");
        NamespacedKey tntKey = new NamespacedKey(this, "raid_tnt");

        for (int i = 0; i < contents.length; i++) {
            ItemStack item = contents[i];
            if (item == null || item.isEmpty() || !item.hasItemMeta()) continue;
            ItemMeta meta = item.getItemMeta();
            var pdc = meta.getPersistentDataContainer();
            ItemStack proto = null;
            if (pdc.has(coreKey, org.bukkit.persistence.PersistentDataType.INTEGER)) {
                Integer idx = pdc.get(coreKey, org.bukkit.persistence.PersistentDataType.INTEGER);
                if (idx != null && idx > 0) {
                    String ownerRaw = pdc.get(coreOwnerKey, org.bukkit.persistence.PersistentDataType.STRING);
                    UUID ownerUuid = null;
                    if (ownerRaw != null && !ownerRaw.isBlank()) {
                        try { ownerUuid = UUID.fromString(ownerRaw); } catch (IllegalArgumentException ignored) {}
                    }
                    String ownerName = ownerUuid != null ? names.getOrDefault(ownerUuid, player.getName()) : player.getName();
                    proto = createProtectionCoreItem(idx, ownerUuid, ownerName, lang);
                }
            } else if (pdc.has(fuelKey, org.bukkit.persistence.PersistentDataType.INTEGER)) {
                Integer tier = pdc.get(fuelKey, org.bukkit.persistence.PersistentDataType.INTEGER);
                if (tier != null && tier >= 1 && tier <= 4) {
                    proto = createFuelCrystalItem(tier, lang);
                }
            } else if (pdc.has(pickKey, org.bukkit.persistence.PersistentDataType.INTEGER)) {
                Integer tier = pdc.get(pickKey, org.bukkit.persistence.PersistentDataType.INTEGER);
                if (tier != null && tier >= 1 && tier <= 4) {
                    proto = createProspectorPickaxeItem(tier, lang);
                }
            } else if (pdc.has(chargeKey, org.bukkit.persistence.PersistentDataType.BYTE)) {
                proto = createBreachChargeItem(1, lang);
            } else if (pdc.has(tntKey, org.bukkit.persistence.PersistentDataType.BYTE)) {
                proto = createRaidTntItem(1, lang);
            }
            if (proto != null && proto.hasItemMeta()) {
                ItemMeta protoMeta = proto.getItemMeta();
                meta.displayName(protoMeta.displayName());
                meta.lore(protoMeta.lore());
                item.setItemMeta(meta);
                changed = true;
            }
        }
        if (changed) {
            player.updateInventory();
        }
    }

    private void langCommand(Player player, String[] args) {
        if (args.length == 0) {
            String cur = getPlayerLang(player);
            player.sendMessage(Component.text(tr(player, "[Язык] Текущий язык сервера: ", "[Language] Current server language: "), NamedTextColor.AQUA)
                .append(Component.text("en".equals(cur) ? "English (EN)" : "Русский (RU)", NamedTextColor.WHITE, TextDecoration.BOLD)));
            Component switcher = Component.text(tr(player, "Переключить: ", "Switch: "), NamedTextColor.GRAY)
                .append(Component.text("[Русский (RU)] ", "ru".equals(cur) ? NamedTextColor.YELLOW : NamedTextColor.AQUA, TextDecoration.BOLD)
                    .clickEvent(ClickEvent.runCommand("/lang ru"))
                    .hoverEvent(HoverEvent.showText(Component.text("Включить русский язык", NamedTextColor.AQUA))))
                .append(Component.text("[English (EN)]", "en".equals(cur) ? NamedTextColor.YELLOW : NamedTextColor.AQUA, TextDecoration.BOLD)
                    .clickEvent(ClickEvent.runCommand("/lang en"))
                    .hoverEvent(HoverEvent.showText(Component.text("Switch server messages to English", NamedTextColor.AQUA))));
            player.sendMessage(switcher);
            return;
        }
        String choice = args[0].trim().toLowerCase(Locale.ROOT);
        if (!choice.equals("ru") && !choice.equals("en")) {
            player.sendMessage(tr(player,
                "§c[Язык] Использование: /lang [ru|en]",
                "§c[Language] Usage: /lang [ru|en]"));
            return;
        }
        playerLanguage.put(player.getUniqueId(), choice);
        if (playerLangKey != null) {
            player.getPersistentDataContainer().set(playerLangKey, org.bukkit.persistence.PersistentDataType.STRING, choice);
        }
        if (!scoreboardDisabled.contains(player.getUniqueId())) {
            updatePlayerAeroScoreboard(player, net.kyori.adventure.text.minimessage.MiniMessage.miniMessage());
        }
        refreshCustomItemsForPlayer(player);
        refreshLocalizedHologramsForPlayer(player);
        if (localeSetUrl != null && !localeSetUrl.isBlank() && serviceToken != null && !serviceToken.isBlank()) {
            String payload = "{\"uuid\":\"" + jsonEscape(player.getUniqueId().toString()) + "\",\"locale\":\"" + choice + "\"}";
            getServer().getScheduler().runTaskAsynchronously(this, () -> post(localeSetUrl, payload, requestTimeout));
        }
        if ("en".equals(choice)) {
            player.sendMessage("§b[Language] §aServer language set to §fEnglish (EN)§a.");
        } else {
            player.sendMessage("§b[Язык] §aЯзык сервера установлен: §fРусский (RU)§a.");
        }
        player.playSound(player.getLocation(), Sound.BLOCK_NOTE_BLOCK_CHIME, 0.7f, 1.35f);
    }

    private void sendHelpWelcomeTip(Player player) {
        if (!isEnabled() || player == null || !player.isOnline()) return;
        Component tip = Component.text(tr(player, "[Гайд Oasis] ", "[Oasis Guide] "), NamedTextColor.AQUA, TextDecoration.BOLD)
                .append(Component.text(tr(player, "Новичок или нужна подсказка? Нажмите ", "New here or need a refresher? Click "), NamedTextColor.GRAY))
                .append(Component.text("/help", NamedTextColor.WHITE, TextDecoration.UNDERLINED)
                        .clickEvent(ClickEvent.runCommand("/help"))
                        .hoverEvent(HoverEvent.showText(Component.text(
                                tr(player, "Открыть интерактивный гайд сервера", "Open the interactive server guide"),
                                NamedTextColor.AQUA))))
                .append(Component.text(tr(player, ", а язык меняется через ", " — or switch language with "), NamedTextColor.GRAY))
                .append(Component.text("/lang", NamedTextColor.WHITE, TextDecoration.UNDERLINED)
                        .clickEvent(ClickEvent.runCommand("/lang"))
                        .hoverEvent(HoverEvent.showText(Component.text(
                                tr(player, "Выбрать язык (RU / EN)", "Select language (RU / EN)"),
                                NamedTextColor.AQUA))));
        player.sendMessage(tip);
    }

    private Component helpTabButton(Player player, String label, String topic, boolean active) {
        Component base = active
                ? Component.text("[" + label + "] ", NamedTextColor.YELLOW, TextDecoration.BOLD)
                : Component.text("[" + label + "] ", NamedTextColor.AQUA);
        return base
                .clickEvent(ClickEvent.runCommand(topic == null ? "/help" : "/help " + topic))
                .hoverEvent(HoverEvent.showText(Component.text(
                        topic == null
                                ? tr(player, "Показать обзор", "Show overview")
                                : tr(player, "Открыть раздел: " + label, "Open " + label + " section"),
                        NamedTextColor.AQUA)));
    }

    private Component helpCmdLine(Player player, String cmd, String description, boolean runImmediately) {
        ClickEvent click = runImmediately
                ? ClickEvent.runCommand(cmd)
                : ClickEvent.suggestCommand(cmd + " ");
        String hint = runImmediately
                ? tr(player, "Нажмите, чтобы выполнить " + cmd, "Click to run " + cmd)
                : tr(player, "Нажмите, чтобы подставить " + cmd + " в чат", "Click to fill " + cmd + " in chat");
        return Component.text("  • ", NamedTextColor.DARK_AQUA)
                .append(Component.text(cmd, NamedTextColor.WHITE, TextDecoration.BOLD)
                        .clickEvent(click)
                        .hoverEvent(HoverEvent.showText(Component.text(hint, NamedTextColor.AQUA))))
                .append(Component.text(" — " + description, NamedTextColor.GRAY));
    }

    private void helpCommand(Player player, String[] args) {
        String topic = args.length == 0 ? "overview" : args[0].toLowerCase(Locale.ROOT);
        if (!List.of("overview", "basics", "travel", "spawn", "privates", "economy", "clans", "chat").contains(topic)) {
            player.sendMessage(Component.text(tr(player, "[Гайд Oasis] ", "[Oasis Guide] "), NamedTextColor.AQUA, TextDecoration.BOLD)
                    .append(Component.text(
                            tr(player,
                                    "Неизвестный раздел. Используйте: /help [basics|travel|spawn|privates|economy|clans|chat]",
                                    "Unknown section. Use: /help [basics|travel|spawn|privates|economy|clans|chat]"),
                            NamedTextColor.RED)));
            return;
        }

        boolean en = isEnglish(player);
        player.sendMessage(Component.text(""));
        player.sendMessage(Component.text("━━━ ", NamedTextColor.DARK_AQUA)
                .append(Component.text(en ? "Oasis Aero · Interactive Guide" : "Oasis Aero · Интерактивный гайд", NamedTextColor.AQUA, TextDecoration.BOLD))
                .append(Component.text(" ━━━", NamedTextColor.DARK_AQUA)));

        switch (topic) {
            case "basics" -> {
                player.sendMessage(Component.text(en ? "Basics · Account, Quests & Reports:" : "Основы · Аккаунт, квесты и репорты:", NamedTextColor.WHITE, TextDecoration.BOLD));
                player.sendMessage(helpCmdLine(player, "/website link", en ? "link Minecraft to your web account (up to 3)" : "привязать аккаунт к сайту по коду (до 3)", false));
                player.sendMessage(helpCmdLine(player, "/website email", en ? "privately view your linked website email" : "приватно узнать привязанную почту сайта", true));
                player.sendMessage(helpCmdLine(player, "/lang", en ? "switch server language & spawn holograms (RU / EN)" : "сменить язык сервера и голограмм (RU / EN)", true));
                player.sendMessage(helpCmdLine(player, "/quests", en ? "starter chapters & daily contracts for coins" : "стартовые главы и ежедневные квесты за монеты", true));
                player.sendMessage(helpCmdLine(player, "/services repair", en ? "repair iron/gold/diamond/netherite gear (3/day)" : "ремонт снаряжения (железо/золото/алмаз/незерит)", false));
                player.sendMessage(helpCmdLine(player, "/report", en ? "send bug/player report (synced with Web/Discord/TG)" : "жалоба/баг-репорт (сайт, Discord и Telegram)", false));
                player.sendMessage(helpCmdLine(player, "/report reply", en ? "reply to your latest report thread" : "ответить в ветку своего репорта", false));
                player.sendMessage(helpCmdLine(player, "/sb", en ? "toggle the Oasis Aero HUD sidebar" : "включить или скрыть HUD справа", true));
            }
            case "travel" -> {
                player.sendMessage(Component.text(en ? "Travel · Teleports & Shrek Portal:" : "Телепорты · RTP, спавн и портал Шрека:", NamedTextColor.WHITE, TextDecoration.BOLD));
                player.sendMessage(helpCmdLine(player, "/spawn", en ? "teleport to spawn (5s warmup, 1m cooldown)" : "на спавн (5с стоять, кулдаун 1м, блок в PvP)", true));
                player.sendMessage(helpCmdLine(player, "/back", en ? "return after /spawn while still at spawn" : "вернуться после /spawn, не покидая спавн", true));
                player.sendMessage(helpCmdLine(player, "/bed", en ? "teleport to bed/anchor (5s warmup, 1m cooldown)" : "к кровати/якорю (5с стоять, кулдаун 1м, блок в PvP)", true));
                player.sendMessage(helpCmdLine(player, "/rtp", en ? "random TP inside map (200-950, 1h cooldown)" : "случайный ТП по карте (200-950, кулдаун 1ч)", true));
                player.sendMessage(helpCmdLine(player, "/rtp far", en ? "random TP outside map (1100-4800, 1h shared CD)" : "дальний ТП за карту (1100-4800, общий КД 1ч)", true));
                player.sendMessage(Component.text(en
                        ? "  • Shrek Portal at spawn (-24,157,-3 → -19,158,3) launches /rtp far."
                        : "  • Портал Шрека на спавне (-24,157,-3 → -19,158,3) запускает /rtp far.", NamedTextColor.GRAY));
                player.sendMessage(Component.text(en
                        ? "  • All teleports require standing still for 5s and are blocked during 30s PvP combat."
                        : "  • Все ТП требуют стоять 5с на месте и блокируются в 30с PvP-бою.", NamedTextColor.GRAY));
            }
            case "spawn" -> {
                player.sendMessage(Component.text(en ? "Spawn, PvP Arena & Casino:" : "Спавн, PvP-арена и казино:", NamedTextColor.WHITE, TextDecoration.BOLD));
                player.sendMessage(Component.text(en
                        ? "  • Safe 200×200 zone: no fall damage, constant snow, keepInventory (no graves), no mobs."
                        : "  • Зона 200×200: без урона от падения, снег, keepInventory (без могил), без мобов.", NamedTextColor.GRAY));
                player.sendMessage(Component.text(en
                        ? "  • PvP combat (30s): BossBar timer; barrier knocks fighting players back outside spawn."
                        : "  • PvP-бой (30с): BossBar-таймер; барьер отталкивает бойцов от входа на спавн.", NamedTextColor.GRAY));
                player.sendMessage(Component.text(en
                        ? "  • Spawn PvP Arena (-62,150,-46 → -14,170,-14): enter/exit alerts & keepInventory."
                        : "  • PvP-арена (-62,150,-46 → -14,170,-14): уведомления входа/выхода и keepInventory.", NamedTextColor.GRAY));
                player.sendMessage(helpCmdLine(player, "/casino", en ? "Lucky Chest & Minesweeper inside spawn casino (or RMB machines)" : "Сундук удачи и Сапёр в казино на спавне (или ПКМ по автоматам)", true));
                player.sendMessage(Component.text(en
                        ? "  • NPCs: Auction, Pickaxes, Mail, Quests, Mine + Starter House."
                        : "  • NPC: Аукцион, Кирки, Почта, Квесты, Шахта + Стартовый домик.", NamedTextColor.GRAY));
            }
            case "privates" -> {
                player.sendMessage(Component.text(en ? "Privates · Cores, Fuel Mine & Raids:" : "Приваты · Ядра, шахта и рейды:", NamedTextColor.WHITE, TextDecoration.BOLD));
                player.sendMessage(helpCmdLine(player, "/ps buy", en ? "buy core (400 / 12,000 / 30,000 coins; infinite Y)" : "купить ядро (400 / 12 000 / 30 000; высота ∞)", true));
                player.sendMessage(helpCmdLine(player, "/ps gui", en ? "manage cores, members & fuel (up to 72h)" : "управление ядрами, участниками и топливом (до 72ч)", true));
                player.sendMessage(helpCmdLine(player, "/ps border", en ? "highlight your private zone perimeter" : "подсветить границы привата частицами", true));
                player.sendMessage(helpCmdLine(player, "/home", en ? "teleport to your placed & fueled core" : "телепорт к активному ядру привата", true));
                player.sendMessage(helpCmdLine(player, "/mine", en ? "5-min Fuel Mine (4h CD, returns to entry spot)" : "шахта топлива 5 мин (КД 4ч, возврат на точку входа)", true));
                player.sendMessage(helpCmdLine(player, "/minershop", en ? "Prospector Pickaxes (200/1.8k/9.5k/24k)" : "кирки старателя (200 / 1 800 / 9 500 / 24 000)", true));
                player.sendMessage(helpCmdLine(player, "/raid", en ? "Breach Charge (10,000) & Raid TNT (4,000)" : "Пробивной заряд (10 000) и Рейд-TNT (4 000)", true));
            }
            case "economy" -> {
                player.sendMessage(Component.text(en ? "Economy · Coins, Market, Mail & Casino:" : "Экономика · Монеты, рынок, почта и казино:", NamedTextColor.WHITE, TextDecoration.BOLD));
                player.sendMessage(helpCmdLine(player, "/bal", en ? "check your current coin balance" : "проверить текущий баланс монет", true));
                player.sendMessage(helpCmdLine(player, "/bank", en ? "open the Web Bank to deposit/withdraw coins" : "открыть Web-банк (вклад/вывод монет)", true));
                player.sendMessage(helpCmdLine(player, "/ah", en ? "browse & buy Marketplace listings (/market)" : "открыть аукцион / маркетплейс сервера", true));
                player.sendMessage(helpCmdLine(player, "/sell", en ? "list held item (/sell <price> [stack])" : "выставить предмет из руки (/sell <цена> [стак])", false));
                player.sendMessage(helpCmdLine(player, "/mail", en ? "open offline mail & web parcel deliveries" : "проверить и забрать посылки с сайта (/mail)", true));
                player.sendMessage(helpCmdLine(player, "/casino", en ? "roulette & minesweeper at spawn (10-100k bets)" : "рулетка и сапёр на спавне (ставки 10-100 000)", true));
            }
            case "clans" -> {
                player.sendMessage(Component.text(en ? "Clans · Factions, Diplomacy & Treasury:" : "Кланы · Фракции, дипломатия и казна:", NamedTextColor.WHITE, TextDecoration.BOLD));
                player.sendMessage(helpCmdLine(player, "/clan create", en ? "found a clan (/clan create <tag> <name>)" : "создать клан (/clan create <тег> <название>)", false));
                player.sendMessage(helpCmdLine(player, "/clan invite", en ? "invite an online player (/clan invite <player>)" : "пригласить игрока (/clan invite <ник>)", false));
                player.sendMessage(helpCmdLine(player, "/clan home", en ? "teleport to clan base (/clan sethome to set)" : "телепорт на базу клана (/clan sethome)", true));
                player.sendMessage(helpCmdLine(player, "/clan bank", en ? "deposit/view clan treasury" : "открыть/пополнить казну клана", true));
                player.sendMessage(helpCmdLine(player, "/clan info", en ? "view members, allies & enemies" : "состав клана, союзники и враги", true));
            }
            case "chat" -> {
                player.sendMessage(Component.text(en ? "Chat · Web, Discord & Telegram Bridge:" : "Чат · Мост с сайтом, Discord и Telegram:", NamedTextColor.WHITE, TextDecoration.BOLD));
                player.sendMessage(helpCmdLine(player, "/tell", en ? "private DM to player or web user (/tell <name> <msg>)" : "ЛС игроку или на сайт (/tell <ник> <текст>)", false));
                player.sendMessage(helpCmdLine(player, "/r", en ? "reply to your latest DM (/r <msg>)" : "ответить на последнее ЛС (/r <текст>)", false));
                player.sendMessage(helpCmdLine(player, "/sb", en ? "toggle the sidebar scoreboard" : "переключить боковой HUD", true));
                player.sendMessage(Component.text(en
                        ? "  • Global chat bridges Game ↔ Web ↔ Discord ↔ Telegram. DMs stay private."
                        : "  • Общий чат связан: Игра ↔ Сайт ↔ Discord ↔ Telegram. ЛС приватны.", NamedTextColor.GRAY));
                if (!panelUrl.isBlank() && !panelUrl.contains("${")) {
                    player.sendMessage(Component.text(en ? "  • Web Panel, News & 3D Map: " : "  • Сайт, новости и 3D-карта: ", NamedTextColor.GRAY)
                            .append(Component.text(panelUrl, NamedTextColor.AQUA)));
                }
            }
            default -> {
                player.sendMessage(Component.text(en ? "Quick Start (click any highlighted command):" : "Быстрый старт (нажмите на любую команду):", NamedTextColor.WHITE, TextDecoration.BOLD));
                player.sendMessage(helpCmdLine(player, "/website link", en ? "1. Link your web account (stats, bank, mail, bots)" : "1. Привяжите аккаунт к сайту (банк, почта, боты)", false));
                player.sendMessage(helpCmdLine(player, "/quests", en ? "2. Complete starter quests for early coins" : "2. Выполните стартовые квесты для монет", true));
                player.sendMessage(helpCmdLine(player, "/ps buy", en ? "3. Claim a core (400c) & mine fuel in /mine" : "3. Купите ядро (400 монет) и добудьте топливо в /mine", true));
                player.sendMessage(helpCmdLine(player, "/rtp", en ? "4. Explore the world or jump in Shrek's mouth!" : "4. Исследуйте мир или прыгайте в рот Шреку!", true));
                player.sendMessage(helpCmdLine(player, "/ah", en ? "5. Trade on Marketplace & visit /casino at spawn" : "5. Торгуйте на рынке и заходите в /casino", true));
                player.sendMessage(helpCmdLine(player, "/lang", en ? "6. Switch personal language & holograms (RU/EN)" : "6. Выберите язык и голограммы (RU/EN)", true));
            }
        }

        Component nav = Component.text(en ? "Sections: " : "Разделы: ", NamedTextColor.DARK_GRAY)
                .append(helpTabButton(player, en ? "Overview" : "Обзор", null, "overview".equals(topic)))
                .append(helpTabButton(player, en ? "Basics" : "Основы", "basics", "basics".equals(topic)))
                .append(helpTabButton(player, en ? "Travel" : "ТП", "travel", "travel".equals(topic)))
                .append(helpTabButton(player, en ? "Spawn" : "Спавн", "spawn", "spawn".equals(topic)))
                .append(helpTabButton(player, en ? "Privates" : "Приваты", "privates", "privates".equals(topic)))
                .append(helpTabButton(player, en ? "Economy" : "Экон.", "economy", "economy".equals(topic)))
                .append(helpTabButton(player, en ? "Clans" : "Кланы", "clans", "clans".equals(topic)))
                .append(helpTabButton(player, en ? "Chat" : "Чат", "chat", "chat".equals(topic)));
        player.sendMessage(nav);
        player.playSound(player.getLocation(), Sound.BLOCK_NOTE_BLOCK_CHIME, 0.5f, 1.35f);
    }

    private void refreshBalanceForPlayerAsync(UUID uuid) {
        if (uuid == null || !isEnabled() || balanceUrl.isBlank()) return;
        getServer().getScheduler().runTaskAsynchronously(this, () -> {
            HttpResponse<String> response = post(balanceUrl, "{\"uuid\":\"" + uuid + "\"}", requestTimeout);
            if (response != null && response.statusCode() == 200) {
                try {
                    long coins = Long.parseLong(response.body().trim());
                    if (coins >= 0) {
                        cachedBalances.put(uuid, coins);
                    }
                } catch (NumberFormatException ignored) {}
            }
        });
    }

    private void refreshPlayerBalanceNow(UUID uuid) {
        if (!isEnabled() || balanceUrl.isBlank() || uuid == null) return;
        getServer().getScheduler().runTaskAsynchronously(this, () -> {
            HttpResponse<String> response = post(balanceUrl, "{\"uuid\":\"" + uuid + "\"}", requestTimeout);
            if (response != null && response.statusCode() == 200) {
                try {
                    long coins = Long.parseLong(response.body().trim());
                    if (coins >= 0) {
                        cachedBalances.put(uuid, coins);
                    }
                } catch (NumberFormatException ignored) {}
            }
        });
    }

    private void refreshScoreboardBalances() {
        if (!isEnabled() || balanceUrl.isBlank()) return;
        List<UUID> targets = new ArrayList<>();
        for (Player p : getServer().getOnlinePlayers()) {
            UUID uuid = p.getUniqueId();
            if (isAuthenticated(p) && !scoreboardDisabled.contains(uuid)) {
                targets.add(uuid);
            }
        }
        for (UUID uuid : targets) {
            if (!isEnabled()) return;
            HttpResponse<String> response = post(balanceUrl, "{\"uuid\":\"" + uuid + "\"}", requestTimeout);
            if (response != null && response.statusCode() == 200) {
                try {
                    long coins = Long.parseLong(response.body().trim());
                    if (coins >= 0) {
                        cachedBalances.put(uuid, coins);
                    }
                } catch (NumberFormatException ignored) {}
            }
        }
    }

    private void updateAeroScoreboards() {
        if (!isEnabled()) return;
        scoreboardTick++;
        var players = getServer().getOnlinePlayers();
        if (players.isEmpty()) {
            cachedOnlineAuthUuids = List.of();
            return;
        }
        List<String> onlineAuth = new ArrayList<>();
        net.kyori.adventure.text.minimessage.MiniMessage mm = net.kyori.adventure.text.minimessage.MiniMessage.miniMessage();
        var mgr = getServer().getScoreboardManager();
        if (mgr != null) {
            syncNametagPrefixes(mgr.getMainScoreboard(), players, mm);
        }
        for (Player p : players) {
            UUID uuid = p.getUniqueId();
            if (!isAuthenticated(p)) {
                if (playerScoreboards.remove(uuid) != null && mgr != null) {
                    p.setScoreboard(mgr.getMainScoreboard());
                }
                continue;
            }
            onlineAuth.add(uuid.toString());
            if (scoreboardDisabled.contains(uuid)) {
                if (playerScoreboards.remove(uuid) != null && mgr != null) {
                    p.setScoreboard(mgr.getMainScoreboard());
                }
                continue;
            }
            updatePlayerAeroScoreboard(p, mm);
            org.bukkit.scoreboard.Scoreboard pBoard = playerScoreboards.get(uuid);
            if (pBoard != null) {
                syncNametagPrefixes(pBoard, players, mm);
            }
        }
        cachedOnlineAuthUuids = List.copyOf(onlineAuth);
    }

    private void syncNametagPrefixes(
            org.bukkit.scoreboard.Scoreboard board,
            java.util.Collection<? extends Player> onlinePlayers,
            net.kyori.adventure.text.minimessage.MiniMessage mm) {
        if (board == null) return;
        for (Player target : onlinePlayers) {
            String teamName = "pfx_" + Integer.toHexString(target.getUniqueId().hashCode());
            PlayerPrefixInfo pfx = playerPrefixes.get(target.getName().toLowerCase(Locale.ROOT));
            org.bukkit.scoreboard.Team team = board.getTeam(teamName);
            if (pfx == null || pfx.prefix() == null || pfx.prefix().isBlank()) {
                if (team != null) {
                    team.removeEntry(target.getName());
                    team.prefix(Component.empty());
                }
                continue;
            }
            if (team == null) {
                team = board.registerNewTeam(teamName);
            }
            String safePrefix = pfx.prefix().replace("<", "").replace(">", "");
            String safeColor = (pfx.color() != null && pfx.color().matches("^#[0-9a-fA-F]{6}$")) ? pfx.color() : "#38bdf8";
            team.prefix(mm.deserialize("<color:" + safeColor + "><bold>" + safePrefix + "</bold></color> "));
            if (!team.hasEntry(target.getName())) {
                team.addEntry(target.getName());
            }
        }
    }

    private static final String[] SCOREBOARD_ENTRIES = {
        "§0§r", "§1§r", "§2§r", "§3§r", "§4§r", "§5§r", "§6§r", "§7§r", "§8§r", "§9§r", "§a§r", "§b§r"
    };

    private void updatePlayerAeroScoreboard(Player player, net.kyori.adventure.text.minimessage.MiniMessage mm) {
        var mgr = getServer().getScoreboardManager();
        if (mgr == null) return;
        UUID uuid = player.getUniqueId();

        org.bukkit.scoreboard.Scoreboard board = playerScoreboards.computeIfAbsent(uuid, k -> {
            org.bukkit.scoreboard.Scoreboard b = mgr.getNewScoreboard();
            org.bukkit.scoreboard.Objective obj = b.registerNewObjective(
                "oasis_aero",
                org.bukkit.scoreboard.Criteria.DUMMY,
                mm.deserialize("<gradient:#38bdf8:#2563eb><bold>✦ OASIS AERO ✦</bold></gradient>")
            );
            obj.setDisplaySlot(org.bukkit.scoreboard.DisplaySlot.SIDEBAR);
            obj.numberFormat(io.papermc.paper.scoreboard.numbers.NumberFormat.blank());
            for (int i = 0; i < SCOREBOARD_ENTRIES.length; i++) {
                org.bukkit.scoreboard.Team team = b.registerNewTeam("aero_" + i);
                team.addEntry(SCOREBOARD_ENTRIES[i]);
            }
            return b;
        });

        org.bukkit.scoreboard.Objective obj = board.getObjective("oasis_aero");
        if (obj == null) return;

        int cIdx1 = (int) (scoreboardTick % AERO_PALETTE.length);
        int cIdx2 = (int) ((scoreboardTick + 4) % AERO_PALETTE.length);
        String sparkL = SPARKLES[(int) (scoreboardTick % SPARKLES.length)];
        String sparkR = SPARKLES[(int) ((scoreboardTick + 4) % SPARKLES.length)];
        obj.displayName(mm.deserialize(
            "<gradient:" + AERO_PALETTE[cIdx1] + ":" + AERO_PALETTE[cIdx2] + "><bold>" + sparkL + " OASIS AERO " + sparkR + "</bold></gradient>"
        ));

        String divider = buildAeroDivider(scoreboardTick, 12);

        List<String> lines = new ArrayList<>(SCOREBOARD_ENTRIES.length);
        lines.add(divider);

        Long bal = cachedBalances.get(uuid);
        lines.add(bal != null
            ? "<color:#38bdf8>●</color> <color:#fde047><bold>" + ScoreboardRules.formatCoins(bal) + " ⛁</bold></color>"
            : "<color:#38bdf8>●</color> <color:#94a3b8>...</color>");

        String questHud = formatActiveQuestHud(player, isEnglish(player), 14);
        if (questHud != null) {
            lines.add("<color:#fbbf24>★</color> " + questHud);
        }

        long nowMs = System.currentTimeMillis();
        PvpCombatTag tag = pvpCombatTags.get(uuid);
        long pvpLeft = tag != null ? PvpCombatRules.remainingSecondsCeil(tag.expiresAtMs, nowMs) : 0L;
        if (pvpLeft > 0) {
            lines.add("<color:#f87171>⚔ PvP:</color> <color:#fca5a5><bold>" + ScoreboardRules.formatCooldown(pvpLeft) + "</bold></color>");
        }

        long tpUntil = teleportCooldowns.getOrDefault(uuid, 0L);
        long tpLeft = tpUntil > nowMs ? (tpUntil - nowMs + 999L) / 1000L : 0L;
        if (tpLeft > 0) {
            lines.add(tr(player,
                "<color:#fbbf24>✦ ТП:</color> <color:#fde68a><bold>" + ScoreboardRules.formatCooldown(tpLeft) + "</bold></color>",
                "<color:#fbbf24>✦ TP:</color> <color:#fde68a><bold>" + ScoreboardRules.formatCooldown(tpLeft) + "</bold></color>"));
        }

        int pearlTicks = player.getCooldown(Material.ENDER_PEARL);
        long pearlSec = pearlTicks > 0 ? (pearlTicks + 19L) / 20L : 0L;
        if (pearlSec > 0) {
            lines.add(tr(player,
                "<color:#c084fc>◎ Пёрл:</color> <color:#e9d5ff><bold>" + ScoreboardRules.formatCooldown(pearlSec) + "</bold></color>",
                "<color:#c084fc>◎ Pearl:</color> <color:#e9d5ff><bold>" + ScoreboardRules.formatCooldown(pearlSec) + "</bold></color>"));
        }

        Long mineExp = activeMineExpeditions.get(uuid);
        long mineLeft = mineExp != null && mineExp > nowMs ? (mineExp - nowMs + 999L) / 1000L : 0L;
        if (mineLeft > 0) {
            lines.add(tr(player,
                "<color:#38bdf8>⛏ Шахта:</color> <color:#7dd3fc><bold>" + ExpeditionRules.formatDuration(mineLeft) + "</bold></color>",
                "<color:#38bdf8>⛏ Mine:</color> <color:#7dd3fc><bold>" + ExpeditionRules.formatDuration(mineLeft) + "</bold></color>"));
        }

        PlacedPrivateBlock zone = getProtectingBlock(player.getLocation());
        if (zone != null) {
            String ownerShort = ScoreboardRules.truncateOwner(zone.ownerName, 12);
            if (canAccessZone(uuid, zone)) {
                lines.add("<color:#4ade80>🛡</color> <color:#bbf7d0>" + ownerShort + "</color>");
            } else {
                lines.add("<color:#38bdf8>🛡</color> <color:#bae6fd>" + ownerShort + "</color>");
            }
        } else {
            lines.add(tr(player, "<color:#94a3b8>○ Дикие</color>", "<color:#94a3b8>○ Wilderness</color>"));
        }

        int online = getServer().getOnlinePlayers().size();
        int ping = player.getPing();
        String pingColor = ping < 60 ? "#4ade80" : (ping < 130 ? "#facc15" : "#f87171");
        lines.add("<color:#4ade80>●</color> <color:#38bdf8>" + online + "</color> <color:#475569>·</color> <color:" + pingColor + ">" + ping + (isEnglish(player) ? "ms" : "мс") + "</color>");

        lines.add(divider);
        lines.add(tr(player, "<gradient:#bae6fd:#38bdf8>/sb — скрыть</gradient>", "<gradient:#bae6fd:#38bdf8>/sb — hide HUD</gradient>"));

        int activeCount = Math.min(lines.size(), SCOREBOARD_ENTRIES.length);
        for (int i = 0; i < SCOREBOARD_ENTRIES.length; i++) {
            String entry = SCOREBOARD_ENTRIES[i];
            if (i < activeCount) {
                org.bukkit.scoreboard.Team team = board.getTeam("aero_" + i);
                if (team != null) {
                    team.prefix(mm.deserialize(lines.get(i)));
                }
                obj.getScore(entry).setScore(activeCount - i);
            } else {
                board.resetScores(entry);
            }
        }
        if (player.getScoreboard() != board) {
            player.setScoreboard(board);
        }
    }

    private void reclaimPrivateBlocks(Player player) {
        UUID uuid = player.getUniqueId();
        boolean en = isEnglish(player);
        player.sendMessage(en
            ? "[Private] Checking your purchased private blocks..."
            : "§b[Приват] §7Проверяем купленные приватные блоки...");
        getServer().getScheduler().runTaskAsynchronously(this, () -> {
            var response = get(internalBase + "/private/list?uuid=" + uuid, requestTimeout);
            getServer().getScheduler().runTask(this, () -> {
                if (response == null || response.statusCode() != 200) {
                    player.sendMessage(tr(player,
                        "§c[Приват] Сервер недоступен. Попробуйте через секунду.",
                        "[Private] Cannot contact server right now. Try again shortly."));
                    return;
                }
                try {
                    var array = com.google.gson.JsonParser.parseString(response.body()).getAsJsonArray();
                    if (array.isEmpty()) {
                        player.sendMessage(tr(player,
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
                                var leftovers = player.getInventory().addItem(createProtectionCoreItem(blockIndex, uuid, player.getName(), getPlayerLang(player)));
                                if (!leftovers.isEmpty()) {
                                    for (ItemStack leftover : leftovers.values()) {
                                        player.getWorld().dropItemNaturally(player.getLocation(), leftover);
                                    }
                                }
                                reclaimed++;
                                player.sendMessage(isEnglish(player)
                                    ? String.format(Locale.ROOT, "§a[Private] Recovered your purchased Protection Core #%d for free!", blockIndex)
                                    : String.format(Locale.ROOT, "§a[Приват] Ядро привата №%d бесплатно восстановлено в инвентарь!", blockIndex));
                            } else {
                                player.sendMessage(isEnglish(player)
                                    ? String.format(Locale.ROOT, "§e[Private] Protection Core #%d is already in your inventory.", blockIndex)
                                    : String.format(Locale.ROOT, "§e[Приват] Ядро привата №%d уже лежит у вас в инвентаре.", blockIndex));
                            }
                        } else {
                            player.sendMessage(isEnglish(player)
                                ? String.format(Locale.ROOT, "§7[Private] Protection Core #%d is currently active at %s (%d, %d, %d).", blockIndex, worldName, x, y, z)
                                : String.format(Locale.ROOT, "§7[Приват] Ядро привата №%d сейчас установлено: %s (%d, %d, %d).", blockIndex, worldName, x, y, z));
                        }
                    }
                    if (reclaimed > 0) {
                        player.saveData();
                        player.playSound(player.getLocation(), org.bukkit.Sound.ENTITY_PLAYER_LEVELUP, 1.0f, 1.0f);
                    }
                } catch (Exception e) {
                    player.sendMessage(tr(player,
                        "§c[Приват] Ошибка чтения статуса приватных блоков.",
                        "[Private] Error reading your private block status."));
                }
            });
        });
    }

    private void openPsMenuGui(Player player) {
        UUID uuid = player.getUniqueId();
        player.sendMessage(tr(player,
            "§e[Приват] Открываем меню управления приватами...",
            "§e[Private] Opening protection manager..."));
        getServer().getScheduler().runTaskAsynchronously(this, () -> {
            var listResp = get(internalBase + "/private/list?uuid=" + uuid, requestTimeout);
            long coins = 0L;
            var balResp = post(internalBase + "/balance", "{\"uuid\":\"" + uuid + "\"}", requestTimeout);
            if (balResp != null && balResp.statusCode() == 200) {
                coins = parseBalanceCoins(balResp.body());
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
                boolean en = isEnglish(player);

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
                                    lore.add(Component.text(en ? "§a§l▶ Click to Fast-Travel §7(25 coins)" : "§a§l▶ Нажмите для телепорта §7(25 монет)"));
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
                                        ? (en ? "§cInsufficient coins (1,000c reserve required)" : "§cНедостаточно монет (нужен резерв 1 000 монет)")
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
                            Component.text("§7Fast-travel fee: §e25 coins"),
                            Component.text("§7Minimum required reserve: §e1,000 coins")
                        )
                        : List.of(
                            Component.text(String.format(Locale.ROOT, "§7Доступно: §6%,d монет", finalCoins)),
                            Component.text("§7Стоимость телепорта: §e25 монет"),
                            Component.text("§7Неснижаемый резерв: §e1 000 монет")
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

    private void handlePsMenuClick(Player player, PsMenuHolder holder, int slot) {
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
                    player.sendMessage(tr(player,
                        "§e[Приват] Ядро №" + targetIdx + " уже лежит в вашем инвентаре! Поставьте его на землю.",
                        "§e[Private] Protection Core #" + targetIdx + " is already in your inventory! Place it on the ground."));
                } else {
                    player.closeInventory();
                    player.getInventory().addItem(createProtectionCoreItem(targetIdx, player.getUniqueId(), player.getName(), getPlayerLang(player)));
                    player.playSound(player.getLocation(), Sound.ENTITY_PLAYER_LEVELUP, 1.0f, 1.0f);
                    player.sendMessage(isEnglish(player)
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
                player.sendMessage(tr(player,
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
        boolean en = isEnglish(player);
        if (args[0].equalsIgnoreCase("help")) {
            if (en) {
                player.sendMessage("§6=== Private Block System ===");
                player.sendMessage("§e/ps buy §7— Buy next private block (1/3: 400c, 2/3: 18k, 3/3: 55k)");
                player.sendMessage("§e/ps tp [1|2|3] §7— Fast travel to your placed & fueled core (25c, 3s warmup)");
                player.sendMessage("§e/home [1|2|3] §7— Quick alias for /ps tp");
                player.sendMessage("§e/ps claim §7— Recover any destroyed or lost private blocks for free");
                player.sendMessage("§e/ps list §7— List all your owned private blocks and status");
                player.sendMessage("§e/ps add <player> §7— Add a trusted friend to current private block");
                player.sendMessage("§e/ps remove <player> §7— Remove friend from current private block");
                player.sendMessage("§e/ps info §7— View details of the private block where you stand");
                player.sendMessage("§e/ps raid §7— Base raiding rules and breach charges");
            } else {
                player.sendMessage("§6=== Система приватов ===");
                player.sendMessage("§e/ps buy §7— Купить Ядро привата (1/3: 400, 2/3: 18к, 3/3: 55к монет)");
                player.sendMessage("§e/ps tp [1|2|3] §7— Телепорт к активному ядру (25 монет, задержка 3 с)");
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
            raidCommand(player, java.util.Arrays.copyOfRange(args, 1, args.length));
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
                    boolean isEn = isEnglish(player);
                    if (listResp != null && listResp.statusCode() == 200) {
                        try {
                            var array = com.google.gson.JsonParser.parseString(listResp.body()).getAsJsonArray();
                            for (var elem : array) {
                                var obj = elem.getAsJsonObject();
                                int idx = obj.get("block_index").getAsInt();
                                boolean placed = obj.get("placed").getAsBoolean();
                                if (!placed && !hasCoreItemInInventory(player, idx)) {
                                    var leftovers = player.getInventory().addItem(createProtectionCoreItem(idx, uuid, username, getPlayerLang(player)));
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

                    getServer().getScheduler().runTaskAsynchronously(this, () -> {
                        var response = post(internalBase + "/private/buy",
                            "{\"uuid\":\"" + uuid + "\",\"username\":\"" + jsonEscape(username) + "\"}", requestTimeout);
                        getServer().getScheduler().runTask(this, () -> {
                            boolean nowEn = isEnglish(player);
                            if (response == null) {
                                player.sendMessage(nowEn ? "[Private] Server did not respond. No coins charged." : "§c[Приват] Сервер не ответил. Монеты не списаны.");
                                return;
                            }
                            if (response.statusCode() == 200) {
                                try {
                                    var json = com.google.gson.JsonParser.parseString(response.body()).getAsJsonObject();
                                    int blockIndex = json.get("block_index").getAsInt();
                                    long price = json.get("price").getAsLong();
                                    String newCoreId = json.has("id") ? json.get("id").getAsString() : UUID.randomUUID().toString();
                                    ownedPrivateBlocks.put(
                                        uuid + ":" + blockIndex,
                                        new OwnedPrivateMeta(
                                            newCoreId, uuid, username, blockIndex, false,
                                            "", 0, 0, 0, 8, 1, 0L, 0L, 0L, 0L, List.of()
                                        )
                                    );
                                    privateOwnershipLoaded = true;
                                    ItemStack core = createProtectionCoreItem(blockIndex, uuid, username, getPlayerLang(player));
                                    var leftovers = player.getInventory().addItem(core);
                                    for (ItemStack leftover : leftovers.values()) {
                                        player.getWorld().dropItemNaturally(player.getLocation(), leftover);
                                    }
                                    player.saveData();
                                    player.playSound(player.getLocation(), org.bukkit.Sound.ENTITY_PLAYER_LEVELUP, 1.0f, 1.0f);
                                    player.sendMessage(nowEn
                                        ? String.format(Locale.ROOT, "§a[Private] Purchased Private Block #%d for %,d coins! Place it to establish your zone.", blockIndex, price)
                                        : String.format(Locale.ROOT, "§a[Приват] Куплено Ядро привата №%d за %,d монет! Поставьте его на землю для создания зоны.", blockIndex, price));
                                } catch (Exception e) {
                                    player.sendMessage(nowEn ? "[Private] Error reading purchase response." : "§c[Приват] Ошибка чтения ответа сервера.");
                                }
                            } else if (response.statusCode() == 409) {
                                player.sendMessage(nowEn ? "[Private] You already own the maximum of 3 private blocks!" : "§e[Приват] Вы уже владеете максимумом из 3 ядер привата!");
                            } else if (response.statusCode() == 402) {
                                player.sendMessage(nowEn ? "[Private] Insufficient coins! Keep at least 1,000 coins in reserve." : "§c[Приват] Недостаточно монет! Необходим неснижаемый резерв 1 000 монет.");
                            } else {
                                player.sendMessage(nowEn
                                    ? "[Private] Cannot purchase private block at this time (" + response.statusCode() + ")."
                                    : "§c[Приват] Не удалось купить Ядро привата (" + response.statusCode() + ").");
                            }
                        });
                    });
                });
            });
            return;
        }
        if (args[0].equalsIgnoreCase("list")) {
            UUID uuid = player.getUniqueId();
            getServer().getScheduler().runTaskAsynchronously(this, () -> {
                var response = get(internalBase + "/private/list?uuid=" + uuid, requestTimeout);
                getServer().getScheduler().runTask(this, () -> {
                    boolean nowEn = isEnglish(player);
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
                                            ? String.format(Locale.ROOT, "  §7↳ Type §e/ps tp %d §7or §e/home %d §7to fast-travel (25 coins)", i, i)
                                            : String.format(Locale.ROOT, "  §7↳ Телепорт: §e/ps tp %d §7или §e/home %d §7(25 монет)", i, i));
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
                target.sendMessage(tr(target,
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
                    player.sendMessage(tr(player,
                        "§c[Приват] Номер ядра должен быть 1, 2 или 3.",
                        "§c[Private] Core index must be 1, 2, or 3."));
                    return;
                }
            } catch (NumberFormatException e) {
                player.sendMessage(tr(player,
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
            player.sendMessage(tr(player,
                "§c[Приват] В этом мире нет установленного Ядра привата. Купите и поставьте: /ps buy.",
                "§c[Private] No placed Protection Core found in this world. Buy & place one with /ps buy."));
            return;
        }
        if (!pb.world.equals(worldName)) {
            player.sendMessage(tr(player,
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
            tr(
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
        boolean en = isEnglish(player);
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

        if (isInPvpCombat(player)) {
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
            ? String.format(Locale.ROOT, "§e[Private] Fast traveling to Protection Core #%d in 3 seconds... Do not move! (Cost: 25 coins)", targetIndex)
            : String.format(Locale.ROOT, "§e[Приват] Телепорт к Ядру привата №%d через 3 секунды... Не двигайтесь! (Цена: 25 монет)", targetIndex));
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
                    executeTeleportAsync(player, targetIndex, landingLoc);
                }
            }
        }.runTaskTimer(this, 5L, 5L);

        activeTeleportWarmups.put(player.getUniqueId(), warmupTask);
    }

    private void sendMailNotification(Player player, int count) {
        Component msg = Component.text(tr(player,
            "§b[Почта] §fУ вас есть непрочитанные посылки (" + count + "). ",
            "§b[Mail] §fYou have " + count + " pending parcel(s). "))
            .append(Component.text(tr(player, "[Открыть почту]", "[Open Mail]"), NamedTextColor.GREEN, TextDecoration.BOLD)
                .clickEvent(ClickEvent.runCommand("/mail"))
                .hoverEvent(HoverEvent.showText(Component.text(tr(player, "Нажмите, чтобы открыть /mail", "Click to open /mail")))));
        player.sendMessage(msg);
        player.playSound(player.getLocation(), Sound.ENTITY_EXPERIENCE_ORB_PICKUP, 1.0f, 1.2f);
    }

    private void pollMailNotifications() {
        if (!isEnabled()) return;
        for (Player p : getServer().getOnlinePlayers()) {
            if (!isAuthenticated(p)) continue;
            UUID uuid = p.getUniqueId();
            var resp = post(internalBase + "/mail/pending", "{\"uuid\":\"" + uuid + "\"}", requestTimeout);
            if (resp != null && resp.statusCode() == 200) {
                try {
                    var root = com.google.gson.JsonParser.parseString(resp.body());
                    int count;
                    if (root.isJsonArray()) {
                        count = root.getAsJsonArray().size();
                    } else {
                        var obj = root.getAsJsonObject();
                        count = obj.has("count") && !obj.get("count").isJsonNull()
                            ? obj.get("count").getAsInt()
                            : (obj.has("parcels") && obj.get("parcels").isJsonArray() ? obj.getAsJsonArray("parcels").size() : 0);
                    }
                    Integer prev = lastKnownPendingMailCount.put(uuid, count);
                    if (count > 0 && (prev == null || count > prev)) {
                        getServer().getScheduler().runTask(this, () -> {
                            if (p.isOnline()) sendMailNotification(p, count);
                        });
                    }
                } catch (Exception ignored) {}
            }
        }
    }

    private void mailCommand(Player player) {
        UUID uuid = player.getUniqueId();
        player.sendMessage(tr(player, "§7[Почта] Загрузка посылок...", "§7[Mail] Loading parcels..."));
        getServer().getScheduler().runTaskAsynchronously(this, () -> {
            var resp = post(internalBase + "/mail/pending", "{\"uuid\":\"" + uuid + "\"}", requestTimeout);
            getServer().getScheduler().runTask(this, () -> {
                if (!player.isOnline()) return;
                if (resp == null || resp.statusCode() != 200) {
                    player.sendMessage(tr(player, "§c[Почта] Не удалось загрузить посылки.", "§c[Mail] Failed to load parcels."));
                    return;
                }
                try {
                    var root = com.google.gson.JsonParser.parseString(resp.body());
                    com.google.gson.JsonArray arr;
                    if (root.isJsonArray()) {
                        arr = root.getAsJsonArray();
                    } else if (root.isJsonObject() && root.getAsJsonObject().has("parcels") && root.getAsJsonObject().get("parcels").isJsonArray()) {
                        arr = root.getAsJsonObject().getAsJsonArray("parcels");
                    } else {
                        arr = new com.google.gson.JsonArray();
                    }
                    lastKnownPendingMailCount.put(uuid, arr.size());
                    if (arr.isEmpty()) {
                        player.sendMessage(tr(player, "§e[Почта] У вас нет ожидающих посылок.", "§e[Mail] You have no pending parcels."));
                        return;
                    }
                    var inv = getServer().createInventory(null, 54, Component.text(MAIL_GUI_TITLE));
                    NamespacedKey parcelKey = new NamespacedKey(this, "mail_parcel_id");
                    int slot = 0;
                    for (var elem : arr) {
                        if (slot >= 45) break;
                        var obj = elem.getAsJsonObject();
                        String id = obj.get("id").getAsString();
                        String sender = obj.has("sender_username") && !obj.get("sender_username").isJsonNull()
                            ? obj.get("sender_username").getAsString() : "Server";
                        String message = obj.has("message") && !obj.get("message").isJsonNull()
                            ? obj.get("message").getAsString() : "";
                        int qty = obj.has("quantity") && !obj.get("quantity").isJsonNull() ? obj.get("quantity").getAsInt() : 1;

                        ItemStack icon = new ItemStack(Material.CHEST);
                        var meta = icon.getItemMeta();
                        meta.displayName(Component.text("§eПосылка от " + sender));
                        List<Component> lore = new ArrayList<>();
                        lore.add(Component.text("§7Количество: §f" + qty));
                        if (!message.isBlank()) {
                            lore.add(Component.text("§7Сообщение: §f" + message));
                        }
                        lore.add(Component.text("§aНажмите, чтобы забрать"));
                        meta.lore(lore);
                        meta.getPersistentDataContainer().set(parcelKey, org.bukkit.persistence.PersistentDataType.STRING, id);
                        icon.setItemMeta(meta);
                        inv.setItem(slot++, icon);
                    }
                    ItemStack claimAll = new ItemStack(Material.EMERALD_BLOCK);
                    var allMeta = claimAll.getItemMeta();
                    allMeta.displayName(Component.text("§a§lЗабрать все посылки"));
                    allMeta.getPersistentDataContainer().set(parcelKey, org.bukkit.persistence.PersistentDataType.STRING, "__ALL__");
                    claimAll.setItemMeta(allMeta);
                    inv.setItem(49, claimAll);
                    player.openInventory(inv);
                } catch (Exception e) {
                    player.sendMessage(tr(player, "§c[Почта] Ошибка при открытии почты.", "§c[Mail] Error opening mailbox."));
                }
            });
        });
    }

    @EventHandler(priority = EventPriority.HIGH)
    public void onMailGuiClick(InventoryClickEvent event) {
        if (!(event.getWhoClicked() instanceof Player player)) return;
        if (!event.getView().title().equals(Component.text(MAIL_GUI_TITLE))) return;
        event.setCancelled(true);
        ItemStack clicked = event.getCurrentItem();
        if (clicked == null || clicked.getType().isAir() || !clicked.hasItemMeta()) return;
        NamespacedKey parcelKey = new NamespacedKey(this, "mail_parcel_id");
        String parcelId = clicked.getItemMeta().getPersistentDataContainer().get(parcelKey, org.bukkit.persistence.PersistentDataType.STRING);
        if (parcelId == null || parcelId.isBlank()) return;

        player.closeInventory();
        UUID uuid = player.getUniqueId();
        String payload = "__ALL__".equals(parcelId)
            ? "{\"uuid\":\"" + uuid + "\"}"
            : "{\"uuid\":\"" + uuid + "\",\"parcel_id\":\"" + parcelId + "\"}";

        getServer().getScheduler().runTaskAsynchronously(this, () -> {
            var resp = post(internalBase + "/mail/claim", payload, requestTimeout);
            getServer().getScheduler().runTask(this, () -> {
                if (!player.isOnline()) return;
                if (resp == null || resp.statusCode() != 200) {
                    player.sendMessage(tr(player, "§c[Почта] Не удалось забрать посылку.", "§c[Mail] Failed to claim parcel."));
                    return;
                }
                try {
                    var arr = com.google.gson.JsonParser.parseString(resp.body()).getAsJsonArray();
                    if (arr.isEmpty()) {
                        player.sendMessage(tr(player, "§e[Почта] Посылка уже забрана.", "§e[Mail] Parcel already claimed."));
                        return;
                    }
                    int delivered = 0;
                    for (var elem : arr) {
                        var obj = elem.getAsJsonObject();
                        if (obj.has("item_bytes") && !obj.get("item_bytes").isJsonNull()) {
                            String b64 = obj.get("item_bytes").getAsString();
                            ItemStack item = ItemStack.deserializeBytes(java.util.Base64.getDecoder().decode(b64));
                            if (item != null) {
                                var leftovers = player.getInventory().addItem(item);
                                for (ItemStack left : leftovers.values()) {
                                    player.getWorld().dropItemNaturally(player.getLocation(), left);
                                }
                                delivered++;
                            }
                        }
                    }
                    player.playSound(player.getLocation(), Sound.ENTITY_PLAYER_LEVELUP, 1.0f, 1.2f);
                    player.sendMessage(tr(player,
                        "§a[Почта] Получено посылок: " + Math.max(1, delivered) + ".",
                        "§a[Mail] Claimed " + Math.max(1, delivered) + " parcel(s)."));
                    lastKnownPendingMailCount.remove(uuid);
                } catch (Exception e) {
                    player.sendMessage(tr(player, "§c[Почта] Ошибка при выдаче предметов.", "§c[Mail] Error delivering items."));
                }
            });
        });
    }

    private void cancelTeleportWarmup(Player player, String reason) {
        org.bukkit.scheduler.BukkitTask task = activeTeleportWarmups.remove(player.getUniqueId());
        if (task != null) {
            task.cancel();
            player.sendMessage(tr(player, "§c[Приват] ", "§c[Private] ") + reason);
            player.playSound(player.getLocation(), Sound.ENTITY_ITEM_BREAK, 1.0f, 0.8f);
        }
    }

    private void executeTeleportAsync(Player player, int targetIndex, Location targetLoc) {
        UUID uuid = player.getUniqueId();
        String username = player.getName();
        player.sendMessage(tr(player,
            "§b[Приват] §7Подтверждаем телепорт на сервере...",
            "[Private] Confirming fast travel with economy ledger..."));

        getServer().getScheduler().runTaskAsynchronously(this, () -> {
            String payload = "{\"uuid\":\"" + uuid + "\",\"username\":\"" + jsonEscape(username) + "\",\"block_index\":" + targetIndex + "}";
            var response = post(internalBase + "/private/teleport", payload, requestTimeout);

            getServer().getScheduler().runTask(this, () -> {
                if (!player.isOnline()) {
                    return;
                }
                boolean en = isEnglish(player);
                if (response == null) {
                    player.sendMessage(en ? "§c[Private] Server did not respond. No coins charged." : "§c[Приват] Сервер не ответил. Монеты не списаны.");
                    return;
                }
                if (response.statusCode() == 200) {
                    try {
                        var json = com.google.gson.JsonParser.parseString(response.body()).getAsJsonObject();
                        long price = json.get("price").getAsLong();
                        long remaining = json.get("remaining_coins").getAsLong();

                        player.teleport(targetLoc);
                        targetLoc.getWorld().spawnParticle(Particle.REVERSE_PORTAL, targetLoc.clone().add(0, 1.0, 0), 50, 0.4, 0.8, 0.4, 0.1);
                        player.playSound(targetLoc, Sound.ENTITY_ENDERMAN_TELEPORT, 1.0f, 1.0f);
                        teleportCooldowns.put(uuid, System.currentTimeMillis() + 30_000L);

                        player.sendMessage(en
                            ? String.format(Locale.ROOT, "§a[Private] Successfully fast-traveled to Protection Core #%d! (-%,d coins, %,d coins remaining)", targetIndex, price, remaining)
                            : String.format(Locale.ROOT, "§a[Приват] Вы телепортировались к Ядру привата №%d! (-%,d монет, осталось: %,d монет)", targetIndex, price, remaining));
                    } catch (Exception e) {
                        player.sendMessage(en ? "§c[Private] Error processing teleport response." : "§c[Приват] Ошибка обработки телепортации.");
                    }
                } else if (response.statusCode() == 402) {
                    player.sendMessage(en
                        ? "§c[Private] Fast travel failed: Insufficient coins! Fast travel costs 25 coins with 1,000 coins protected reserve."
                        : "§c[Приват] Недостаточно монет! Телепорт стоит 25 монет (нужен резерв 1 000 монет).");
                    player.playSound(player.getLocation(), Sound.ENTITY_ITEM_BREAK, 1.0f, 0.8f);
                } else if (response.statusCode() == 403) {
                    player.sendMessage(en
                        ? String.format(Locale.ROOT, "§c[Private] Fast travel failed: Protection Core #%d is dormant (out of fuel)!", targetIndex)
                        : String.format(Locale.ROOT, "§c[Приват] Телепорт невозможен: Ядро привата №%d без топлива!", targetIndex));
                } else if (response.statusCode() == 404 || response.statusCode() == 400) {
                    player.sendMessage(en
                        ? String.format(Locale.ROOT, "§c[Private] Fast travel failed: Protection Core #%d is not placed in the world.", targetIndex)
                        : String.format(Locale.ROOT, "§c[Приват] Телепорт невозможен: Ядро привата №%d не установлено.", targetIndex));
                } else {
                    player.sendMessage(en
                        ? "§c[Private] Fast travel failed (" + response.statusCode() + "). No coins charged."
                        : "§c[Приват] Ошибка телепорта (" + response.statusCode() + "). Монеты не списаны.");
                }
            });
        });
    }

    public ItemStack createBreachChargeItem(int amount) {
        return createBreachChargeItem(amount, "ru");
    }

    public ItemStack createBreachChargeItem(int amount, String lang) {
        boolean en = isEnglish(lang);
        ItemStack item = new ItemStack(Material.TNT, amount);
        ItemMeta meta = item.getItemMeta();
        meta.displayName(Component.text(en ? "§c§lBreach Charge" : "§c§lПробивной заряд"));
        meta.lore(en
            ? List.of(
                Component.text("§7Tactical breaching explosive."),
                Component.text("§7Right-click on an enemy private zone to arm."),
                Component.text("§7Detonates after 10s fuse:"),
                Component.text("§7• Blasts an entry breach (3-block radius)"),
                Component.text("§7• Unlocks containers for 5 minutes"),
                Component.text("§a• 100% Auto-Regeneration when breach expires!")
            )
            : List.of(
                Component.text("§7Тактический штурмовой заряд."),
                Component.text("§7ПКМ в чужом привате для установки."),
                Component.text("§7Детонирует через 10 сек.:"),
                Component.text("§7• Пробивает проход (радиус 3 блока)"),
                Component.text("§7• Открывает доступ к сундукам на 5 минут"),
                Component.text("§a• 100% автовосстановление после окончания рейда!")
            ));
        meta.getPersistentDataContainer().set(new NamespacedKey(this, "breach_charge"), org.bukkit.persistence.PersistentDataType.BYTE, (byte) 1);
        item.setItemMeta(meta);
        return item;
    }

    public ItemStack createRaidTntItem(int amount) {
        return createRaidTntItem(amount, "ru");
    }

    public ItemStack createRaidTntItem(int amount, String lang) {
        boolean en = isEnglish(lang);
        ItemStack item = new ItemStack(Material.TNT, amount);
        ItemMeta meta = item.getItemMeta();
        meta.displayName(Component.text(en ? "§c§lRaid TNT" : "§c§lРейдовый динамит"));
        meta.lore(en
            ? List.of(
                Component.text("§7Tactical breaching explosive."),
                Component.text("§7Place inside an active raid zone to blast open inner walls & doors!"),
                Component.text("§a• 100% Auto-Regeneration after raid expires.")
            )
            : List.of(
                Component.text("§7Тактический взрывпакет для рейда."),
                Component.text("§7Ставьте внутри активной зоны прорыва, чтобы взорвать стены и двери!"),
                Component.text("§a• 100% автовосстановление после окончания рейда.")
            ));
        meta.getPersistentDataContainer().set(new NamespacedKey(this, "raid_tnt"), org.bukkit.persistence.PersistentDataType.BYTE, (byte) 1);
        item.setItemMeta(meta);
        return item;
    }

    public boolean isRaidTnt(ItemStack item) {
        if (item == null || !item.hasItemMeta()) return false;
        return item.getItemMeta().getPersistentDataContainer().has(new NamespacedKey(this, "raid_tnt"), org.bukkit.persistence.PersistentDataType.BYTE);
    }

    private static boolean isProtectedContainerOrCoreMaterial(Material type) {
        return type != null && PrivateRules.isProtectedContainerOrCore(type.name());
    }

    private void recordBreachedBlockWithPartners(ActiveBreach breach, Block b, boolean clearBlock) {
        recordBreachedBlockWithPartners(breach, b, clearBlock, false);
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
                b.setType(Material.AIR, false);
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
            b.setType(Material.AIR, false);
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
            b.setType(Material.AIR, false);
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
            planter.sendMessage(tr(planter,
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
                owner.sendMessage(isEnglish(owner)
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
                    member.sendMessage(isEnglish(member)
                        ? String.format(Locale.ROOT, "§4§l[RAID ALERT] §cYour team base was breached by %s! Containers are vulnerable for 5 minutes!", pc.planterName)
                        : String.format(Locale.ROOT, "§4§l[ТРЕВОГА РЕЙДА] §cПриват команды прорвал игрок %s! Сундуки уязвимы 5 минут!", pc.planterName));
                }
            }
        }
        updateRaidBossBar(breach, System.currentTimeMillis());
    }

    private void refreshRaidBossBarsForPlayerNextTick(Player player) {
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
                    boolean wantsEn = isEnglish(p);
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
                        p.sendMessage(tr(p,
                            "§e[Рейд] Время рейда вышло — приват восстановлен, вы перенесены за его пределы.",
                            "§e[Raid] Raid expired — base reconstructed and you were moved outside the perimeter."));
                    } else if (isSuffocatingLocation(ploc)) {
                        Location safeUp = findSafeStandingLocation(targetWorld, ploc.getBlockX(), ploc.getBlockY(), ploc.getBlockZ(), ploc.getYaw(), ploc.getPitch());
                        p.teleport(safeUp);
                        p.sendMessage(tr(p,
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
                    owner.sendMessage(tr(owner,
                        "§a§l[Рейд] Рейд завершён — все разрушенные блоки привата полностью восстановлены!",
                        "§a§l[Raid] Base breach expired. All blocks have been 100% auto-reconstructed!"));
                }
                for (UUID memberUuid : pb.members) {
                    Player member = getServer().getPlayer(memberUuid);
                    if (member != null && member.isOnline()) {
                        member.sendMessage(tr(member,
                            "§a§l[Рейд] Рейд завершён — все разрушенные блоки привата полностью восстановлены!",
                            "§a§l[Raid] Base breach expired. All blocks have been 100% auto-reconstructed!"));
                    }
                }
            }
        }
    }

    private void casinoCommand(Player player, String label, String[] args) {
        if (!isAuthenticated(player)) return;
        Location loc = player.getLocation();
        if (loc.getWorld() == null || !CasinoRules.isInsideCasinoZone(
                loc.getWorld().getName(), loc.getBlockX(), loc.getBlockY(), loc.getBlockZ())) {
            player.playSound(loc, Sound.ENTITY_VILLAGER_NO, 0.9f, 0.9f);
            player.sendMessage(tr(player,
                "§c[Казино] §7Игры доступны только в игровой зоне на спавне: §e(-7, 156, -57) .. (7, 162, -35)§7!",
                "§c[Casino] §7Games are only available inside the spawn casino zone: §e(-7, 156, -57) .. (7, 162, -35)§7!"));
            return;
        }
        String lowerLabel = label != null ? label.toLowerCase(Locale.ROOT) : "";
        String sub = args.length > 0 ? args[0].toLowerCase(Locale.ROOT) : "";
        String mode = "hub";
        if (lowerLabel.equals("roulette") || lowerLabel.equals("рулетка")
                || sub.equals("roulette") || sub.equals("chest") || sub.equals("рулетка")) {
            mode = "roulette";
        } else if (lowerLabel.equals("mines") || lowerLabel.equals("minesweeper") || lowerLabel.equals("сапер")
                || sub.equals("mines") || sub.equals("minesweeper") || sub.equals("сапер")) {
            mode = "mines";
        }
        openCasinoMenuAsync(player, mode);
    }

    private void openCasinoMenuAsync(Player player, String mode) {
        UUID uuid = player.getUniqueId();
        getServer().getScheduler().runTaskAsynchronously(this, () -> {
            var body = new com.google.gson.JsonObject();
            body.addProperty("uuid", uuid.toString());
            var resp = post(internalBase + "/minigames/state", body.toString(), requestTimeout);
            getServer().getScheduler().runTask(this, () -> {
                if (!player.isOnline() || !isAuthenticated(player)) return;
                if (resp == null) {
                    player.sendMessage(tr(player,
                        "§c[Казино] §7Сервер панели недоступен. Попробуйте позже.",
                        "§c[Casino] §7Panel server is unavailable. Try again later."));
                    return;
                }
                if (resp.statusCode() == 404) {
                    player.sendMessage(tr(player,
                        "§e[Казино] §7Сначала привяжите аккаунт к сайту: §f/website link <код>",
                        "§e[Casino] §7Link your account to the website first: §f/website link <code>"));
                    return;
                }
                if (resp.statusCode() != 200) {
                    player.sendMessage(tr(player,
                        "§c[Казино] §7Не удалось открыть игры (" + resp.statusCode() + ").",
                        "§c[Casino] §7Could not open games (" + resp.statusCode() + ")."));
                    return;
                }
                try {
                    var json = com.google.gson.JsonParser.parseString(resp.body()).getAsJsonObject();
                    long balance = json.has("balance") ? json.get("balance").getAsLong() : 0L;
                    com.google.gson.JsonObject activeMines = (json.has("active_mines") && json.get("active_mines").isJsonObject())
                        ? json.getAsJsonObject("active_mines") : null;
                    if ("roulette".equals(mode)) {
                        openLuckyChestGui(player, balance, 2);
                    } else if ("mines".equals(mode)) {
                        openMinesweeperGui(player, balance, 2, 0, activeMines);
                    } else {
                        openCasinoHubGui(player, balance);
                    }
                } catch (Exception ex) {
                    player.sendMessage(tr(player,
                        "§c[Казино] §7Ошибка чтения данных игр.",
                        "§c[Casino] §7Failed to parse minigame state."));
                }
            });
        });
    }

    private ItemStack casinoItem(Material mat, String name, List<String> loreLines) {
        ItemStack item = new ItemStack(mat);
        ItemMeta meta = item.getItemMeta();
        if (meta != null) {
            meta.displayName(Component.text(name));
            if (loreLines != null && !loreLines.isEmpty()) {
                List<Component> lore = new ArrayList<>();
                for (String line : loreLines) {
                    lore.add(Component.text(line));
                }
                meta.lore(lore);
            }
            item.setItemMeta(meta);
        }
        return item;
    }

    private Material chestSymbolMaterial(String symbolId) {
        if (symbolId == null) return Material.CHEST;
        return switch (symbolId) {
            case "diamond" -> Material.DIAMOND;
            case "heart_of_the_sea" -> Material.HEART_OF_THE_SEA;
            case "trident" -> Material.TRIDENT;
            case "nautilus_shell" -> Material.NAUTILUS_SHELL;
            case "prismarine_crystals" -> Material.PRISMARINE_CRYSTALS;
            case "prismarine_shard" -> Material.PRISMARINE_SHARD;
            case "pufferfish" -> Material.PUFFERFISH;
            case "tropical_fish" -> Material.TROPICAL_FISH;
            default -> Material.CHEST;
        };
    }

    private String chestSymbolName(String symbolId, boolean en) {
        if (symbolId == null) return "?";
        return switch (symbolId) {
            case "diamond" -> en ? "Diamond" : "Алмаз";
            case "heart_of_the_sea" -> en ? "Heart of the Sea" : "Сердце моря";
            case "trident" -> en ? "Trident" : "Трезубец";
            case "nautilus_shell" -> en ? "Nautilus Shell" : "Раковина наутилуса";
            case "prismarine_crystals" -> en ? "Prismarine Crystals" : "Кристаллы призмарина";
            case "prismarine_shard" -> en ? "Prismarine Shard" : "Осколок призмарина";
            case "pufferfish" -> en ? "Pufferfish" : "Иглобрюх";
            case "tropical_fish" -> en ? "Tropical Fish" : "Тропическая рыба";
            default -> symbolId;
        };
    }

    private void openCasinoHubGui(Player player, long balance) {
        boolean en = isEnglish(player);
        CasinoHubHolder holder = new CasinoHubHolder(balance);
        Inventory inv = org.bukkit.Bukkit.createInventory(holder, 27,
            Component.text(en ? "§8Oasis Casino" : "§8Игровая зона Oasis"));
        holder.setInventory(inv);
        ItemStack pane = casinoItem(Material.GRAY_STAINED_GLASS_PANE, "§7 ", List.of());
        for (int i = 0; i < 27; i++) inv.setItem(i, pane.clone());

        inv.setItem(11, casinoItem(Material.NAUTILUS_SHELL,
            en ? "§b§lLucky Chest (Roulette)" : "§b§lРулетка (Сундук удачи)",
            en
                ? List.of("§7Spin 3 reels and win up to 40x!", "§7Uses your Web Bank balance.", "", "§eClick to play")
                : List.of("§7Крутите 3 барабана с выигрышем до 40x!", "§7Ставки списываются из Веб-банка.", "", "§eНажмите, чтобы играть")));

        inv.setItem(13, casinoItem(Material.GOLD_INGOT,
            en ? "§6§lWeb Bank Balance" : "§6§lБаланс Веб-банка",
            List.of(
                en ? "§7Available: §6" + ScoreboardRules.formatCoins(balance) + " coins"
                   : "§7Доступно: §6" + ScoreboardRules.formatCoins(balance) + " монет",
                en ? "§8Deposit via /bank deposit <amount>" : "§8Пополнение: /bank deposit <сумма>"
            )));

        inv.setItem(15, casinoItem(Material.TNT,
            en ? "§c§lMinesweeper" : "§c§lСапёр",
            en
                ? List.of("§75×5 field with TNT and ores.", "§7Cash out after 2 safe cells!", "", "§eClick to play")
                : List.of("§7Поле 5×5 с динамитом и рудами.", "§7Забрать выигрыш можно после 2 клеток!", "", "§eНажмите, чтобы играть")));

        player.openInventory(inv);
    }

    private void handleCasinoHubClick(Player player, CasinoHubHolder holder, int slot) {
        if (slot == 11) {
            player.playSound(player.getLocation(), Sound.UI_BUTTON_CLICK, 0.8f, 1.2f);
            openLuckyChestGui(player, holder.getBalance(), 2);
        } else if (slot == 15) {
            player.playSound(player.getLocation(), Sound.UI_BUTTON_CLICK, 0.8f, 1.2f);
            openCasinoMenuAsync(player, "mines");
        }
    }

    private void openLuckyChestGui(Player player, long balance, int betIndex) {
        boolean en = isEnglish(player);
        int clampedBetIdx = Math.max(0, Math.min(CasinoRules.BET_STEPS.length - 1, betIndex));
        LuckyChestHolder holder = new LuckyChestHolder(balance, clampedBetIdx);
        Inventory inv = org.bukkit.Bukkit.createInventory(holder, 27,
            Component.text(en ? "§8Lucky Chest · Roulette" : "§8Рулетка · Сундук удачи"));
        holder.setInventory(inv);
        renderLuckyChestGui(player, holder);
        player.openInventory(inv);
    }

    private void renderLuckyChestGui(Player player, LuckyChestHolder holder) {
        Inventory inv = holder.getInventory();
        if (inv == null) return;
        boolean en = isEnglish(player);
        ItemStack dark = casinoItem(Material.BLACK_STAINED_GLASS_PANE, "§7 ", List.of());
        ItemStack cyan = casinoItem(Material.LIGHT_BLUE_STAINED_GLASS_PANE, "§7 ", List.of());
        for (int i = 0; i < 27; i++) {
            inv.setItem(i, (i == 3 || i == 4 || i == 5) ? cyan.clone() : dark.clone());
        }
        long bet = CasinoRules.BET_STEPS[holder.betIndex];
        for (int r = 0; r < 3; r++) {
            String sym = holder.lastReels != null && r < holder.lastReels.length ? holder.lastReels[r] : "diamond";
            inv.setItem(12 + r, casinoItem(
                chestSymbolMaterial(sym),
                "§b§l" + chestSymbolName(sym, en),
                holder.spinning ? List.of(en ? "§7Spinning..." : "§7Вращение...") : List.of()
            ));
        }

        inv.setItem(18, casinoItem(Material.ARROW, en ? "§7← Back to Casino" : "§7← В меню казино", List.of()));
        inv.setItem(20, casinoItem(Material.RED_CONCRETE, en ? "§c- Lower Bet" : "§c- Меньше ставка", List.of("§7" + ScoreboardRules.formatCoins(bet))));
        List<String> infoLore = new ArrayList<>();
        infoLore.add((en ? "§7Bet: §e" : "§7Ставка: §e") + ScoreboardRules.formatCoins(bet));
        infoLore.add((en ? "§7Web Bank: §6" : "§7Веб-банк: §6") + ScoreboardRules.formatCoins(holder.balance));
        if (holder.lastPayout >= 0L) {
            if (holder.lastPayout > 0L) {
                infoLore.add((en ? "§aLast Win: §6+" : "§aПрошлый выигрыш: §6+") + ScoreboardRules.formatCoins(holder.lastPayout)
                    + " §7(" + String.format(Locale.ROOT, "%.2fx", holder.lastMultX100 / 100.0) + ")");
            } else {
                infoLore.add(en ? "§cLast Spin: No match" : "§cПрошлый спин: Без совпадений");
            }
        }
        inv.setItem(21, casinoItem(Material.GOLD_INGOT, en ? "§6§lBalance & Bet" : "§6§lБаланс и ставка", infoLore));
        inv.setItem(22, casinoItem(
            holder.spinning ? Material.YELLOW_CONCRETE : Material.EMERALD_BLOCK,
            holder.spinning
                ? (en ? "§e§lSpinning..." : "§e§lКрутим...")
                : (en ? "§a§lSPIN (" + ScoreboardRules.formatCoins(bet) + ")" : "§a§lКРУТИТЬ (" + ScoreboardRules.formatCoins(bet) + ")"),
            List.of(en ? "§7Click to spin the reels!" : "§7Нажмите, чтобы крутить барабаны!")
        ));
        inv.setItem(23, casinoItem(Material.LIME_CONCRETE, en ? "§a+ Raise Bet" : "§a+ Больше ставка", List.of("§7" + ScoreboardRules.formatCoins(bet))));
    }

    private void handleLuckyChestClick(Player player, LuckyChestHolder holder, int slot) {
        if (holder.spinning) return;
        if (slot == 18) {
            player.playSound(player.getLocation(), Sound.UI_BUTTON_CLICK, 0.7f, 1.0f);
            openCasinoHubGui(player, holder.balance);
            return;
        }
        if (slot == 20 && holder.betIndex > 0) {
            holder.betIndex--;
            player.playSound(player.getLocation(), Sound.UI_BUTTON_CLICK, 0.7f, 0.9f);
            renderLuckyChestGui(player, holder);
            return;
        }
        if (slot == 23 && holder.betIndex < CasinoRules.BET_STEPS.length - 1) {
            holder.betIndex++;
            player.playSound(player.getLocation(), Sound.UI_BUTTON_CLICK, 0.7f, 1.1f);
            renderLuckyChestGui(player, holder);
            return;
        }
        if (slot == 22) {
            long bet = CasinoRules.BET_STEPS[holder.betIndex];
            holder.spinning = true;
            renderLuckyChestGui(player, holder);
            player.playSound(player.getLocation(), Sound.BLOCK_NOTE_BLOCK_PLING, 0.8f, 1.0f);
            UUID uuid = player.getUniqueId();
            String clientId = UUID.randomUUID().toString();
            getServer().getScheduler().runTaskAsynchronously(this, () -> {
                var body = new com.google.gson.JsonObject();
                body.addProperty("uuid", uuid.toString());
                body.addProperty("bet", bet);
                body.addProperty("client_id", clientId);
                var resp = post(internalBase + "/minigames/chest/spin", body.toString(), requestTimeout);
                getServer().getScheduler().runTask(this, () -> {
                    if (!player.isOnline()) return;
                    if (resp == null || resp.statusCode() != 200) {
                        holder.spinning = false;
                        renderLuckyChestGui(player, holder);
                        player.playSound(player.getLocation(), Sound.ENTITY_VILLAGER_NO, 0.9f, 0.9f);
                        if (resp != null && resp.statusCode() == 402) {
                            player.sendMessage(tr(player,
                                "§c[Казино] §7Недостаточно монет в Веб-банке! Пополните через /bank deposit.",
                                "§c[Casino] §7Insufficient Web Bank balance! Use /bank deposit."));
                        } else if (resp != null && resp.statusCode() == 404) {
                            player.sendMessage(tr(player,
                                "§e[Казино] §7Привяжите аккаунт к сайту: /website link <код>.",
                                "§e[Casino] §7Link your account first: /website link <code>."));
                        } else {
                            player.sendMessage(tr(player,
                                "§c[Казино] §7Не удалось сделать спин.",
                                "§c[Casino] §7Spin failed."));
                        }
                        return;
                    }
                    try {
                        var json = com.google.gson.JsonParser.parseString(resp.body()).getAsJsonObject();
                        var reelsArr = json.getAsJsonArray("reels");
                        String[] finalReels = new String[]{
                            reelsArr.get(0).getAsString(),
                            reelsArr.get(1).getAsString(),
                            reelsArr.get(2).getAsString()
                        };
                        long payout = json.get("payout").getAsLong();
                        long multX100 = json.get("multiplier_x100").getAsLong();
                        long newBalance = json.get("balance").getAsLong();
                        String[] animPool = new String[]{"diamond", "heart_of_the_sea", "trident", "nautilus_shell", "prismarine_crystals", "pufferfish"};
                        int[] step = {0};
                        new BukkitRunnable() {
                            @Override
                            public void run() {
                                if (!player.isOnline()) {
                                    cancel();
                                    return;
                                }
                                if (step[0] < 3) {
                                    holder.lastReels = new String[]{
                                        animPool[(step[0] * 2) % animPool.length],
                                        animPool[(step[0] * 2 + 2) % animPool.length],
                                        animPool[(step[0] * 2 + 4) % animPool.length]
                                    };
                                    player.playSound(player.getLocation(), Sound.BLOCK_NOTE_BLOCK_HAT, 0.7f, 1.0f + step[0] * 0.15f);
                                    renderLuckyChestGui(player, holder);
                                    step[0]++;
                                    return;
                                }
                                holder.lastReels = finalReels;
                                holder.lastPayout = payout;
                                holder.lastMultX100 = multX100;
                                holder.balance = newBalance;
                                holder.spinning = false;
                                renderLuckyChestGui(player, holder);
                                if (payout > 0) {
                                    player.playSound(player.getLocation(), Sound.ENTITY_PLAYER_LEVELUP, 0.9f, 1.25f);
                                    player.sendMessage(tr(player,
                                        "§a[Рулетка] §fВыигрыш: §6+" + ScoreboardRules.formatCoins(payout) + " монет §7(" + String.format(Locale.ROOT, "%.2fx", multX100 / 100.0) + ")!",
                                        "§a[Roulette] §fWon §6+" + ScoreboardRules.formatCoins(payout) + " coins §7(" + String.format(Locale.ROOT, "%.2fx", multX100 / 100.0) + ")!"));
                                } else {
                                    player.playSound(player.getLocation(), Sound.BLOCK_NOTE_BLOCK_BASS, 0.8f, 0.8f);
                                }
                                cancel();
                            }
                        }.runTaskTimer(LinkBridgePlugin.this, 2L, 3L);
                    } catch (Exception ex) {
                        holder.spinning = false;
                        renderLuckyChestGui(player, holder);
                    }
                });
            });
        }
    }

    private void openMinesweeperGui(Player player, long balance, int betIndex, int minesPresetIndex, com.google.gson.JsonObject activeRound) {
        boolean en = isEnglish(player);
        int clampedBet = Math.max(0, Math.min(CasinoRules.BET_STEPS.length - 1, betIndex));
        int clampedMines = Math.max(0, Math.min(CasinoRules.MINES_PRESETS.length - 1, minesPresetIndex));
        MinesweeperHolder holder = new MinesweeperHolder(balance, clampedBet, clampedMines, activeRound);
        Inventory inv = org.bukkit.Bukkit.createInventory(holder, 54,
            Component.text(en ? "§8Minesweeper (5×5)" : "§8Сапёр (5×5)"));
        holder.setInventory(inv);
        renderMinesweeperGui(player, holder);
        player.openInventory(inv);
    }

    private void renderMinesweeperGui(Player player, MinesweeperHolder holder) {
        Inventory inv = holder.getInventory();
        if (inv == null) return;
        boolean en = isEnglish(player);
        ItemStack bg = casinoItem(Material.BLACK_STAINED_GLASS_PANE, "§7 ", List.of());
        for (int i = 0; i < 54; i++) inv.setItem(i, bg.clone());

        com.google.gson.JsonObject round = holder.round;
        boolean isActive = round != null && "active".equals(round.has("status") ? round.get("status").getAsString() : "");
        boolean isSettled = round != null && "settled".equals(round.has("status") ? round.get("status").getAsString() : "");
        Map<Integer, String> revealedMap = new HashMap<>();
        if (round != null && round.has("revealed") && round.get("revealed").isJsonArray()) {
            for (var el : round.getAsJsonArray("revealed")) {
                var obj = el.getAsJsonObject();
                revealedMap.put(obj.get("cell").getAsInt(), obj.get("content").getAsString());
            }
        }

        for (int cell = 0; cell < 25; cell++) {
            int row = cell / 5;
            int col = cell % 5;
            int slot = row * 9 + col;
            String content = revealedMap.get(cell);
            if (content == null) {
                inv.setItem(slot, casinoItem(
                    Material.GRAY_STAINED_GLASS_PANE,
                    isActive ? (en ? "§fHidden Cell #" + (cell + 1) : "§fКлетка #" + (cell + 1)) : "§7•",
                    isActive ? List.of(en ? "§eClick to reveal!" : "§eНажмите, чтобы открыть!") : List.of()
                ));
            } else {
                inv.setItem(slot, switch (content) {
                    case "iron" -> casinoItem(Material.IRON_INGOT, en ? "§fIron Ingot" : "§fЖелезный слиток", List.of());
                    case "gold" -> casinoItem(Material.GOLD_INGOT, en ? "§6Gold Ingot" : "§6Золотой слиток", List.of());
                    case "diamond" -> casinoItem(Material.DIAMOND, en ? "§bDiamond!" : "§bАлмаз!", List.of());
                    case "tnt" -> casinoItem(Material.TNT, en ? "§cTNT!" : "§cДинамит!", List.of());
                    default -> casinoItem(Material.STONE, content, List.of());
                });
            }
        }

        long bet = CasinoRules.BET_STEPS[holder.betIndex];
        int minesCount = CasinoRules.MINES_PRESETS[holder.minesPresetIndex];
        List<String> statusLore = new ArrayList<>();
        statusLore.add((en ? "§7Web Bank: §6" : "§7Веб-банк: §6") + ScoreboardRules.formatCoins(holder.balance));
        if (isActive) {
            long multX100 = round.get("multiplier_x100").getAsLong();
            long cashout = round.get("cashout").getAsLong();
            int minSafe = round.get("min_safe").getAsInt();
            statusLore.add((en ? "§7Mines: §c" : "§7Мин: §c") + round.get("mines").getAsInt());
            statusLore.add((en ? "§7Multiplier: §e" : "§7Множитель: §e") + String.format(Locale.ROOT, "%.2fx", multX100 / 100.0));
            statusLore.add((en ? "§7Cashout: §a" : "§7Выигрыш сейчас: §a") + ScoreboardRules.formatCoins(cashout));
            statusLore.add((en ? "§7Opened: §f" : "§7Открыто: §f") + revealedMap.size() + " §8(min " + minSafe + ")");
        } else if (isSettled) {
            String outcome = round.has("outcome") && !round.get("outcome").isJsonNull() ? round.get("outcome").getAsString() : "";
            long payout = round.get("payout").getAsLong();
            if ("paid".equals(outcome)) {
                statusLore.add((en ? "§aWon: §6+" : "§aПобеда: §6+") + ScoreboardRules.formatCoins(payout));
            } else {
                statusLore.add(en ? "§cLost: Hit TNT" : "§cПроигрыш: подрыв на динамите");
            }
        } else {
            statusLore.add(en ? "§7Press Start to deal a new field." : "§7Нажмите Старт для новой игры.");
        }
        inv.setItem(7, casinoItem(Material.GOLD_INGOT, en ? "§6§lMinesweeper Status" : "§6§lСтатус игры", statusLore));

        if (!isActive) {
            inv.setItem(15, casinoItem(Material.RED_CONCRETE, en ? "§c- Bet" : "§c- Ставка", List.of("§7" + ScoreboardRules.formatCoins(bet))));
            inv.setItem(16, casinoItem(Material.SUNFLOWER, (en ? "§eBet: " : "§eСтавка: ") + ScoreboardRules.formatCoins(bet), List.of()));
            inv.setItem(17, casinoItem(Material.LIME_CONCRETE, en ? "§a+ Bet" : "§a+ Ставка", List.of("§7" + ScoreboardRules.formatCoins(bet))));

            inv.setItem(24, casinoItem(Material.RED_DYE, en ? "§c- Mines" : "§c- Мины", List.of("§7" + minesCount)));
            inv.setItem(25, casinoItem(Material.TNT, (en ? "§cMines: " : "§cМин: ") + minesCount, List.of()));
            inv.setItem(26, casinoItem(Material.LIME_DYE, en ? "§a+ Mines" : "§a+ Мины", List.of("§7" + minesCount)));

            inv.setItem(34, casinoItem(Material.LIME_CONCRETE, en ? "§a§lSTART GAME" : "§a§lНАЧАТЬ ИГРУ",
                List.of((en ? "§7Bet: §e" : "§7Ставка: §e") + ScoreboardRules.formatCoins(bet))));
        } else {
            int minSafe = round.get("min_safe").getAsInt();
            long cashout = round.get("cashout").getAsLong();
            boolean canCashout = revealedMap.size() >= minSafe;
            inv.setItem(34, casinoItem(
                canCashout ? Material.EMERALD_BLOCK : Material.GRAY_CONCRETE,
                canCashout
                    ? (en ? "§a§lCASHOUT (" + ScoreboardRules.formatCoins(cashout) + ")" : "§a§lЗАБРАТЬ (" + ScoreboardRules.formatCoins(cashout) + ")")
                    : (en ? "§7Open " + (minSafe - revealedMap.size()) + " more cell(s)" : "§7Откройте ещё " + (minSafe - revealedMap.size()) + " кл."),
                List.of()
            ));
        }

        inv.setItem(52, casinoItem(Material.ARROW, en ? "§7← Back to Casino" : "§7← В меню казино", List.of()));
    }

    private void handleMinesweeperClick(Player player, MinesweeperHolder holder, int slot) {
        if (holder.busy) return;
        if (slot == 52) {
            player.playSound(player.getLocation(), Sound.UI_BUTTON_CLICK, 0.7f, 1.0f);
            openCasinoHubGui(player, holder.balance);
            return;
        }
        com.google.gson.JsonObject round = holder.round;
        boolean isActive = round != null && "active".equals(round.has("status") ? round.get("status").getAsString() : "");
        if (!isActive) {
            if (slot == 15 && holder.betIndex > 0) {
                holder.betIndex--;
                renderMinesweeperGui(player, holder);
            } else if (slot == 17 && holder.betIndex < CasinoRules.BET_STEPS.length - 1) {
                holder.betIndex++;
                renderMinesweeperGui(player, holder);
            } else if (slot == 24 && holder.minesPresetIndex > 0) {
                holder.minesPresetIndex--;
                renderMinesweeperGui(player, holder);
            } else if (slot == 26 && holder.minesPresetIndex < CasinoRules.MINES_PRESETS.length - 1) {
                holder.minesPresetIndex++;
                renderMinesweeperGui(player, holder);
            } else if (slot == 34) {
                long bet = CasinoRules.BET_STEPS[holder.betIndex];
                int mines = CasinoRules.MINES_PRESETS[holder.minesPresetIndex];
                holder.busy = true;
                UUID uuid = player.getUniqueId();
                getServer().getScheduler().runTaskAsynchronously(this, () -> {
                    var body = new com.google.gson.JsonObject();
                    body.addProperty("uuid", uuid.toString());
                    body.addProperty("bet", bet);
                    body.addProperty("mines", mines);
                    var resp = post(internalBase + "/minigames/mines/start", body.toString(), requestTimeout);
                    getServer().getScheduler().runTask(this, () -> {
                        holder.busy = false;
                        if (!player.isOnline()) return;
                        if (resp == null || resp.statusCode() != 200) {
                            player.playSound(player.getLocation(), Sound.ENTITY_VILLAGER_NO, 0.9f, 0.9f);
                            if (resp != null && resp.statusCode() == 402) {
                                player.sendMessage(tr(player,
                                    "§c[Сапёр] §7Недостаточно монет в Веб-банке!",
                                    "§c[Minesweeper] §7Insufficient Web Bank balance!"));
                            } else {
                                player.sendMessage(tr(player,
                                    "§c[Сапёр] §7Не удалось начать игру.",
                                    "§c[Minesweeper] §7Failed to start game."));
                            }
                            return;
                        }
                        try {
                            var json = com.google.gson.JsonParser.parseString(resp.body()).getAsJsonObject();
                            holder.round = json;
                            holder.balance = json.get("balance").getAsLong();
                            player.playSound(player.getLocation(), Sound.UI_BUTTON_CLICK, 0.9f, 1.2f);
                            renderMinesweeperGui(player, holder);
                        } catch (Exception ignored) {}
                    });
                });
            }
            return;
        }

        String roundId = round.get("round_id").getAsString();
        if (slot == 34) {
            int minSafe = round.get("min_safe").getAsInt();
            int opened = round.getAsJsonArray("revealed").size();
            if (opened < minSafe) return;
            holder.busy = true;
            UUID uuid = player.getUniqueId();
            getServer().getScheduler().runTaskAsynchronously(this, () -> {
                var body = new com.google.gson.JsonObject();
                body.addProperty("uuid", uuid.toString());
                body.addProperty("round_id", roundId);
                var resp = post(internalBase + "/minigames/mines/cashout", body.toString(), requestTimeout);
                getServer().getScheduler().runTask(this, () -> {
                    holder.busy = false;
                    if (!player.isOnline()) return;
                    if (resp != null && resp.statusCode() == 200) {
                        try {
                            var json = com.google.gson.JsonParser.parseString(resp.body()).getAsJsonObject();
                            holder.round = json;
                            holder.balance = json.get("balance").getAsLong();
                            long payout = json.get("payout").getAsLong();
                            player.playSound(player.getLocation(), Sound.ENTITY_PLAYER_LEVELUP, 0.9f, 1.25f);
                            player.sendMessage(tr(player,
                                "§a[Сапёр] §fВы забрали выигрыш: §6+" + ScoreboardRules.formatCoins(payout) + " монет!",
                                "§a[Minesweeper] §fCashed out §6+" + ScoreboardRules.formatCoins(payout) + " coins!"));
                            renderMinesweeperGui(player, holder);
                        } catch (Exception ignored) {}
                    }
                });
            });
            return;
        }

        int row = slot / 9;
        int col = slot % 9;
        if (row < 0 || row >= 5 || col < 0 || col >= 5) return;
        int cell = row * 5 + col;
        for (var el : round.getAsJsonArray("revealed")) {
            if (el.getAsJsonObject().get("cell").getAsInt() == cell) return;
        }
        holder.busy = true;
        UUID uuid = player.getUniqueId();
        getServer().getScheduler().runTaskAsynchronously(this, () -> {
            var body = new com.google.gson.JsonObject();
            body.addProperty("uuid", uuid.toString());
            body.addProperty("round_id", roundId);
            body.addProperty("cell", cell);
            var resp = post(internalBase + "/minigames/mines/reveal", body.toString(), requestTimeout);
            getServer().getScheduler().runTask(this, () -> {
                holder.busy = false;
                if (!player.isOnline()) return;
                if (resp != null && resp.statusCode() == 200) {
                    try {
                        var json = com.google.gson.JsonParser.parseString(resp.body()).getAsJsonObject();
                        holder.round = json;
                        holder.balance = json.get("balance").getAsLong();
                        String status = json.get("status").getAsString();
                        String outcome = json.has("outcome") && !json.get("outcome").isJsonNull() ? json.get("outcome").getAsString() : "";
                        if ("settled".equals(status) && "lost".equals(outcome)) {
                            player.playSound(player.getLocation(), Sound.ENTITY_GENERIC_EXPLODE, 0.7f, 1.0f);
                            player.sendMessage(tr(player, "§c[Сапёр] §7Бум! Вы попали на динамит.", "§c[Minesweeper] §7Boom! You hit TNT."));
                        } else if ("settled".equals(status) && "paid".equals(outcome)) {
                            long payout = json.get("payout").getAsLong();
                            player.playSound(player.getLocation(), Sound.UI_TOAST_CHALLENGE_COMPLETE, 0.9f, 1.2f);
                            player.sendMessage(tr(player,
                                "§a[Сапёр] §fПоле очищено! Выигрыш: §6+" + ScoreboardRules.formatCoins(payout) + " монет!",
                                "§a[Minesweeper] §fField cleared! Won §6+" + ScoreboardRules.formatCoins(payout) + " coins!"));
                        } else {
                            player.playSound(player.getLocation(), Sound.ENTITY_EXPERIENCE_ORB_PICKUP, 0.8f, 1.3f);
                        }
                        renderMinesweeperGui(player, holder);
                    } catch (Exception ignored) {}
                }
            });
        });
    }

    private void openRaidShopGui(Player player) {
        openRaidShopGui(player, false);
    }

    private void openRaidShopGui(Player player, boolean silent) {
        UUID uuid = player.getUniqueId();
        String lang = getPlayerLang(player);
        boolean en = isEnglish(lang);
        if (!silent) {
            player.sendMessage(en ? "§e[Raid] Opening Siege & Armory Depot..." : "§e[Рейд] Открытие оружейной...");
        }
        getServer().getScheduler().runTaskAsynchronously(this, () -> {
            long coins = 0L;
            var balResp = post(internalBase + "/balance", "{\"uuid\":\"" + uuid + "\"}", requestTimeout);
            if (balResp != null && balResp.statusCode() == 200) {
                coins = parseBalanceCoins(balResp.body());
            }
            long finalCoins = coins;

            getServer().getScheduler().runTask(this, () -> {
                if (!player.isOnline()) return;

                RaidShopHolder holder = new RaidShopHolder(finalCoins);
                Inventory inv = org.bukkit.Bukkit.createInventory(holder, 27,
                    Component.text(en ? "§8Siege & Raiding Armory" : "§8Оружейная и рейды"));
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

                // Balance info header at slot 4
                ItemStack bal = new ItemStack(Material.GOLD_INGOT);
                ItemMeta bm = bal.getItemMeta();
                if (bm != null) {
                    bm.displayName(Component.text(en ? "§6§lYour Coin Balance" : "§6§lВаш баланс монет"));
                    bm.lore(en ? List.of(
                        Component.text(String.format(Locale.ROOT, "§7Available: §6%,d coins", finalCoins)),
                        Component.text("§7Required reserve: §e1,000 coins"),
                        Component.text("§7Blasted breaches auto-restore when raid expires!")
                    ) : List.of(
                        Component.text(String.format(Locale.ROOT, "§7В кармане: §6%,d монет", finalCoins)),
                        Component.text("§7Несгораемый резерв: §e1,000 монет"),
                        Component.text("§7Взорванные блоки восстанавливаются после рейда!")
                    ));
                    bal.setItemMeta(bm);
                }
                inv.setItem(4, bal);

                // Slot 11: Breach Charge (10,000c)
                ItemStack charge = createBreachChargeItem(1, lang);
                ItemMeta cm = charge.getItemMeta();
                if (cm != null) {
                    List<Component> lore = new ArrayList<>();
                    if (cm.hasLore() && cm.lore() != null) {
                        lore.addAll(cm.lore());
                    }
                    lore.add(Component.text("§8-----------------------------"));
                    lore.add(Component.text(String.format(Locale.ROOT, en ? "§7Price: §6%,d coins" : "§7Цена: §6%,d монет", RaidRules.CHARGE_PRICE)));
                    lore.add(Component.text(en ? "§7Unlocks enemy chests for 5 minutes." : "§7Открывает вражеские сундуки на 5 минут."));
                    lore.add(Component.text(""));
                    if (finalCoins >= RaidRules.CHARGE_PRICE + 1000L) {
                        lore.add(Component.text(en ? "§a§l▶ Click to Purchase!" : "§a§l▶ Нажмите, чтобы купить!"));
                    } else {
                        lore.add(Component.text(en ? "§cInsufficient coins (1,000c reserve required)" : "§cНедостаточно монет (нужен резерв 1,000м)"));
                    }
                    cm.lore(lore);
                    charge.setItemMeta(cm);
                }
                inv.setItem(11, charge);

                // Slot 13: 1x Raid TNT (4,000c)
                ItemStack tnt1 = createRaidTntItem(1, lang);
                ItemMeta t1m = tnt1.getItemMeta();
                if (t1m != null) {
                    List<Component> lore = new ArrayList<>();
                    if (t1m.hasLore() && t1m.lore() != null) {
                        lore.addAll(t1m.lore());
                    }
                    lore.add(Component.text("§8-----------------------------"));
                    lore.add(Component.text(String.format(Locale.ROOT, en ? "§7Price: §6%,d coins §7(1 TNT)" : "§7Цена: §6%,d монет §7(1 шт.)", RaidRules.TNT_PRICE)));
                    lore.add(Component.text(en ? "§7Breaches enemy perimeter walls & doors." : "§7Пробивает стены и двери вражеского привата."));
                    lore.add(Component.text(""));
                    if (finalCoins >= RaidRules.TNT_PRICE + 1000L) {
                        lore.add(Component.text(en ? "§a§l▶ Click to Purchase 1x TNT" : "§a§l▶ Нажмите, чтобы купить 1 шт."));
                    } else {
                        lore.add(Component.text(en ? "§cInsufficient coins (1,000c reserve required)" : "§cНедостаточно монет (нужен резерв 1,000м)"));
                    }
                    t1m.lore(lore);
                    tnt1.setItemMeta(t1m);
                }
                inv.setItem(13, tnt1);

                // Slot 15: 5x Raid TNT (75,000c)
                ItemStack tnt5 = createRaidTntItem(5, lang);
                ItemMeta t5m = tnt5.getItemMeta();
                if (t5m != null) {
                    List<Component> lore = new ArrayList<>();
                    if (t5m.hasLore() && t5m.lore() != null) {
                        lore.addAll(t5m.lore());
                    }
                    lore.add(Component.text("§8-----------------------------"));
                    lore.add(Component.text(String.format(Locale.ROOT, en ? "§7Price: §6%,d coins §7(5 TNT bundle)" : "§7Цена: §6%,d монет §7(набор 5 шт.)", RaidRules.TNT_PRICE * 5)));
                    lore.add(Component.text(en ? "§7Siege bundle to tear through fortified bases." : "§7Осадный набор для прорыва укреплённых баз."));
                    lore.add(Component.text(""));
                    if (finalCoins >= (RaidRules.TNT_PRICE * 5) + 1000L) {
                        lore.add(Component.text(en ? "§a§l▶ Click to Purchase 5x TNT" : "§a§l▶ Нажмите, чтобы купить 5 шт."));
                    } else {
                        lore.add(Component.text(en ? "§cInsufficient coins (1,000c reserve required)" : "§cНедостаточно монет (нужен резерв 1,000м)"));
                    }
                    t5m.lore(lore);
                    tnt5.setItemMeta(t5m);
                }
                inv.setItem(15, tnt5);

                player.openInventory(inv);
                player.playSound(player.getLocation(), Sound.ENTITY_TNT_PRIMED, 0.8f, 1.4f);
            });
        });
    }

    private void handleRaidShopClick(Player player, RaidShopHolder holder, int slot) {
        boolean en = isEnglish(getPlayerLang(player));
        if (slot == 11) {
            if (holder.getCoinBalance() < RaidRules.CHARGE_PRICE + 1000L) {
                player.playSound(player.getLocation(), Sound.ENTITY_VILLAGER_NO, 1.0f, 0.8f);
                player.sendMessage(String.format(Locale.ROOT,
                    en ? "§c[Raid] You need %,d coins (including 1,000c reserve) to purchase a Breach Charge!"
                       : "§c[Рейд] Нужно %,d монет (с учётом резерва 1,000м) для покупки Пробивного заряда!",
                    RaidRules.CHARGE_PRICE + 1000L));
                return;
            }
            raidCommand(player, new String[]{"buy"});
            return;
        }

        if (slot == 13) {
            long price = RaidRules.TNT_PRICE;
            if (holder.getCoinBalance() < price + 1000L) {
                player.playSound(player.getLocation(), Sound.ENTITY_VILLAGER_NO, 1.0f, 0.8f);
                player.sendMessage(String.format(Locale.ROOT,
                    en ? "§c[Raid] You need %,d coins (including 1,000c reserve) to purchase Raid TNT!"
                       : "§c[Рейд] Нужно %,d монет (с учётом резерва 1,000м) для покупки Рейдового динамита!",
                    price + 1000L));
                return;
            }
            raidCommand(player, new String[]{"tnt", "1"});
            return;
        }

        if (slot == 15) {
            long price = RaidRules.TNT_PRICE * 5;
            if (holder.getCoinBalance() < price + 1000L) {
                player.playSound(player.getLocation(), Sound.ENTITY_VILLAGER_NO, 1.0f, 0.8f);
                player.sendMessage(String.format(Locale.ROOT,
                    en ? "§c[Raid] You need %,d coins (including 1,000c reserve) to purchase 5x Raid TNT bundle!"
                       : "§c[Рейд] Нужно %,d монет (с учётом резерва 1,000м) для покупки набора из 5 Рейдовых динамитов!",
                    price + 1000L));
                return;
            }
            raidCommand(player, new String[]{"tnt", "5"});
            return;
        }
    }

    private void raidCommand(Player player, String[] args) {
        String lang = getPlayerLang(player);
        boolean en = isEnglish(lang);
        if (args.length == 0 || args[0].equalsIgnoreCase("gui") || args[0].equalsIgnoreCase("menu")) {
            openRaidShopGui(player);
            return;
        }
        if (args[0].equalsIgnoreCase("help")) {
            player.sendMessage(en ? "§6=== Base Raiding & Explosives ===" : "§6=== Рейды баз и взрывчатка ===");
            player.sendMessage(String.format(Locale.ROOT, en ? "§e/raid buy §7— Buy a Breach Charge (%,d coins)" : "§e/raid buy §7— Купить Пробивной заряд (%,d монет)", RaidRules.CHARGE_PRICE));
            player.sendMessage(String.format(Locale.ROOT, en ? "§e/raid tnt [amount] §7— Buy TNT for breaching walls (%,d coins each)" : "§e/raid tnt [кол-во] §7— Купить динамит для стен (%,d монет/шт.)", RaidRules.TNT_PRICE));
            player.sendMessage(en ? "§eHow raiding works:" : "§eКак устроены рейды:");
            player.sendMessage(en ? "§7• Place TNT against enemy bases to blast open doors, trapdoors, and walls!" : "§7• Ставьте рейдовый динамит у чужой базы, чтобы взрывать двери, люки и стены!");
            player.sendMessage(en ? "§7• Arm a Breach Charge to unlock enemy chests for 5 minutes." : "§7• Активируйте Пробивной заряд, чтобы открыть чужие сундуки на 5 минут.");
            player.sendMessage(en ? "§7• Without a raid you cannot open doors or chests. In a raid you can open only chests." : "§7• Без рейда двери и сундуки закрыты. Во время рейда открываются только сундуки.");
            player.sendMessage(en ? "§a• 100% Auto-Regeneration: When 5m breach expires, blasted breach restores automatically!" : "§a• Авто-восстановление: через 5 мин после окончания рейда все блоки восстанавливаются!");
            return;
        }
        if (args[0].equalsIgnoreCase("tnt") || (args[0].equalsIgnoreCase("buy") && args.length >= 2 && args[1].equalsIgnoreCase("tnt"))) {
            int amount = 10;
            if (args[0].equalsIgnoreCase("tnt") && args.length >= 2) {
                try {
                    amount = Integer.parseInt(args[1].trim());
                } catch (Exception e) {
                    player.sendMessage(en ? "[Raid] Usage: /raid tnt <1-64>" : "[Рейд] Использование: /raid tnt <1-64>");
                    return;
                }
            } else if (args[0].equalsIgnoreCase("buy") && args.length >= 3) {
                try {
                    amount = Integer.parseInt(args[2].trim());
                } catch (Exception e) {
                    player.sendMessage(en ? "[Raid] Usage: /raid buy tnt <1-64>" : "[Рейд] Использование: /raid buy tnt <1-64>");
                    return;
                }
            }
            if (amount < 1 || amount > 64) {
                player.sendMessage(en ? "[Raid] Amount must be between 1 and 64." : "[Рейд] Количество должно быть от 1 до 64.");
                return;
            }
            int finalAmount = amount;
            long expectedPrice = finalAmount * RaidRules.TNT_PRICE;
            UUID uuid = player.getUniqueId();
            String username = player.getName();
            player.sendMessage(String.format(Locale.ROOT, en ? "[Raid] Purchasing %dx TNT for %,d coins..." : "[Рейд] Покупаем %d шт. Рейдового динамита за %,d монет...", finalAmount, expectedPrice));
            getServer().getScheduler().runTaskAsynchronously(this, () -> {
                var response = post(internalBase + "/raid/tnt",
                    "{\"uuid\":\"" + uuid + "\",\"username\":\"" + jsonEscape(username) + "\",\"amount\":" + finalAmount + "}", requestTimeout);
                getServer().getScheduler().runTask(this, () -> {
                    boolean enNow = isEnglish(getPlayerLang(player));
                    if (response == null) {
                        player.sendMessage(enNow ? "[Raid] Server did not respond. No coins charged." : "[Рейд] Сервер не ответил. Монеты не списаны.");
                        return;
                    }
                    if (response.statusCode() == 200) {
                        ItemStack tnt = createRaidTntItem(finalAmount, getPlayerLang(player));
                        var leftovers = player.getInventory().addItem(tnt);
                        if (!leftovers.isEmpty()) {
                            for (ItemStack leftover : leftovers.values()) {
                                player.getWorld().dropItemNaturally(player.getLocation(), leftover);
                            }
                        }
                        player.saveData();
                        player.playSound(player.getLocation(), Sound.ENTITY_TNT_PRIMED, 1.0f, 1.2f);
                        player.sendMessage(String.format(Locale.ROOT,
                            enNow ? "§a[Raid] Purchased %dx Raid TNT for %,d coins! Place against enemy walls during a raid to break the base further!"
                                  : "§a[Рейд] Куплено %d шт. Рейдового динамита за %,d монет! Ставьте у вражеских стен во время рейда!",
                            finalAmount, expectedPrice));
                        if (player.isOnline() && player.getOpenInventory().getTopInventory().getHolder() instanceof RaidShopHolder) {
                            openRaidShopGui(player, true);
                        }
                    } else if (response.statusCode() == 402) {
                        player.sendMessage(String.format(Locale.ROOT,
                            enNow ? "§c[Raid] Insufficient coins! You need %,d coins and must keep at least 1,000 coins in reserve."
                                  : "§c[Рейд] Недостаточно монет! Нужно %,d монет и минимум 1,000 монет в резерве.",
                            expectedPrice));
                    } else {
                        player.sendMessage(enNow ? "[Raid] Cannot purchase TNT at this time (" + response.statusCode() + ")." : "[Рейд] Не удалось купить динамит (" + response.statusCode() + ").");
                    }
                });
            });
            return;
        }
        if (args[0].equalsIgnoreCase("buy")) {
            UUID uuid = player.getUniqueId();
            String username = player.getName();
            player.sendMessage(en ? "[Raid] Purchasing Breach Charge..." : "[Рейд] Покупаем Пробивной заряд...");
            getServer().getScheduler().runTaskAsynchronously(this, () -> {
                var response = post(internalBase + "/raid/buy",
                    "{\"uuid\":\"" + uuid + "\",\"username\":\"" + jsonEscape(username) + "\"}", requestTimeout);
                getServer().getScheduler().runTask(this, () -> {
                    boolean enNow = isEnglish(getPlayerLang(player));
                    if (response == null) {
                        player.sendMessage(enNow ? "[Raid] Server did not respond. No coins charged." : "[Рейд] Сервер не ответил. Монеты не списаны.");
                        return;
                    }
                    if (response.statusCode() == 200) {
                        ItemStack charge = createBreachChargeItem(1, getPlayerLang(player));
                        var leftovers = player.getInventory().addItem(charge);
                        if (!leftovers.isEmpty()) {
                            for (ItemStack leftover : leftovers.values()) {
                                player.getWorld().dropItemNaturally(player.getLocation(), leftover);
                            }
                        }
                        player.saveData();
                        player.playSound(player.getLocation(), Sound.ITEM_ARMOR_EQUIP_NETHERITE, 1.0f, 1.0f);
                        player.sendMessage(String.format(Locale.ROOT,
                            enNow ? "§a[Raid] Purchased Breach Charge for %,d coins! Right-click on an enemy private zone to arm."
                                  : "§a[Рейд] Пробивной заряд куплен за %,d монет! Нажмите ПКМ на блок в чужом привате для активации.",
                            RaidRules.CHARGE_PRICE));
                        if (player.isOnline() && player.getOpenInventory().getTopInventory().getHolder() instanceof RaidShopHolder) {
                            openRaidShopGui(player, true);
                        }
                    } else if (response.statusCode() == 402) {
                        player.sendMessage(String.format(Locale.ROOT,
                            enNow ? "§c[Raid] Insufficient coins! You need %,d coins and must keep at least 1,000 coins in reserve."
                                  : "§c[Рейд] Недостаточно монет! Нужно %,d монет и минимум 1,000 монет в резерве.",
                            RaidRules.CHARGE_PRICE));
                    } else {
                        player.sendMessage(enNow ? "[Raid] Cannot purchase Breach Charge at this time (" + response.statusCode() + ")." : "[Рейд] Не удалось купить Пробивной заряд (" + response.statusCode() + ").");
                    }
                });
            });
            return;
        }
        player.sendMessage(en ? "[Raid] Usage: /raid [buy|tnt|help]" : "[Рейд] Использование: /raid [buy|tnt|help]");
    }

    private void mineCommand(Player player, String[] args) {
        boolean en = isEnglish(getPlayerLang(player));
        if (args.length == 0 || args[0].equalsIgnoreCase("enter")) {
            if (isInPvpCombat(player)) {
                player.sendMessage(en
                    ? "§c[Mine] You cannot enter the Mining Dimension while in PvP combat!"
                    : "§c[Шахта] Нельзя войти в шахту в режиме PvP!");
                return;
            }
            UUID uuid = player.getUniqueId();
            if (activeMineExpeditions.containsKey(uuid)) {
                player.sendMessage(en ? "[Mine] You are already inside the Mining Dimension!" : "[Шахта] Вы уже находитесь в измерении шахты!");
                return;
            }
            String username = player.getName();
            player.sendMessage(en ? "[Mine] Checking expedition clearance..." : "[Шахта] Проверяем допуск к вылазке...");
            getServer().getScheduler().runTaskAsynchronously(this, () -> {
                var response = post(internalBase + "/mine/enter",
                    "{\"uuid\":\"" + uuid + "\",\"username\":\"" + jsonEscape(username) + "\"}", requestTimeout);
                getServer().getScheduler().runTask(this, () -> {
                    boolean enNow = isEnglish(getPlayerLang(player));
                    if (!player.isOnline() || isInPvpCombat(player)) {
                        if (player.isOnline()) {
                            player.sendMessage(enNow
                                ? "§c[Mine] Teleport cancelled: you entered PvP combat!"
                                : "§c[Шахта] Телепорт отменён: вы вступили в PvP-бой!");
                        }
                        return;
                    }
                    if (response == null || response.statusCode() != 200) {
                        player.sendMessage(enNow ? "[Mine] Cannot enter the mine right now. Try again shortly." : "[Шахта] Сейчас не удаётся войти в шахту. Попробуйте чуть позже.");
                        return;
                    }
                    try {
                        var json = com.google.gson.JsonParser.parseString(response.body()).getAsJsonObject();
                        boolean allowed = json.get("allowed").getAsBoolean();
                        if (!allowed) {
                            long remaining = json.get("cooldown_remaining").getAsLong();
                            player.sendMessage(enNow
                                ? "§c[Mine] The Mining Dimension is on cooldown! Available in: §e" + ExpeditionRules.formatDuration(remaining) + "§c."
                                : "§c[Шахта] Вылазка в шахту на перезарядке! Доступно через: §e" + ExpeditionRules.formatDuration(remaining) + "§c.");
                            return;
                        }
                        World mineWorld = getServer().getWorld("mine_world");
                        if (mineWorld == null) {
                            player.sendMessage(enNow ? "[Mine] Mining world is not loaded. Contact operator." : "[Шахта] Мир шахты не загружен. Сообщите администратору.");
                            return;
                        }
                        Location spawn = getSafeCaveSpawn(mineWorld);
                        int spawnChunkX = spawn.getBlockX() >> 4;
                        int spawnChunkZ = spawn.getBlockZ() >> 4;
                        for (int cx = spawnChunkX - 1; cx <= spawnChunkX + 1; cx++) {
                            for (int cz = spawnChunkZ - 1; cz <= spawnChunkZ + 1; cz++) {
                                sanitizeMineChunk(mineWorld.getChunkAt(cx, cz));
                            }
                        }
                        lightMineSpawnArea(mineWorld, spawn);
                        clearHostileMobsNear(spawn, 30.0);
                        mineReturnLocations.put(uuid, player.getLocation().clone());
                        player.teleport(spawn);
                        long expires = System.currentTimeMillis() + 300_000L;
                        activeMineExpeditions.put(uuid, expires);
                        var bossBar = net.kyori.adventure.bossbar.BossBar.bossBar(
                            Component.text(enNow ? "⏳ [Mine Expedition] 05:00 remaining" : "⏳ [Вылазка в шахту] Осталось: 05:00"),
                            1.0f,
                            net.kyori.adventure.bossbar.BossBar.Color.BLUE,
                            net.kyori.adventure.bossbar.BossBar.Overlay.PROGRESS
                        );
                        player.showBossBar(bossBar);
                        expeditionBossBars.put(uuid, bossBar);
                        player.playSound(player.getLocation(), org.bukkit.Sound.ENTITY_PLAYER_LEVELUP, 1.0f, 1.0f);
                        player.sendMessage(enNow ? "§a[Mine] Welcome to the Mining Caverns!" : "§a[Шахта] Добро пожаловать в добывающие пещеры!");
                        player.sendMessage(enNow ? "§eYou have 5 minutes to harvest fuel crystals. Watch out for cave monsters!" : "§eУ вас есть 5 минут на добычу топливных кристаллов. Остерегайтесь монстров!");
                        player.sendMessage(enNow ? "§7Type /mine leave at any time to return safely." : "§7Напишите /mine leave в любой момент, чтобы вернуться на поверхность.");
                    } catch (Exception e) {
                        player.sendMessage(enNow ? "[Mine] Error reading expedition clearance." : "[Шахта] Ошибка чтения ответа сервера.");
                    }
                });
            });
            return;
        }
        if (args[0].equalsIgnoreCase("time")) {
            UUID uuid = player.getUniqueId();
            Long expires = activeMineExpeditions.get(uuid);
            if (expires != null) {
                long left = Math.max(0, (expires - System.currentTimeMillis()) / 1000L);
                player.sendMessage(en
                    ? "§e[Mine] Expedition time remaining: §a" + ExpeditionRules.formatDuration(left)
                    : "§e[Шахта] До конца вылазки осталось: §a" + ExpeditionRules.formatDuration(left));
            } else {
                getServer().getScheduler().runTaskAsynchronously(this, () -> {
                    var response = get(internalBase + "/mine/status?uuid=" + uuid, requestTimeout);
                    getServer().getScheduler().runTask(this, () -> {
                        boolean enNow = isEnglish(getPlayerLang(player));
                        if (response == null || response.statusCode() != 200) {
                            player.sendMessage(enNow ? "[Mine] Cannot check status right now." : "[Шахта] Не удалось проверить статус вылазки.");
                            return;
                        }
                        try {
                            var json = com.google.gson.JsonParser.parseString(response.body()).getAsJsonObject();
                            boolean allowed = json.get("allowed").getAsBoolean();
                            if (allowed) {
                                player.sendMessage(enNow ? "§a[Mine] Expedition is ready! Type /mine enter to start." : "§a[Шахта] Вылазка готова! Введите /mine enter, чтобы начать.");
                            } else {
                                long rem = json.get("cooldown_remaining").getAsLong();
                                player.sendMessage(enNow ? "§e[Mine] Cooldown remaining: §c" + ExpeditionRules.formatDuration(rem) : "§e[Шахта] До следующей вылазки: §c" + ExpeditionRules.formatDuration(rem));
                            }
                        } catch (Exception ignored) {}
                    });
                });
            }
            return;
        }
        if (args[0].equalsIgnoreCase("leave")) {
            UUID uuid = player.getUniqueId();
            if (!activeMineExpeditions.containsKey(uuid)) {
                player.sendMessage(en ? "[Mine] You are not currently in the Mining Dimension." : "[Шахта] Вы сейчас не в измерении шахты.");
                return;
            }
            endMineExpedition(player, en ? "You returned safely to the surface." : "Вы благополучно вернулись на поверхность.");
            return;
        }
        if (args[0].equalsIgnoreCase("shop")) {
            minershopCommand(player, new String[]{});
            return;
        }
        player.sendMessage(en ? "[Mine] Usage: /mine [enter|time|leave|shop]" : "[Шахта] Использование: /mine [enter|time|leave|shop]");
    }

    private void openMinerShopGui(Player player) {
        UUID uuid = player.getUniqueId();
        String lang = getPlayerLang(player);
        boolean en = isEnglish(lang);
        player.sendMessage(en ? "§e[Miners] Opening Prospector Equipment shop..." : "§e[Шахтёры] Открытие мастерской старателя...");
        getServer().getScheduler().runTaskAsynchronously(this, () -> {
            long coins = 0L;
            var balResp = post(internalBase + "/balance", "{\"uuid\":\"" + uuid + "\"}", requestTimeout);
            if (balResp != null && balResp.statusCode() == 200) {
                coins = parseBalanceCoins(balResp.body());
            }
            long finalCoins = coins;

            getServer().getScheduler().runTask(this, () -> {
                if (!player.isOnline()) return;

                MinerShopHolder holder = new MinerShopHolder(finalCoins);
                Inventory inv = org.bukkit.Bukkit.createInventory(holder, 27,
                    Component.text(en ? "§8Prospector Pickaxe Workshop" : "§8Мастерская кирок старателя"));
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

                // Balance info header at slot 4
                ItemStack bal = new ItemStack(Material.GOLD_INGOT);
                ItemMeta bm = bal.getItemMeta();
                if (bm != null) {
                    bm.displayName(Component.text(en ? "§6§lYour Coin Balance" : "§6§lВаш баланс монет"));
                    bm.lore(en ? List.of(
                        Component.text(String.format(Locale.ROOT, "§7Available: §6%,d coins", finalCoins)),
                        Component.text("§7Required reserve: §e1,000 coins"),
                        Component.text("§7Pickaxes mine Fuel Crystals inside §e/mine§7!")
                    ) : List.of(
                        Component.text(String.format(Locale.ROOT, "§7В кармане: §6%,d монет", finalCoins)),
                        Component.text("§7Несгораемый резерв: §e1,000 монет"),
                        Component.text("§7Кирки добывают топливные кристаллы в §e/mine§7!")
                    ));
                    bal.setItemMeta(bm);
                }
                inv.setItem(4, bal);

                // 4 Tiers: slots 10, 12, 14, 16
                int[] slots = {10, 12, 14, 16};
                for (int tier = 1; tier <= 4; tier++) {
                    int slot = slots[tier - 1];
                    ItemStack pickaxe = createProspectorPickaxeItem(tier, lang);
                    long price = PickaxeRules.pickaxePrice(tier);
                    long reserve = PickaxeRules.requiredReserve(tier);
                    boolean canAfford = finalCoins >= price + reserve;

                    ItemMeta meta = pickaxe.getItemMeta();
                    if (meta != null) {
                        List<Component> lore = new ArrayList<>();
                        if (meta.hasLore() && meta.lore() != null) {
                            lore.addAll(meta.lore());
                        }
                        lore.add(Component.text("§8-----------------------------"));
                        lore.add(Component.text(String.format(Locale.ROOT, en ? "§7Price: §6%,d coins" : "§7Цена: §6%,d монет", price)));
                        lore.add(Component.text(""));
                        if (canAfford) {
                            lore.add(Component.text(en ? "§a§l▶ Click to Purchase!" : "§a§l▶ Нажмите, чтобы купить!"));
                        } else {
                            lore.add(Component.text(reserve > 0
                                ? (en ? "§cInsufficient coins (1,000c reserve required)" : "§cНедостаточно монет (нужен резерв 1,000м)")
                                : (en ? "§cInsufficient coins" : "§cНедостаточно монет")));
                        }
                        meta.lore(lore);
                        pickaxe.setItemMeta(meta);
                    }
                    inv.setItem(slot, pickaxe);
                }

                player.openInventory(inv);
                player.playSound(player.getLocation(), Sound.BLOCK_ANVIL_USE, 0.8f, 1.2f);
            });
        });
    }

    private void handleMinerShopClick(Player player, MinerShopHolder holder, int slot) {
        int tier = switch (slot) {
            case 10 -> 1;
            case 12 -> 2;
            case 14 -> 3;
            case 16 -> 4;
            default -> 0;
        };
        if (tier == 0) return;

        boolean en = isEnglish(getPlayerLang(player));
        long price = PickaxeRules.pickaxePrice(tier);
        long reserve = PickaxeRules.requiredReserve(tier);
        if (holder.getCoinBalance() < price + reserve) {
            player.playSound(player.getLocation(), Sound.ENTITY_VILLAGER_NO, 1.0f, 0.8f);
            player.sendMessage(String.format(Locale.ROOT,
                reserve > 0
                    ? (en ? "§c[Miners] You need at least %,d coins (including 1,000c reserve) to purchase %s!"
                          : "§c[Шахтёры] Нужно минимум %,d монет (с учётом резерва 1,000м), чтобы купить «%s»!")
                    : (en ? "§c[Miners] You need at least %,d coins to purchase %s!"
                          : "§c[Шахтёры] Нужно минимум %,d монет, чтобы купить «%s»!"),
                price + reserve, PickaxeRules.pickaxeName(tier, en)));
            return;
        }

        player.closeInventory();
        minershopCommand(player, new String[]{"buy", String.valueOf(tier)});
    }

    private void minershopCommand(Player player, String[] args) {
        boolean en = isEnglish(getPlayerLang(player));
        if (args.length == 0 || args[0].equalsIgnoreCase("gui") || args[0].equalsIgnoreCase("menu")) {
            openMinerShopGui(player);
            return;
        }
        if (args.length == 2 && args[0].equalsIgnoreCase("buy")) {
            int tier;
            try {
                tier = Integer.parseInt(args[1].trim());
                if (tier < 1 || tier > 4) throw new NumberFormatException();
            } catch (Exception e) {
                player.sendMessage(en ? "[Miners] Tier must be between 1 and 4." : "[Шахтёры] Уровень должен быть от 1 до 4.");
                return;
            }
            UUID uuid = player.getUniqueId();
            String username = player.getName();
            player.sendMessage(en
                ? "[Miners] Purchasing Tier " + tier + " Prospector Pickaxe..."
                : "[Шахтёры] Покупаем кирку старателя " + tier + " ур....");
            getServer().getScheduler().runTaskAsynchronously(this, () -> {
                var response = post(internalBase + "/minershop/buy",
                    "{\"uuid\":\"" + uuid + "\",\"username\":\"" + jsonEscape(username) + "\",\"tier\":" + tier + "}", requestTimeout);
                getServer().getScheduler().runTask(this, () -> {
                    String langNow = getPlayerLang(player);
                    boolean enNow = isEnglish(langNow);
                    if (response == null) {
                        player.sendMessage(enNow ? "[Miners] Server did not respond. No coins charged." : "[Шахтёры] Сервер не ответил. Монеты не списаны.");
                        return;
                    }
                    if (response.statusCode() == 200) {
                        try {
                            var json = com.google.gson.JsonParser.parseString(response.body()).getAsJsonObject();
                            long price = json.get("price").getAsLong();
                            ItemStack pickaxe = createProspectorPickaxeItem(tier, langNow);
                            var leftovers = player.getInventory().addItem(pickaxe);
                            for (ItemStack leftover : leftovers.values()) {
                                player.getWorld().dropItemNaturally(player.getLocation(), leftover);
                            }
                            player.saveData();
                            player.playSound(player.getLocation(), org.bukkit.Sound.ITEM_ARMOR_EQUIP_NETHERITE, 1.0f, 1.0f);
                            player.sendMessage(String.format(Locale.ROOT,
                                enNow ? "[Miners] Purchased %s for %,d coins!"
                                      : "[Шахтёры] Куплено «%s» за %,d монет!",
                                PickaxeRules.pickaxeName(tier, enNow), price));
                        } catch (Exception e) {
                            player.sendMessage(enNow ? "[Miners] Error reading purchase response." : "[Шахтёры] Ошибка чтения ответа покупки.");
                        }
                    } else if (response.statusCode() == 402) {
                        long reserve = PickaxeRules.requiredReserve(tier);
                        player.sendMessage(reserve > 0
                            ? (enNow ? "[Miners] Insufficient coins! Keep at least 1,000 coins in reserve." : "[Шахтёры] Недостаточно монет! Оставьте хотя бы 1,000 монет в резерве.")
                            : (enNow ? "[Miners] Insufficient coins!" : "[Шахтёры] Недостаточно монет!"));
                    } else {
                        player.sendMessage(enNow ? "[Miners] Cannot purchase pickaxe at this time (" + response.statusCode() + ")." : "[Шахтёры] Не удалось купить кирку (" + response.statusCode() + ").");
                    }
                });
            });
            return;
        }
        player.sendMessage(en ? "[Miners] Usage: /minershop or /minershop buy <1-4>" : "[Шахтёры] Использование: /minershop или /minershop buy <1-4>");
    }

    private void openCoreGui(Player player, PlacedPrivateBlock clickedCore) {
        PlacedPrivateBlock core = clickedCore.clusterPrimary != null ? clickedCore.clusterPrimary : clickedCore;
        int chunks = PrivateRules.radiusToChunks(core.radius);
        boolean en = isEnglish(getPlayerLang(player));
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
        boolean en = player != null && isEnglish(getPlayerLang(player));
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
            Component.text("§7Stored Crystals: §e" + (core.tier1Seconds / 7200) + " §7(+" + (core.tier1Seconds % 7200) + "s leftover)"),
            Component.text(""),
            Component.text("§e[Click] §7Withdraw 1 Crystal (-2h)"),
            Component.text("§e[Shift-Click] §7Withdraw All Crystals")
        ) : List.of(
            Component.text("§7В очереди: §f" + ExpeditionRules.formatDuration(core.tier1Seconds) + (t1Active ? " §a[АКТИВНО]" : (core.tier1Seconds > 0 ? " §e[В ОЧЕРЕДИ]" : " §8[ПУСТО]"))),
            Component.text("§7Кристаллов: §e" + (core.tier1Seconds / 7200) + " §7(+" + (core.tier1Seconds % 7200) + "с остаток)"),
            Component.text(""),
            Component.text("§e[ЛКМ] §7Забрать 1 кристалл (-2ч)"),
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
            Component.text("§7Stored Crystals: §e" + (core.tier2Seconds / 10800) + " §7(+" + (core.tier2Seconds % 10800) + "s leftover)"),
            Component.text(""),
            Component.text("§e[Click] §7Withdraw 1 Crystal (-3h)"),
            Component.text("§e[Shift-Click] §7Withdraw All Crystals")
        ) : List.of(
            Component.text("§7В очереди: §f" + ExpeditionRules.formatDuration(core.tier2Seconds) + (t2Active ? " §a[АКТИВНО]" : (core.tier2Seconds > 0 ? " §e[В ОЧЕРЕДИ]" : " §8[ПУСТО]"))),
            Component.text("§7Кристаллов: §e" + (core.tier2Seconds / 10800) + " §7(+" + (core.tier2Seconds % 10800) + "с остаток)"),
            Component.text(""),
            Component.text("§e[ЛКМ] §7Забрать 1 кристалл (-3ч)"),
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
            Component.text("§7Stored Crystals: §e" + (core.tier3Seconds / 14400) + " §7(+" + (core.tier3Seconds % 14400) + "s leftover)"),
            Component.text(""),
            Component.text("§e[Click] §7Withdraw 1 Crystal (-4h)"),
            Component.text("§e[Shift-Click] §7Withdraw All Crystals")
        ) : List.of(
            Component.text("§7В очереди: §f" + ExpeditionRules.formatDuration(core.tier3Seconds) + (t3Active ? " §a[АКТИВНО]" : (core.tier3Seconds > 0 ? " §e[В ОЧЕРЕДИ]" : " §8[ПУСТО]"))),
            Component.text("§7Кристаллов: §e" + (core.tier3Seconds / 14400) + " §7(+" + (core.tier3Seconds % 14400) + "с остаток)"),
            Component.text(""),
            Component.text("§e[ЛКМ] §7Забрать 1 кристалл (-4ч)"),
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
            Component.text("§7Stored Crystals: §e" + (core.tier4Seconds / 21600) + " §7(+" + (core.tier4Seconds % 21600) + "s leftover)"),
            Component.text(""),
            Component.text("§e[Click] §7Withdraw 1 Crystal (-6h)"),
            Component.text("§e[Shift-Click] §7Withdraw All Crystals")
        ) : List.of(
            Component.text("§7В очереди: §f" + ExpeditionRules.formatDuration(core.tier4Seconds) + (t4Active ? " §a[АКТИВНО]" : (core.tier4Seconds > 0 ? " §e[В ОЧЕРЕДИ]" : " §8[ПУСТО]"))),
            Component.text("§7Кристаллов: §e" + (core.tier4Seconds / 21600) + " §7(+" + (core.tier4Seconds % 21600) + "с остаток)"),
            Component.text(""),
            Component.text("§e[ЛКМ] §7Забрать 1 кристалл (-6ч)"),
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
            Component.text(String.format(Locale.ROOT, "§6  - Ember Shard (T1): §7+2h (%dx%d chunks / %dx%d)", c1, c1, s1, s1)),
            Component.text(String.format(Locale.ROOT, "§b  - Cobalt Crystal (T2): §7+3h (%dx%d chunks / %dx%d)", c2, c2, s2, s2)),
            Component.text(String.format(Locale.ROOT, "§c  - Crimson Core (T3): §7+4h (%dx%d chunks / %dx%d)", c3, c3, s3, s3)),
            Component.text(String.format(Locale.ROOT, "§d  - Astral Void Crystal (T4): §7+6h (%dx%d chunks / %dx%d)", c4, c4, s4, s4))
        ) : List.of(
            Component.text("§7• Нажмите воронку с кристаллом на курсоре"),
            Component.text("§7• Или нажмите воронку, чтобы взять из инвентаря"),
            Component.text("§7• Или Shift-ЛКМ по кристаллу в инвентаре"),
            Component.text(""),
            Component.text(String.format(Locale.ROOT, "§7Радиусы по уровням (%d/3 ядра):", cores)),
            Component.text(String.format(Locale.ROOT, "§6  - Угольный осколок (1 ур.): §7+2ч (%d×%d чанк. / %d×%d)", c1, c1, s1, s1)),
            Component.text(String.format(Locale.ROOT, "§b  - Кобальтовый кристалл (2 ур.): §7+3ч (%d×%d чанк. / %d×%d)", c2, c2, s2, s2)),
            Component.text(String.format(Locale.ROOT, "§c  - Багровое ядро (3 ур.): §7+4ч (%d×%d чанк. / %d×%d)", c3, c3, s3, s3)),
            Component.text(String.format(Locale.ROOT, "§d  - Астральный кристалл (4 ур.): §7+6ч (%d×%d чанк. / %d×%d)", c4, c4, s4, s4))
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

    private int getFuelCrystalTier(ItemStack item) {
        if (item == null || !item.hasItemMeta()) return 0;
        var pdc = item.getItemMeta().getPersistentDataContainer();
        var key = new NamespacedKey(this, "fuel_tier");
        if (pdc.has(key, org.bukkit.persistence.PersistentDataType.INTEGER)) {
            Integer val = pdc.get(key, org.bukkit.persistence.PersistentDataType.INTEGER);
            return val != null ? val : 0;
        }
        return 0;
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
            tr(player,
                "§a[Приват] Добавлено топливо %d ур. (+%s)! Активный уровень: %d ур. (%d×%d чанков) | Всего осталось: %s",
                "§a[Private] Deposited Tier %d fuel (+%s)! Current active tier: Tier %d (%dx%d chunks) | Total remaining: %s"),
            fuelTier, ExpeditionRules.formatDuration(actualAdded), liveCore.fuelTier, chunks, chunks, ExpeditionRules.formatDuration(liveCore.fuelSeconds)));
        if (topInv != null) {
            updateCoreGuiItems(player, topInv, liveCore);
        }
    }

    private Location getSafeCaveSpawn(World world) {
        return getRandomCaveSpawn(world);
    }

    private Location getRandomCaveSpawn(World world) {
        java.util.concurrent.ThreadLocalRandom rng = java.util.concurrent.ThreadLocalRandom.current();

        for (int attempt = 0; attempt < 12; attempt++) {
            // Pick a random direction and distance (250 to 4000 blocks from origin)
            double angle = rng.nextDouble() * 2.0 * Math.PI;
            double distance = 250.0 + rng.nextDouble() * 3750.0;
            int centerX = (int) (distance * Math.cos(angle));
            int centerZ = (int) (distance * Math.sin(angle));

            // Sample random positions in this area
            for (int sample = 0; sample < 16; sample++) {
                int testX = centerX + rng.nextInt(-48, 49);
                int testZ = centerZ + rng.nextInt(-48, 49);

                world.getChunkAt(testX >> 4, testZ >> 4);

                int surfaceY = world.getHighestBlockYAt(testX, testZ);
                int startY = Math.min(surfaceY - 14, 45);
                int endY = Math.max(world.getMinHeight() + 8, -55);

                for (int y = startY; y >= endY; y--) {
                    Location candidate = new Location(world, testX + 0.5, y, testZ + 0.5);
                    if (isSafeCaveSpot(candidate)) {
                        return candidate;
                    }
                }
            }
        }

        // Fallback: If no open cavern was found after 12 attempts across the world,
        // carve out a safe underground grotto at a new random location.
        double angle = rng.nextDouble() * 2.0 * Math.PI;
        double distance = 400.0 + rng.nextDouble() * 2600.0;
        int cx = (int) (distance * Math.cos(angle));
        int cz = (int) (distance * Math.sin(angle));
        int cy = 12;

        world.getChunkAt(cx >> 4, cz >> 4);
        for (int dx = -3; dx <= 3; dx++) {
            for (int dz = -3; dz <= 3; dz++) {
                world.getBlockAt(cx + dx, cy - 1, cz + dz).setType(Material.DEEPSLATE);
                for (int dy = 0; dy <= 3; dy++) {
                    world.getBlockAt(cx + dx, cy + dy, cz + dz).setType(Material.CAVE_AIR);
                }
                world.getBlockAt(cx + dx, cy + 4, cz + dz).setType(Material.STONE);
            }
        }
        world.getBlockAt(cx - 2, cy + 1, cz).setType(Material.TORCH);
        world.getBlockAt(cx + 2, cy + 1, cz).setType(Material.TORCH);
        world.getBlockAt(cx, cy + 1, cz - 2).setType(Material.TORCH);
        world.getBlockAt(cx, cy + 1, cz + 2).setType(Material.TORCH);

        return new Location(world, cx + 0.5, cy, cz + 0.5);
    }

    private boolean isSafeCaveSpot(Location loc) {
        if (loc == null || loc.getWorld() == null) return false;
        World w = loc.getWorld();
        int x = loc.getBlockX();
        int y = loc.getBlockY();
        int z = loc.getBlockZ();
        if (y <= w.getMinHeight() + 5 || y >= w.getMaxHeight() - 10) return false;

        Block feet = w.getBlockAt(x, y, z);
        Block head = w.getBlockAt(x, y + 1, z);
        Block ground = w.getBlockAt(x, y - 1, z);

        boolean feetAir = feet.getType().isAir() || feet.getType() == Material.CAVE_AIR;
        boolean headAir = head.getType().isAir() || head.getType() == Material.CAVE_AIR;
        if (!feetAir || !headAir) return false;

        Material gType = ground.getType();
        if (!gType.isSolid() || gType == Material.LAVA || gType == Material.WATER || gType == Material.BEDROCK || gType == Material.FIRE) {
            return false;
        }

        // Check 1 block perimeter for lava or fire hazards
        for (int dx = -1; dx <= 1; dx++) {
            for (int dz = -1; dz <= 1; dz++) {
                Material m = w.getBlockAt(x + dx, y, z + dz).getType();
                Material below = w.getBlockAt(x + dx, y - 1, z + dz).getType();
                if (m == Material.LAVA || below == Material.LAVA || m == Material.FIRE) {
                    return false;
                }
            }
        }

        return true;
    }

    private void lightMineSpawnArea(World world, Location spawn) {
        if (world == null || spawn == null) return;
        int sx = spawn.getBlockX();
        int sy = spawn.getBlockY();
        int sz = spawn.getBlockZ();

        for (int dx = -5; dx <= 5; dx += 2) {
            for (int dz = -5; dz <= 5; dz += 2) {
                int x = sx + dx;
                int z = sz + dz;
                for (int y = sy - 2; y <= sy + 4; y++) {
                    Block block = world.getBlockAt(x, y, z);
                    Block below = world.getBlockAt(x, y - 1, z);
                    if ((block.getType().isAir() || block.getType() == Material.CAVE_AIR)
                        && below.getType().isSolid()
                        && below.getType() != Material.LAVA
                        && below.getType() != Material.TORCH
                        && below.getType() != Material.LANTERN) {
                        block.setType(Material.TORCH);
                        break;
                    }
                }
            }
        }
    }

    private void clearHostileMobsNear(Location loc, double radius) {
        if (loc == null || loc.getWorld() == null) return;
        for (org.bukkit.entity.Entity entity : loc.getWorld().getNearbyEntities(loc, radius, radius, radius)) {
            if (entity instanceof org.bukkit.entity.Monster || entity instanceof org.bukkit.entity.Slime || entity instanceof org.bukkit.entity.Phantom) {
                entity.remove();
            }
        }
    }

    private void sanitizeMineChunk(Chunk chunk) {
        if (chunk == null || !chunk.getWorld().getName().equals("mine_world")) return;
        var pdc = chunk.getPersistentDataContainer();
        var key = new NamespacedKey(this, "ores_sanitized");
        if (pdc.has(key, org.bukkit.persistence.PersistentDataType.BYTE)) {
            return;
        }
        pdc.set(key, org.bukkit.persistence.PersistentDataType.BYTE, (byte) 1);

        int minHeight = Math.max(chunk.getWorld().getMinHeight(), -64);
        int maxHeight = Math.min(chunk.getWorld().getMaxHeight(), 80);
        for (int x = 0; x < 16; x++) {
            for (int z = 0; z < 16; z++) {
                for (int y = minHeight; y <= maxHeight; y++) {
                    Block b = chunk.getBlock(x, y, z);
                    Material type = b.getType();
                    if (FuelRules.isNonFuelOre(type.name())) {
                        boolean deep = type.name().contains("DEEPSLATE") || y < 0;
                        b.setType(deep ? Material.DEEPSLATE : Material.STONE, false);
                    }
                }
            }
        }
    }

    /**
     * Bedrock clients that join through Geyser predict their own block changes
     * and only correct themselves when the server sends the real block back. A
     * cancelled Bukkit event sends no correction, so a refused break leaves a
     * client-side hole the server still has: the player then walks into the
     * block and is pushed back out of it (Java clients roll the prediction back
     * on their own). Hand the authoritative block back on every refusal.
     */
    private void resyncBlockForClient(Player player, Block block) {
        if (player == null || block == null || !player.isOnline()) return;
        player.sendBlockChange(block.getLocation(), block.getBlockData());
    }

    /**
     * The same problem in reverse for a refused placement: the Bedrock client
     * keeps the block it thinks it placed. The event fires before the server
     * applies the change, so re-read the real block on the next tick instead of
     * guessing what was there.
     */
    private void resyncBlockNextTick(Player player, Block block) {
        if (player == null || block == null) return;
        Location location = block.getLocation().clone();
        getServer().getScheduler().runTask(this, () -> {
            if (!player.isOnline() || location.getWorld() == null) return;
            player.sendBlockChange(location, location.getBlock().getBlockData());
        });
    }

    private int getProspectorPickaxeTier(ItemStack item) {
        if (item == null || item.getType().isAir() || !item.hasItemMeta()) return 0;
        var pdc = item.getItemMeta().getPersistentDataContainer();
        var key = new NamespacedKey(this, "prospector_tier");
        return pdc.has(key, org.bukkit.persistence.PersistentDataType.INTEGER)
            ? pdc.get(key, org.bukkit.persistence.PersistentDataType.INTEGER)
            : 0;
    }

    @EventHandler(priority = EventPriority.NORMAL, ignoreCancelled = true)
    public void onProspectorBlockDamage(org.bukkit.event.block.BlockDamageEvent event) {
        Player player = event.getPlayer();
        int tier = getProspectorPickaxeTier(event.getItemInHand());
        if (!PickaxeRules.canUseInWorld(tier, event.getBlock().getWorld().getName())) {
            event.setCancelled(true);
            player.sendActionBar(Component.text(tr(player,
                "§c[Шахта] Кирки старателя работают только в измерении шахты (/mine)!",
                "§c[Mine] Prospector pickaxes only work in the Mining Dimension (/mine)!")));
        }
    }

    @EventHandler(priority = EventPriority.NORMAL, ignoreCancelled = true)
    public void onProspectorEntityDamage(EntityDamageByEntityEvent event) {
        if (!(event.getDamager() instanceof Player attacker)) return;
        int tier = getProspectorPickaxeTier(attacker.getInventory().getItemInMainHand());
        if (!PickaxeRules.canUseInWorld(tier, attacker.getWorld().getName())) {
            event.setCancelled(true);
            attacker.sendActionBar(Component.text(tr(attacker,
                "§c[Шахта] Кирки старателя работают только в измерении шахты (/mine)!",
                "§c[Mine] Prospector pickaxes only work in the Mining Dimension (/mine)!")));
        }
    }

    @EventHandler(priority = EventPriority.NORMAL, ignoreCancelled = true)
    public void onProspectorEnchant(EnchantItemEvent event) {
        if (getProspectorPickaxeTier(event.getItem()) > 0) {
            event.setCancelled(true);
            event.getEnchanter().sendMessage(tr(event.getEnchanter(),
                "§c[Шахта] Кирки старателя нельзя зачаровывать!",
                "§c[Mine] Prospector pickaxes cannot be enchanted!"));
        }
    }

    @EventHandler(priority = EventPriority.NORMAL)
    public void onProspectorCraft(org.bukkit.event.inventory.PrepareItemCraftEvent event) {
        for (ItemStack item : event.getInventory().getMatrix()) {
            if (getProspectorPickaxeTier(item) > 0) {
                event.getInventory().setResult(null);
                return;
            }
        }
    }

    @EventHandler(priority = EventPriority.NORMAL)
    public void onProspectorAnvil(org.bukkit.event.inventory.PrepareAnvilEvent event) {
        for (ItemStack item : event.getInventory().getContents()) {
            if (getProspectorPickaxeTier(item) > 0) {
                event.setResult(null);
                return;
            }
        }
    }

    @EventHandler(priority = EventPriority.NORMAL)
    public void onProspectorGrindstone(org.bukkit.event.inventory.PrepareGrindstoneEvent event) {
        for (ItemStack item : event.getInventory().getContents()) {
            if (getProspectorPickaxeTier(item) > 0) {
                event.setResult(null);
                return;
            }
        }
    }

    @EventHandler(priority = EventPriority.NORMAL)
    public void onProspectorSmithing(org.bukkit.event.inventory.PrepareSmithingEvent event) {
        for (ItemStack item : event.getInventory().getContents()) {
            if (getProspectorPickaxeTier(item) > 0) {
                event.setResult(null);
                return;
            }
        }
    }

    @EventHandler(priority = EventPriority.NORMAL, ignoreCancelled = true)
    public void onPrivateBlockBreak(BlockBreakEvent event) {
        Player player = event.getPlayer();
        Block block = event.getBlock();
        if (!isAuthenticated(player)) {
            event.setCancelled(true);
            resyncBlockForClient(player, block);
            return;
        }
        String worldName = block.getWorld().getName();

        if (worldName.equals("mine_world")) {
            int oreTier = FuelRules.oreTier(block.getType().name());
            if (oreTier > 0) {
                int pickaxeTier = getProspectorPickaxeTier(player.getInventory().getItemInMainHand());
                if (!PickaxeRules.canMineTier(pickaxeTier, oreTier)) {
                    event.setCancelled(true);
                    resyncBlockForClient(player, block);
                    boolean en = isEnglish(getPlayerLang(player));
                    player.sendMessage(en
                        ? "§c[Mine] You need a " + PickaxeRules.pickaxeName(oreTier, true) + " to extract this fuel crystal!"
                        : "§c[Шахта] Для добычи этого кристалла нужна «" + PickaxeRules.pickaxeName(oreTier, false) + "»!");
                    player.playSound(player.getLocation(), org.bukkit.Sound.BLOCK_ANVIL_LAND, 0.5f, 0.5f);
                    return;
                }
                event.setCancelled(true);
                Material orig = block.getType();
                block.setType(Material.BEDROCK);
                block.getWorld().dropItemNaturally(block.getLocation().add(0.5, 0.5, 0.5), createFuelCrystalItem(oreTier, getPlayerLang(player)));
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
                resyncBlockForClient(player, block);
                return;
            }
            // Allow breaking to navigate the cavern, but drop no items and give no exp!
            event.setDropItems(false);
            event.setExpToDrop(0);
            return;
        }

        int heldProspectorTier = getProspectorPickaxeTier(player.getInventory().getItemInMainHand());
        if (!PickaxeRules.canUseInWorld(heldProspectorTier, worldName)) {
            event.setCancelled(true);
            resyncBlockForClient(player, block);
            player.sendActionBar(Component.text(tr(player,
                "§c[Шахта] Кирки старателя работают только в измерении шахты (/mine)!",
                "§c[Mine] Prospector pickaxes only work in the Mining Dimension (/mine)!")));
            return;
        }

        PlacedPrivateBlock core = getPlacedCoreAt(block.getLocation());
        if (core != null) {
            if (!core.ownerUuid.equals(player.getUniqueId())) {
                event.setCancelled(true);
                resyncBlockForClient(player, block);
                player.sendMessage(tr(player,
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
                    createRaidTntItem(1, getPlayerLang(player))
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
            resyncBlockForClient(player, block);
            if (breach != null) {
                player.sendActionBar(Component.text(tr(player,
                    "§c[Рейд] Можно ломать только блоки, которые вы сами поставили во время рейда!",
                    "§c[Raid] You can only break blocks you placed during the raid!")));
            } else {
                player.sendActionBar(Component.text(tr(player,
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
            resyncBlockNextTick(player, block);
            return;
        }
        String worldName = block.getWorld().getName();

        if (worldName.equals("mine_world")) {
            event.setCancelled(true);
            resyncBlockNextTick(player, block);
            player.sendMessage(tr(player,
                "§c[Шахта] Нельзя ставить блоки в измерении шахты!",
                "§c[Mine] You cannot place blocks in the Mining Dimension!"));
            return;
        }

        ItemStack item = event.getItemInHand();
        if (item != null && item.hasItemMeta()) {
            var pdc = item.getItemMeta().getPersistentDataContainer();
            if (pdc.has(new NamespacedKey(this, "breach_charge"), org.bukkit.persistence.PersistentDataType.BYTE)) {
                event.setCancelled(true);
                resyncBlockNextTick(player, block);
                return;
            }
            int blockIndex = getProtectionCoreIndex(item);
            if (blockIndex > 0) {
                UUID itemOwner = getProtectionCoreOwner(item);
                if (itemOwner != null && !itemOwner.equals(player.getUniqueId())) {
                    event.setCancelled(true);
                    resyncBlockNextTick(player, block);
                    item.setAmount(0);
                    player.sendMessage(tr(player,
                        "§c[Приват] Это чужое Ядро привата — оно привязано к владельцу.",
                        "§c[Private] That Protection Core belongs to another player and cannot be placed."));
                    return;
                }

                if (!privateOwnershipLoaded) {
                    event.setCancelled(true);
                    resyncBlockNextTick(player, block);
                    loadAllPlacedPrivateBlocks();
                    player.sendMessage(tr(player,
                        "§e[Приват] Данные приватов загружаются, повторите установку через пару секунд.",
                        "§e[Private] Syncing ownership data, please try placing again in a moment."));
                    return;
                }

                OwnedPrivateMeta ownedMeta = ownedPrivateBlocks.get(player.getUniqueId() + ":" + blockIndex);
                if (ownedMeta == null) {
                    event.setCancelled(true);
                    resyncBlockNextTick(player, block);
                    item.setAmount(0);
                    player.sendMessage(tr(player,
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
                    resyncBlockNextTick(player, block);
                    player.sendMessage(tr(player,
                        "§c[Приват] Нельзя ставить ядро так близко к привату игрока " + overlapping.ownerName + " (зоны пересекаются)!",
                        "§c[Private] You cannot place a core whose protection zone overlaps " + overlapping.ownerName + "'s territory!"));
                    return;
                }

                PlacedPrivateBlock alreadyPlaced = getPlacedBlockByUserAndIndex(player.getUniqueId(), blockIndex);
                if (alreadyPlaced != null && alreadyPlaced.placed) {
                    World oldW = getServer().getWorld(alreadyPlaced.world);
                    if (oldW != null && oldW.getBlockAt(alreadyPlaced.x, alreadyPlaced.y, alreadyPlaced.z).getType() == Material.LODESTONE) {
                        event.setCancelled(true);
                        resyncBlockNextTick(player, block);
                        player.sendMessage(String.format(Locale.ROOT,
                            tr(player,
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
                questProgress(player, "starter_private", 8, 1);
                block.getWorld().spawnParticle(Particle.TOTEM_OF_UNDYING, loc.clone().add(0.5, 0.5, 0.5), 25);
                player.playSound(loc, org.bukkit.Sound.BLOCK_BEACON_ACTIVATE, 1.0f, 1.0f);
                if (pb.clusterCoreCount > 1 && pb.clusterPrimary != null) {
                    int chunks = PrivateRules.radiusToChunks(pb.clusterPrimary.radius);
                    player.sendMessage(String.format(Locale.ROOT,
                        tr(player,
                            "§a[Приват] Ядро привата #%d объединено (%d/3 ядра)! Общая зона расширена до %d×%d чанков.",
                            "§a[Private] Linked Protection Core #%d (%d/3 cores)! Shared zone expanded to %dx%d chunks."),
                        blockIndex, pb.clusterCoreCount, chunks, chunks));
                } else {
                    player.sendMessage(tr(player,
                        "§6[Приват] Ядро привата установлено!",
                        "§6[Private] Protection core placed!"));
                    player.sendMessage(tr(player,
                        "§eНажмите ПКМ по ядру, чтобы заправить топливные кристаллы и расширить зону.",
                        "§eRight-click the core to deposit fuel crystals and expand your zone."));
                }
                return;
            }
        }

        PlacedPrivateBlock pb = getProtectingBlock(block.getLocation());
        if (isRaidTnt(item)) {
            boolean inZone = pb != null;
            boolean isMember = pb != null && canAccessZone(player.getUniqueId(), pb);
            boolean underRaid = pb != null && activeBreaches.containsKey(pb.id);
            if (!PrivateRules.canPlaceRaidTnt(inZone, isMember, underRaid)) {
                event.setCancelled(true);
                resyncBlockNextTick(player, block);
                if (!inZone) {
                    player.sendMessage(tr(player,
                        "§c[Рейд] Рейдовый динамит можно ставить только в чужом привате во время рейда!",
                        "§c[Raid] Raid TNT can only be placed inside an enemy private zone during a raid!"));
                } else if (isMember) {
                    player.sendMessage(tr(player,
                        "§c[Рейд] Нельзя ставить Рейдовый динамит в своём или союзном привате!",
                        "§c[Raid] You cannot place Raid TNT inside your own or allied territory!"));
                } else {
                    player.sendMessage(tr(player,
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
                    resyncBlockNextTick(player, block);
                    player.sendMessage(tr(player,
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
                resyncBlockNextTick(player, block);
                player.sendActionBar(Component.text(tr(player,
                    "§c[Рейд] Этот блок нельзя ставить во время рейда!",
                    "§c[Raid] This block cannot be placed during a raid!")));
                return;
            }
            event.setCancelled(true);
            resyncBlockNextTick(player, block);
            player.sendActionBar(Component.text(tr(player,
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
                    player.sendActionBar(Component.text(tr(player,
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
                    player.sendMessage(tr(player,
                        "§c[Рейд] Пробивной заряд можно ставить только в активном чужом привате!",
                        "§c[Raid] Breach Charges can only be armed inside an active enemy territory!"));
                    return;
                }
                if (canAccessZone(player.getUniqueId(), targetZone)) {
                    player.sendMessage(tr(player,
                        "§c[Рейд] Нельзя начать рейд на свой или союзный приват!",
                        "§c[Raid] You cannot raid your own or allied territory!"));
                    return;
                }
                if (activeBreaches.containsKey(targetZone.id)) {
                    player.sendMessage(tr(player,
                        "§c[Рейд] Этот приват уже под рейдом!",
                        "§c[Raid] This zone is already breached!"));
                    return;
                }
                boolean alreadyPrimed = primedCharges.stream().anyMatch(pc -> pc.zoneId.equals(targetZone.id));
                if (alreadyPrimed) {
                    player.sendMessage(tr(player,
                        "§c[Рейд] На этом привате уже тикает Пробивной заряд!",
                        "§c[Raid] A breach charge is already ticking on this zone!"));
                    return;
                }

                hand.setAmount(hand.getAmount() - 1);
                Location armLoc = block.getLocation().clone().add(0.5, 0.5, 0.5);
                primedCharges.add(new PrimedCharge(targetZone.id, armLoc, player.getUniqueId(), player.getName(), RaidRules.FUSE_SECONDS));
                block.getWorld().playSound(armLoc, Sound.ENTITY_TNT_PRIMED, 1.0f, 1.0f);
                player.sendMessage(tr(player,
                    "§c§l[Рейд] Пробивной заряд установлен! Взрыв через " + RaidRules.FUSE_SECONDS + " сек. Отойдите!",
                    "§c§l[Raid] Breach Charge armed! Detonation in " + RaidRules.FUSE_SECONDS + " seconds! Stand back!"));

                Player owner = getServer().getPlayer(targetZone.ownerUuid);
                if (owner != null && owner.isOnline()) {
                    owner.sendMessage(String.format(Locale.ROOT,
                        tr(owner,
                            "§4§l[ТРЕВОГА РЕЙДА] §cВаш приват (%d, %d, %d) штурмует %s! 10 секунд до прорыва!",
                            "§4§l[RAID ALERT] §cYour base at (%d, %d, %d) is being breached by %s! 10 seconds until breach!"),
                        targetZone.x, targetZone.y, targetZone.z, player.getName()));
                    owner.playSound(owner.getLocation(), Sound.ENTITY_WITHER_SPAWN, 1.0f, 0.5f);
                }
                for (UUID memberUuid : targetZone.members) {
                    Player member = getServer().getPlayer(memberUuid);
                    if (member != null && member.isOnline()) {
                        member.sendMessage(String.format(Locale.ROOT,
                            tr(member,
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
                boolean en = isEnglish(getPlayerLang(player));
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
                        player.sendActionBar(Component.text(tr(player,
                            "§c[Приват] Сундуки закрыты! Начните рейд с помощью Пробивного заряда, чтобы их открыть.",
                            "§c[Protected] Containers are locked! Arm a Breach Charge to raid them.")));
                    } else {
                        player.sendActionBar(Component.text(tr(player,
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
                int fuelTier = getFuelCrystalTier(item);
                if (fuelTier > 0) {
                    event.setCancelled(true);
                    PlacedPrivateBlock liveCore = core.effectivePrimary();
                    if (!liveCore.canDepositCrystal(fuelTier)) {
                        player.sendMessage(tr(player,
                            "§c[Приват] Бак топлива Tier " + fuelTier + " уже заполнен до максимума (72ч)!",
                            "§c[Private] Tier " + fuelTier + " fuel tank is already at maximum capacity (72h)!"));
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
                    player.sendMessage(tr(player,
                        "§c[Приват] Недостаточно топлива " + tier + " ур., чтобы забрать кристалл (нужно " + ExpeditionRules.formatDuration(duration) + ").",
                        "§c[Private] Not enough Tier " + tier + " fuel to withdraw a crystal (requires " + ExpeditionRules.formatDuration(duration) + ")."));
                    player.playSound(player.getLocation(), org.bukkit.Sound.BLOCK_NOTE_BLOCK_BASS, 1.0f, 0.5f);
                    return;
                }

                int count = event.isShiftClick() ? (int)(currentSeconds / duration) : 1;
                if (liveCore.withdrawFuel(tier, count)) {
                    updateOwnedMetaFromBlock(liveCore);
                    syncPrivateFuelDeltaAsync(liveCore, tier, -(duration * count));
                    String lang = getPlayerLang(player);
                    for (int i = 0; i < count; i++) {
                        var leftovers = player.getInventory().addItem(createFuelCrystalItem(tier, lang));
                        for (ItemStack leftover : leftovers.values()) {
                            player.getWorld().dropItemNaturally(player.getLocation(), leftover);
                        }
                    }
                    player.playSound(player.getLocation(), org.bukkit.Sound.ENTITY_ITEM_PICKUP, 1.0f, 1.2f);
                    player.sendMessage(String.format(Locale.ROOT,
                        tr(player,
                            "§a[Приват] Выдано кристаллов %2$d ур.: %1$d шт.! Осталось этого уровня: %4$s",
                            "§a[Private] Withdrew %d Tier %d crystal%s! Remaining tier fuel: %s"),
                        count, tier, (count > 1 ? "s" : ""), ExpeditionRules.formatDuration(liveCore.getTierSeconds(tier))));
                    updateCoreGuiItems(player, topInv, liveCore);
                }
                return;
            }

            if (slot == 15) {
                ItemStack cursor = event.getCursor();
                int fuelTier = getFuelCrystalTier(cursor);
                if (fuelTier > 0) {
                    if (!liveCore.canDepositCrystal(fuelTier)) {
                        player.sendMessage(tr(player,
                            "§c[Приват] Бак топлива Tier " + fuelTier + " уже заполнен до максимума (72ч)!",
                            "§c[Private] Tier " + fuelTier + " fuel tank is already at maximum capacity (72h)!"));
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
                    int itTier = getFuelCrystalTier(it);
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
                    player.sendMessage(tr(player,
                        "§c[Приват] Все найденные кристаллы относятся к тирам, которые уже заполнены до 72ч!",
                        "§c[Private] Available crystals belong to tiers already at the 72h cap!"));
                    player.playSound(player.getLocation(), Sound.BLOCK_NOTE_BLOCK_BASS, 1.0f, 0.5f);
                    return;
                }

                player.sendMessage(tr(player,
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

    @EventHandler
    public void onMineChunkLoad(org.bukkit.event.world.ChunkLoadEvent event) {
        if (event.getWorld().getName().equals("mine_world")) {
            sanitizeMineChunk(event.getChunk());
        }
    }

    @EventHandler(priority = EventPriority.NORMAL, ignoreCancelled = true)
    public void onMineBucketEmpty(PlayerBucketEmptyEvent event) {
        Player player = event.getPlayer();
        if (!isAuthenticated(player)) {
            event.setCancelled(true);
            return;
        }
        if (event.getBlock().getWorld().getName().equals("mine_world")) {
            event.setCancelled(true);
            player.sendActionBar(Component.text(tr(player,
                "§c[Шахта] Нельзя разливать жидкости в измерении шахты!",
                "§c[Mine] You cannot place liquids in the Mining Dimension!")));
            return;
        }
        Block targetBlock = event.getBlock();
        PlacedPrivateBlock pb = getProtectingBlock(targetBlock.getLocation());
        if (pb == null) {
            pb = getProtectingBlock(event.getBlockClicked().getLocation());
        }
        if (pb != null && !canAccessZone(player.getUniqueId(), pb)) {
            ActiveBreach breach = activeBreaches.get(pb.id);
            if (breach == null) {
                event.setCancelled(true);
                player.sendActionBar(Component.text(tr(player,
                    "§c[Приват] Территория игрока " + pb.ownerName + "!",
                    "§c[Protected] Zone owned by " + pb.ownerName + "!")));
                return;
            }
            if (getPlacedCoreAt(targetBlock.getLocation()) != null
                    || PrivateRules.isIndestructibleCoreMaterial(targetBlock.getType().name())) {
                event.setCancelled(true);
                return;
            }
            String targetKey = blockKey(targetBlock.getLocation());
            if (PrivateRules.isRaidLootContainer(targetBlock.getType().name())
                    && !breach.raiderPlacedBlocks.containsKey(targetKey)) {
                event.setCancelled(true);
                return;
            }
            Material curType = targetBlock.getType();
            if (!curType.isAir() && curType != Material.CAVE_AIR && curType != Material.VOID_AIR
                    && !breach.raiderPlacedBlocks.containsKey(targetKey)) {
                breach.recordIfAbsent(targetKey, new BreachedBlock(targetBlock.getLocation().clone(), targetBlock.getBlockData().clone()));
            }
            breach.raiderPlacedBlocks.put(targetKey, targetBlock.getLocation().clone());
            breach.raiderPlacedBy.put(targetKey, player.getUniqueId());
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
                player.sendActionBar(Component.text(tr(player,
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
            if (isProtectionCoreItem(item)) {
                event.setCancelled(true);
                event.getPlayer().sendActionBar(Component.text(tr(event.getPlayer(),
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
                    b.setType(Material.AIR, false);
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

    @EventHandler
    public void onMinePlayerQuit(PlayerQuitEvent event) {
        Player player = event.getPlayer();
        UUID uuid = player.getUniqueId();
        playerScoreboards.remove(uuid);
        cachedBalances.remove(uuid);
        scoreboardDisabled.remove(uuid);
        lastDmPartner.remove(uuid);
        if (activeMineExpeditions.containsKey(uuid)) {
            endMineExpedition(player, null);
        }
        for (ActiveBreach breach : activeBreaches.values()) {
            boolean removedViewer = breach.bossBarViewers.remove(player.getUniqueId());
            Boolean wasEn = breach.bossBarViewerEn.remove(player.getUniqueId());
            if (removedViewer || wasEn != null) {
                player.hideBossBar(breach.raidBossBar);
                player.hideBossBar(breach.raidBossBarEn);
            }
        }
    }

    @EventHandler(priority = EventPriority.NORMAL)
    public void onPlayerItemDamage(org.bukkit.event.player.PlayerItemDamageEvent event) {
        if (event.getPlayer().getWorld().getName().equals("mine_world")) {
            event.setCancelled(true);
        }
    }

    // --- Live Web & In-Game Chat Integration ---

    private final java.util.concurrent.ConcurrentLinkedQueue<ChatSyncItem> outgoingChatQueue = new java.util.concurrent.ConcurrentLinkedQueue<>();
    private final java.util.concurrent.ConcurrentLinkedQueue<DmSyncItem> outgoingDmQueue = new java.util.concurrent.ConcurrentLinkedQueue<>();
    private final Map<UUID, String> lastDmPartner = new ConcurrentHashMap<>();
    private volatile List<String> cachedOnlineAuthUuids = List.of();

    record ChatSyncItem(String senderName, String uuid, String text) {}
    record DmSyncItem(String senderName, String senderUuid, String recipientName, String text) {}

    private void tellCommand(Player player, String[] args) {
        if (args.length < 2) {
            player.sendMessage(tr(player,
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
            player.sendMessage(tr(player,
                "§b[ЛС] §7Использование: §f/r <сообщение>",
                "§b[DM] §7Usage: §f/r <message>"));
            return;
        }
        String partner = lastDmPartner.get(player.getUniqueId());
        if (partner == null || partner.isBlank()) {
            player.sendMessage(tr(player,
                "§c[ЛС] Вам ещё никто не писал личных сообщений.",
                "§c[DM] Nobody has sent you a direct message yet."));
            return;
        }
        String message = String.join(" ", args).trim();
        dispatchPrivateMessage(player, partner, message);
    }

    private Component replyHintButton(Player player) {
        return Component.text(tr(player, " [Ответить]", " [Reply]"), NamedTextColor.YELLOW, TextDecoration.BOLD)
                .clickEvent(ClickEvent.suggestCommand("/r "))
                .hoverEvent(HoverEvent.showText(Component.text(
                    tr(player, "Нажмите, чтобы ответить через /r", "Click to reply via /r"),
                    NamedTextColor.AQUA
                )));
    }

    private void dispatchPrivateMessage(Player sender, String targetName, String rawText) {
        String cleanText = DmRules.sanitizeMessage(rawText);
        if (!DmRules.isValidMessage(cleanText)) {
            if (cleanText.isEmpty()) {
                sender.sendMessage(tr(sender,
                    "§c[ЛС] Сообщение не может быть пустым.",
                    "§c[DM] Message cannot be empty."));
            } else {
                sender.sendMessage(tr(sender,
                    "§c[ЛС] Сообщение слишком длинное (макс. 256 символов).",
                    "§c[DM] Message is too long (max 256 chars)."));
            }
            return;
        }
        if (targetName.isEmpty() || targetName.length() > 64) {
            sender.sendMessage(tr(sender,
                "§c[ЛС] Укажите корректное имя получателя.",
                "§c[DM] Please specify a valid recipient name."));
            return;
        }
        if (!DmRules.isValidTarget(sender.getName(), targetName)) {
            sender.sendMessage(tr(sender,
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
                .append(Component.text(tr(target, "ЛС", "DM"), NamedTextColor.AQUA))
                .append(Component.text("] ", NamedTextColor.DARK_GRAY))
                .append(Component.text(sender.getName(), NamedTextColor.WHITE))
                .append(Component.text(tr(target, " → Вы: ", " → You: "), NamedTextColor.GRAY))
                .append(Component.text(cleanText, NamedTextColor.AQUA))
                .append(replyHintButton(target));
            target.sendMessage(toRecipient);
            target.playSound(target.getLocation(), Sound.ENTITY_EXPERIENCE_ORB_PICKUP, 0.5f, 1.4f);
            lastDmPartner.put(target.getUniqueId(), sender.getName());

            Component toSender = Component.text("[", NamedTextColor.DARK_GRAY)
                .append(Component.text(tr(sender, "ЛС", "DM"), NamedTextColor.AQUA))
                .append(Component.text("] ", NamedTextColor.DARK_GRAY))
                .append(Component.text(tr(sender, "Вы → ", "You → ") + resolvedRecipient + ": ", NamedTextColor.GRAY))
                .append(Component.text(cleanText, NamedTextColor.WHITE));
            sender.sendMessage(toSender);
        } else {
            Component toSender = Component.text("[", NamedTextColor.DARK_GRAY)
                .append(Component.text(tr(sender, "ЛС · Сайт", "DM · Web"), NamedTextColor.AQUA))
                .append(Component.text("] ", NamedTextColor.DARK_GRAY))
                .append(Component.text(tr(sender, "Вы → ", "You → ") + resolvedRecipient + ": ", NamedTextColor.GRAY))
                .append(Component.text(cleanText, NamedTextColor.WHITE));
            sender.sendMessage(toSender);
        }

        lastDmPartner.put(sender.getUniqueId(), resolvedRecipient);
        if (outgoingDmQueue.size() < 200) {
            outgoingDmQueue.add(new DmSyncItem(sender.getName(), sender.getUniqueId().toString(), resolvedRecipient, cleanText));
        }
    }

    @EventHandler(priority = EventPriority.MONITOR, ignoreCancelled = true)
    public void onPlayerChat(io.papermc.paper.event.player.AsyncChatEvent event) {
        if (event.getPlayer() == null) return;
        String text = net.kyori.adventure.text.serializer.plain.PlainTextComponentSerializer.plainText().serialize(event.message()).trim();
        if (text.isEmpty() || text.length() > 256) return;
        String username = event.getPlayer().getName();
        String uuid = event.getPlayer().getUniqueId().toString();
        if (outgoingChatQueue.size() < 200) {
            outgoingChatQueue.add(new ChatSyncItem(username, uuid, text));
        }
    }

    private void syncChat() {
        if (internalBase == null || internalBase.isBlank() || serviceToken == null || serviceToken.isBlank()) return;
        List<ChatSyncItem> batch = new ArrayList<>();
        ChatSyncItem item;
        while ((item = outgoingChatQueue.poll()) != null && batch.size() < 50) {
            batch.add(item);
        }
        List<DmSyncItem> dmBatch = new ArrayList<>();
        DmSyncItem dmItem;
        while ((dmItem = outgoingDmQueue.poll()) != null && dmBatch.size() < 50) {
            dmBatch.add(dmItem);
        }

        com.google.gson.JsonObject root = new com.google.gson.JsonObject();
        com.google.gson.JsonArray incomingArr = new com.google.gson.JsonArray();
        for (ChatSyncItem c : batch) {
            com.google.gson.JsonObject obj = new com.google.gson.JsonObject();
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
                            String senderName = m.get("sender_name").getAsString().replace("§", "");
                            String text = m.get("text").getAsString().replace("§", "");
                            Component comp = Component.text("[", NamedTextColor.DARK_GRAY)
                                .append(Component.text("Web", NamedTextColor.AQUA))
                                .append(Component.text("] ", NamedTextColor.DARK_GRAY))
                                .append(Component.text(senderName, NamedTextColor.WHITE))
                                .append(Component.text(": ", NamedTextColor.GRAY))
                                .append(Component.text(text, NamedTextColor.WHITE));
                            getServer().broadcast(comp);
                        }

                        for (com.google.gson.JsonElement el : outgoingDmsArr) {
                            com.google.gson.JsonObject m = el.getAsJsonObject();
                            String senderName = m.get("sender_name").getAsString().replace("§", "");
                            String text = m.get("text").getAsString().replace("§", "");
                            com.google.gson.JsonArray recips = m.getAsJsonArray("recipient_uuids");
                            if (recips == null) continue;
                            for (com.google.gson.JsonElement rEl : recips) {
                                try {
                                    UUID recipUuid = UUID.fromString(rEl.getAsString());
                                    Player target = getServer().getPlayer(recipUuid);
                                    if (target != null && target.isOnline() && isAuthenticated(target)) {
                                        Component comp = Component.text("[", NamedTextColor.DARK_GRAY)
                                            .append(Component.text(tr(target, "ЛС · Web", "DM · Web"), NamedTextColor.AQUA))
                                            .append(Component.text("] ", NamedTextColor.DARK_GRAY))
                                            .append(Component.text(senderName, NamedTextColor.WHITE))
                                            .append(Component.text(tr(target, " → Вы: ", " → You: "), NamedTextColor.GRAY))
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
                if (outgoingChatQueue.size() < 100) {
                    outgoingChatQueue.addAll(batch);
                }
                if (outgoingDmQueue.size() < 100) {
                    outgoingDmQueue.addAll(dmBatch);
                }
            }
        } catch (Exception e) {
            if (outgoingChatQueue.size() < 100) {
                outgoingChatQueue.addAll(batch);
            }
            if (outgoingDmQueue.size() < 100) {
                outgoingDmQueue.addAll(dmBatch);
            }
        }
    }

    // --- Extended Web Admin Panel: Metrics, Console, Moderation ----------------

    record AdminOnlinePlayerDto(
        String uuid,
        String username,
        int ping,
        String world,
        int x,
        int y,
        int z,
        double health,
        boolean is_muted
    ) {}

    record CommandResult(String requestId, List<String> output, boolean success) {}
    record MuteInfo(String username, String reason, long expiresAt) {}

    private final ConcurrentLinkedQueue<String> adminConsoleLogQueue = new ConcurrentLinkedQueue<>();
    private final ConcurrentLinkedQueue<CommandResult> completedCommandsQueue = new ConcurrentLinkedQueue<>();
    private final Map<String, MuteInfo> activeMutes = new ConcurrentHashMap<>();
    private final Set<String> syncedMuteNames = ConcurrentHashMap.newKeySet();
    private final Set<String> syncedBanNames = ConcurrentHashMap.newKeySet();
    private Handler adminLogHandler;
    private org.apache.logging.log4j.core.Appender adminLog4jAppender;
    private final List<String> commandOutputStream = new ArrayList<>();
    private volatile Thread commandOutputThread;
    private volatile boolean adminSyncStartedLogged;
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

    private void queueAdminLog(String line) {
        if (line == null) return;
        String cleaned = stripAnsi(line).strip();
        if (cleaned.isEmpty()) return;
        while (adminConsoleLogQueue.size() >= 500) {
            adminConsoleLogQueue.poll();
        }
        adminConsoleLogQueue.offer(cleaned);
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

    /** The server's log stream, formatted as the console terminal shows it. */
    private static final class AdminConsoleAppender
        extends org.apache.logging.log4j.core.appender.AbstractAppender {
        private final LinkBridgePlugin plugin;

        AdminConsoleAppender(LinkBridgePlugin plugin) {
            super("LinkBridgeAdminConsole", null, null, false);
            this.plugin = plugin;
        }

        @Override
        public void append(org.apache.logging.log4j.core.LogEvent event) {
            if (event == null || event.getMessage() == null) return;
            String message = event.getMessage().getFormattedMessage();
            if (message == null || message.isBlank()) return;
            plugin.queueAdminLog("[" + event.getLevel().name() + "] " + message);
            plugin.captureCommandOutput(message);
        }
    }

    /** Lines a running dashboard command prints, collected on its own thread. */
    private void captureCommandOutput(String message) {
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

    @EventHandler(priority = EventPriority.LOWEST)
    public void onPlayerChatModeration(io.papermc.paper.event.player.AsyncChatEvent event) {
        if (event.getPlayer() == null) return;
        Player player = event.getPlayer();
        if (isStaffCharacter(player)) {
            if (vanishedStaff.contains(player.getUniqueId())) {
                event.setCancelled(true);
                player.sendMessage(tr(player,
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
                boolean en = isEnglish(getPlayerLang(player));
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
            player.sendMessage(Component.text(tr(player,
                "§c[Модерация] Вы сейчас в муте и не можете писать в чат.",
                "§c[Moderation] You are currently muted.")));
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
            pObj.addProperty("is_staff_char", isStaffCharacter(p));
            playersJson.add(pObj);
        }

        // Drain console logs
        List<String> logBatch = new ArrayList<>();
        String logLine;
        while ((logLine = adminConsoleLogQueue.poll()) != null && logBatch.size() < 100) {
            logBatch.add(logLine);
        }
        com.google.gson.JsonArray logsJson = new com.google.gson.JsonArray();
        for (String l : logBatch) {
            logsJson.add(l);
        }

        // Drain command results
        List<CommandResult> resultBatch = new ArrayList<>();
        CommandResult cr;
        while ((cr = completedCommandsQueue.poll()) != null && resultBatch.size() < 25) {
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
                    getServer().getScheduler().runTask(this, () -> applySyncedStaffCharacters(nextStaff));
                }
                if (resObj.has("pending_commands") || resObj.has("pending_moderations")) {
                    com.google.gson.JsonArray commandsArr = resObj.has("pending_commands") ? resObj.getAsJsonArray("pending_commands") : new com.google.gson.JsonArray();
                    com.google.gson.JsonArray moderationsArr = resObj.has("pending_moderations") ? resObj.getAsJsonArray("pending_moderations") : new com.google.gson.JsonArray();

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
                    boolean en = isEnglish(getPlayerLang(p));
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
                    boolean en = isEnglish(getPlayerLang(p));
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
                    boolean en = isEnglish(getPlayerLang(p));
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
                    p.sendMessage(Component.text(tr(p,
                        "§a[Мут снят] Вы снова можете писать в чат.",
                        "§a[Unmuted] You have been unmuted.")));
                }
            }
        }
    }

    // --- Clan & Factions System ---------------------------------------------

    public record ClanHome(String world, double x, double y, double z, float yaw, float pitch) {}
    public record ClanCacheEntry(
        UUID id,
        String tag,
        String name,
        UUID leaderUuid,
        long coins,
        ClanHome home,
        Set<UUID> members,
        Set<String> allies,
        Set<String> truces,
        Set<String> wars
    ) {}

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
        boolean en = isEnglish(getPlayerLang(player));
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
                            String tag = c != null ? c.tag : "clan";
                            targetPlayer.sendMessage(Component.text(
                                String.format(Locale.ROOT,
                                    tr(targetPlayer,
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
                if (isInPvpCombat(player)) {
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
                if (clan == null || clan.home == null) {
                    player.sendMessage(en ? "§c[Clan] Your clan has not set a home point yet! Leaders can use /clan sethome." : "§c[Клан] Точка дома клана ещё не задана! Лидер может поставить её через /clan sethome.");
                    return;
                }
                ClanHome h = clan.home;
                if ("mine_world".equals(h.world)) {
                    player.sendMessage(en ? "§c[Clan] Invalid clan home world." : "§c[Клан] Некорректный мир точки дома клана.");
                    return;
                }
                World w = getServer().getWorld(h.world);
                if (w == null) {
                    player.sendMessage(en ? "§c[Clan] Home world is currently unavailable." : "§c[Клан] Мир базы клана сейчас недоступен.");
                    return;
                }
                Location targetLoc = new Location(w, h.x, h.y, h.z, h.yaw, h.pitch);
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
                        clan.tag, String.format(Locale.ROOT, "%,d", clan.coins)));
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
                player.sendMessage(String.format(Locale.ROOT, en ? "§6§l==== [Clan: [%s] %s] ====" : "§6§l==== [Клан: [%s] %s] ====", clan.tag, clan.name));
                player.sendMessage(String.format(Locale.ROOT,
                    en ? "§7Members: §f%d §7| Treasury: §6%s coins" : "§7Участников: §f%d §7| Казна: §6%s монет",
                    clan.members.size(), String.format(Locale.ROOT, "%,d", clan.coins)));
                player.sendMessage(String.format(Locale.ROOT,
                    en ? "§7Home: %s" : "§7Дом клана: %s",
                    clan.home != null ? (en ? "§aSet" : "§aУстановлен") : (en ? "§cNone" : "§cНе задан")));
                if (!clan.allies.isEmpty()) player.sendMessage((en ? "§aAllies: §f" : "§aСоюзники: §f") + String.join(", ", clan.allies));
                if (!clan.wars.isEmpty()) player.sendMessage((en ? "§cWars: §f" : "§cВойны: §f") + String.join(", ", clan.wars));
                if (!clan.truces.isEmpty()) player.sendMessage((en ? "§bTruces: §f" : "§bПеремирия: §f") + String.join(", ", clan.truces));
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
                    if (player.isOnline()) player.sendMessage(tr(player, "§c[Клан] Ошибка разбора ответа сервера.", "§c[Clan] Error parsing server response."));
                });
            }
        } else {
            getServer().getScheduler().runTask(this, () -> {
                if (player.isOnline()) player.sendMessage(tr(player, "§c[Клан] Не удалось связаться с сервером.", "§c[Clan] Failed to communicate with server."));
            });
        }
    }

    // --- Offline Mail & Delivery Parcels --------------------------------------

    private void checkPendingMail(Player player) {
        if (!isEnabled() || player == null || !player.isOnline()) return;
        String uuid = player.getUniqueId().toString();
        getServer().getScheduler().runTaskLaterAsynchronously(this, () -> {
            if (!player.isOnline() || !isAuthenticated(player)) return;
            try {
                var body = new com.google.gson.JsonObject();
                body.addProperty("uuid", uuid);
                var resp = post(internalBase + "/mail/pending", body.toString(), requestTimeout);
                if (resp != null && resp.statusCode() == 200) {
                    var json = com.google.gson.JsonParser.parseString(resp.body()).getAsJsonObject();
                    if (json.has("has_pending") && json.get("has_pending").getAsBoolean()) {
                        var senders = json.getAsJsonArray("senders");
                        String sender = senders.size() > 0 ? senders.get(0).getAsString() : "someone";
                        getServer().getScheduler().runTask(this, () -> {
                            if (!player.isOnline() || !isAuthenticated(player)) return;
                            player.sendMessage(String.format(Locale.ROOT,
                                tr(player,
                                    "§6§l[Почта] §eВам пришла посылка от §b%s§e! Напишите §a/mail claim§e.",
                                    "§6§l[Mail] §eYou received a delivery from §b%s§e! Type §a/mail claim§e."),
                                sender));
                            player.playSound(player.getLocation(), Sound.ENTITY_EXPERIENCE_ORB_PICKUP, 1.0f, 1.0f);
                        });
                    }
                }
            } catch (Exception e) {
                getLogger().warning("Failed to check pending mail on login: " + e.getMessage());
            }
        }, 30L);
    }

    private void openMailboxGui(Player player) {
        UUID uuid = player.getUniqueId();
        String uuidStr = uuid.toString();
        boolean en = isEnglish(getPlayerLang(player));
        player.sendMessage(en ? "§e[Mail] Opening your postal inbox..." : "§e[Почта] Открытие почтового ящика...");
        getServer().getScheduler().runTaskAsynchronously(this, () -> {
            try {
                var body = new com.google.gson.JsonObject();
                body.addProperty("uuid", uuidStr);
                var resp = post(internalBase + "/mail/pending", body.toString(), requestTimeout);
                com.google.gson.JsonArray senders = new com.google.gson.JsonArray();
                int count = 0;
                if (resp != null && resp.statusCode() == 200) {
                    var json = com.google.gson.JsonParser.parseString(resp.body()).getAsJsonObject();
                    count = json.get("count").getAsInt();
                    if (json.has("senders") && json.get("senders").isJsonArray()) {
                        senders = json.getAsJsonArray("senders");
                    }
                }
                int finalCount = count;
                com.google.gson.JsonArray finalSenders = senders;

                getServer().getScheduler().runTask(this, () -> {
                    if (!player.isOnline()) return;
                    boolean enNow = isEnglish(getPlayerLang(player));

                    MailboxHolder holder = new MailboxHolder(finalSenders);
                    Inventory inv = org.bukkit.Bukkit.createInventory(holder, 27,
                        Component.text(enNow ? "§8Postal Mailbox & Deliveries" : "§8Почтовый ящик и посылки"));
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

                    // Slot 4: Mail status overview
                    ItemStack letter = new ItemStack(finalCount > 0 ? Material.WRITTEN_BOOK : Material.BOOK);
                    ItemMeta lm = letter.getItemMeta();
                    if (lm != null) {
                        lm.displayName(Component.text(finalCount > 0
                            ? (enNow ? "§6§l📬 Incoming Deliveries (" + finalCount + ")" : "§6§l📬 Входящие посылки (" + finalCount + ")")
                            : (enNow ? "§7📭 Mailbox is Empty" : "§7📭 Почтовый ящик пуст")));
                        List<Component> lore = new ArrayList<>();
                        lore.add(Component.text((enNow ? "§7Player: §f" : "§7Игрок: §f") + player.getName()));
                        lore.add(Component.text((enNow ? "§7Pending deliveries: §e" : "§7Ожидает посылок: §e") + finalCount));
                        if (finalCount > 0 && finalSenders.size() > 0) {
                            lore.add(Component.text(enNow ? "§7From:" : "§7Отправители:"));
                            for (int s = 0; s < Math.min(finalSenders.size(), 3); s++) {
                                lore.add(Component.text("  §b• " + finalSenders.get(s).getAsString()));
                            }
                            if (finalSenders.size() > 3) {
                                lore.add(Component.text(enNow ? "  §7...and " + (finalSenders.size() - 3) + " more" : "  §7...и ещё " + (finalSenders.size() - 3)));
                            }
                        } else {
                            lore.add(Component.text(enNow ? "§8No parcels waiting right now." : "§8Сейчас нет ожидающих посылок."));
                        }
                        lm.lore(lore);
                        letter.setItemMeta(lm);
                    }
                    inv.setItem(4, letter);

                    // Slot 13: Main action button (Claim All or Refresh)
                    if (finalCount > 0) {
                        ItemStack claimBox = new ItemStack(Material.CHEST);
                        ItemMeta cbm = claimBox.getItemMeta();
                        if (cbm != null) {
                            cbm.displayName(Component.text(enNow ? "§a§l▶ Claim All Deliveries (" + finalCount + ")" : "§a§l▶ Забрать все посылки (" + finalCount + ")"));
                            cbm.lore(enNow ? List.of(
                                Component.text("§7Click to collect all pending parcels,"),
                                Component.text("§7items, and coins into your inventory."),
                                Component.text(""),
                                Component.text("§a§l[Click to Claim All]")
                            ) : List.of(
                                Component.text("§7Нажмите, чтобы забрать все посылки,"),
                                Component.text("§7предметы и монеты себе."),
                                Component.text(""),
                                Component.text("§a§l[Нажмите, чтобы забрать всё]")
                            ));
                            claimBox.setItemMeta(cbm);
                        }
                        inv.setItem(13, claimBox);
                    } else {
                        ItemStack emptyBox = new ItemStack(Material.BARRIER);
                        ItemMeta ebm = emptyBox.getItemMeta();
                        if (ebm != null) {
                            ebm.displayName(Component.text(enNow ? "§cNo Deliveries to Claim" : "§cПосылок пока нет"));
                            ebm.lore(enNow ? List.of(
                                Component.text("§7You can receive parcels and gifts"),
                                Component.text("§7sent from the website or other players."),
                                Component.text(""),
                                Component.text("§e[Click to Refresh]")
                            ) : List.of(
                                Component.text("§7Сюда приходят посылки и подарки"),
                                Component.text("§7с сайта или от других игроков."),
                                Component.text(""),
                                Component.text("§e[Нажмите для обновления]")
                            ));
                            emptyBox.setItemMeta(ebm);
                        }
                        inv.setItem(13, emptyBox);
                    }

                    player.openInventory(inv);
                    player.playSound(player.getLocation(), Sound.ITEM_ARMOR_EQUIP_GENERIC, 0.8f, 1.2f);
                });
            } catch (Exception e) {
                getLogger().warning("[Mail] Failed to load mailbox GUI: " + e.getMessage());
            }
        });
    }

    private void handleMailboxClick(Player player, MailboxHolder holder, int slot) {
        if (slot == 13) {
            player.closeInventory();
            if (holder.getPendingList().size() > 0) {
                handleMailCommand(player, new String[]{"claim"});
            } else {
                openMailboxGui(player);
            }
        }
    }

    private void deliverAdminItemSpec(Player player, com.google.gson.JsonObject it, int qty, String sender, boolean enNow) {
        if (it == null || qty <= 0) return;
        String key = it.has("key") ? it.get("key").getAsString() : "minecraft:chest";
        Material mat = Material.matchMaterial(key);
        if (mat == null) mat = Material.CHEST;
        ItemStack stack = new ItemStack(mat, 1);
        var meta = stack.getItemMeta();
        if (meta != null) {
            if (it.has("display_name") && !it.get("display_name").isJsonNull()) {
                meta.displayName(Component.text(it.get("display_name").getAsString()));
            }
            if (it.has("enchantments") && it.get("enchantments").isJsonObject()) {
                var enchRegistry = io.papermc.paper.registry.RegistryAccess
                    .registryAccess()
                    .getRegistry(io.papermc.paper.registry.RegistryKey.ENCHANTMENT);
                var enchObj = it.getAsJsonObject("enchantments");
                for (var enchEntry : enchObj.entrySet()) {
                    String rawKey = enchEntry.getKey().trim().toLowerCase(Locale.ROOT);
                    if (rawKey.startsWith("minecraft:")) {
                        rawKey = rawKey.substring("minecraft:".length());
                    }
                    NamespacedKey enchKey = NamespacedKey.minecraft(rawKey);
                    Enchantment ench = enchRegistry.get(enchKey);
                    int level = Math.max(1, Math.min(10, enchEntry.getValue().getAsInt()));
                    if (ench != null) {
                        if (meta instanceof EnchantmentStorageMeta storageMeta) {
                            storageMeta.addStoredEnchant(ench, level, true);
                        } else {
                            meta.addEnchant(ench, level, true);
                        }
                    }
                }
            }
            stack.setItemMeta(meta);
        }
        if (!stack.getType().isAir()) {
            giveAdminStackChunks(player, stack, qty, sender, enNow);
        }
    }

    private void giveAdminStackChunks(Player player, ItemStack stack, int qty, String sender, boolean enNow) {
        String itemName = stack.getItemMeta() != null && stack.getItemMeta().hasDisplayName()
            ? net.kyori.adventure.text.serializer.plain.PlainTextComponentSerializer.plainText().serialize(stack.getItemMeta().displayName())
            : stack.getType().name().replace('_', ' ').toLowerCase(Locale.ROOT);

        int maxStack = Math.max(1, stack.getMaxStackSize());
        int remaining = qty;
        boolean droppedAny = false;
        while (remaining > 0) {
            ItemStack chunk = stack.clone();
            int take = Math.min(maxStack, remaining);
            chunk.setAmount(take);
            remaining -= take;
            var leftovers = player.getInventory().addItem(chunk);
            if (!leftovers.isEmpty()) {
                droppedAny = true;
                for (ItemStack drop : leftovers.values()) {
                    player.getWorld().dropItemNaturally(player.getLocation(), drop);
                }
            }
        }
        if (droppedAny) {
            player.sendMessage(enNow ? "§e[Mail] Inventory full! Leftover items dropped safely at your feet." : "§e[Почта] Инвентарь заполнен — лишние предметы упали к вашим ногам.");
        }
        player.sendMessage(String.format(Locale.ROOT,
            enNow ? "§a§l[Mail] §eClaimed §b%dx %s§e from §b%s§e!" : "§a§l[Почта] §eПолучено §b%d× %s§e от §b%s§e!", qty, itemName, sender));
    }

    private void handleMailCommand(Player player, String[] args) {
        if (args.length == 0 || (args.length == 1 && (args[0].equalsIgnoreCase("gui") || args[0].equalsIgnoreCase("menu")))) {
            openMailboxGui(player);
            return;
        }
        boolean claim = (args.length == 1 && args[0].equalsIgnoreCase("claim"));
        boolean list = (args.length == 1 && args[0].equalsIgnoreCase("list"));
        boolean en = isEnglish(getPlayerLang(player));

        if (!claim && !list) {
            player.sendMessage(en
                ? "§6§l[Mail] §eUsage: §a/mail (opens visual inbox), §a/mail claim§e, or §a/mail list"
                : "§6§l[Почта] §eИспользование: §a/mail§e (ящик), §a/mail claim§e или §a/mail list");
            return;
        }

        UUID uuid = player.getUniqueId();
        String uuidStr = uuid.toString();

        if (list) {
            getServer().getScheduler().runTaskAsynchronously(this, () -> {
                try {
                    var body = new com.google.gson.JsonObject();
                    body.addProperty("uuid", uuidStr);
                    var resp = post(internalBase + "/mail/pending", body.toString(), requestTimeout);
                    if (resp != null && resp.statusCode() == 200) {
                        var json = com.google.gson.JsonParser.parseString(resp.body()).getAsJsonObject();
                        int count = json.get("count").getAsInt();
                        getServer().getScheduler().runTask(this, () -> {
                            if (!player.isOnline()) return;
                            boolean enNow = isEnglish(getPlayerLang(player));
                            if (count > 0) {
                                player.sendMessage(String.format(Locale.ROOT,
                                    enNow ? "§6§l[Mail] §eYou have §b%d§e pending delivery(ies). Type §a/mail claim§e to collect them."
                                          : "§6§l[Почта] §eУ вас §b%d§e ожидающих посылок. Напишите §a/mail claim§e, чтобы забрать.", count));
                            } else {
                                player.sendMessage(enNow ? "§e[Mail] You have no pending deliveries." : "§e[Почта] У вас нет ожидающих посылок.");
                            }
                        });
                    } else {
                        getServer().getScheduler().runTask(this, () -> {
                            if (player.isOnline()) player.sendMessage(tr(player, "§c[Почта] Не удалось проверить посылки. Попробуйте позже.", "§c[Mail] Could not check deliveries. Try again shortly."));
                        });
                    }
                } catch (Exception e) {
                    getLogger().warning("Mail check failed: " + e.getMessage());
                }
            });
            return;
        }

        player.sendMessage(en ? "§6§l[Mail] §eChecking for pending deliveries..." : "§6§l[Почта] §eПроверяем входящие посылки...");
        getServer().getScheduler().runTaskAsynchronously(this, () -> {
            try {
                var body = new com.google.gson.JsonObject();
                body.addProperty("uuid", uuidStr);
                var resp = post(internalBase + "/mail/claim", body.toString(), requestTimeout);
                if (resp != null && resp.statusCode() == 200) {
                    var arr = com.google.gson.JsonParser.parseString(resp.body()).getAsJsonArray();
                    getServer().getScheduler().runTask(this, () -> {
                        if (!player.isOnline()) return;
                        boolean enNow = isEnglish(getPlayerLang(player));
                        if (arr.isEmpty()) {
                            player.sendMessage(enNow ? "§c[Mail] You have no pending deliveries." : "§c[Почта] У вас нет ожидающих посылок.");
                            return;
                        }

                        int claimedCount = 0;
                        for (var el : arr) {
                            var itemObj = el.getAsJsonObject();
                            String sender = itemObj.get("sender_username").getAsString();
                            long coins = itemObj.get("coins").getAsLong();
                            int qty = itemObj.get("quantity").getAsInt();
                            String msg = itemObj.has("message") ? itemObj.get("message").getAsString() : "";

                            if (coins > 0) {
                                player.sendMessage(String.format(Locale.ROOT,
                                    enNow ? "§a§l[Mail] §eClaimed §6%d coins§e from §b%s§e!" : "§a§l[Почта] §eПолучено §6%d монет§e от §b%s§e!", coins, sender));
                            }

                            if (qty > 0) {
                                ItemStack serializedStack = null;
                                if (itemObj.has("item_bytes") && !itemObj.get("item_bytes").isJsonNull()) {
                                    String b64 = itemObj.get("item_bytes").getAsString();
                                    if (b64 != null && !b64.isEmpty()) {
                                        try {
                                            byte[] raw = java.util.Base64.getDecoder().decode(b64);
                                            serializedStack = ItemStack.deserializeBytes(raw);
                                        } catch (Exception ignored) {}
                                    }
                                }
                                if (serializedStack != null && !serializedStack.getType().isAir()) {
                                    giveAdminStackChunks(player, serializedStack, qty, sender, enNow);
                                } else if (itemObj.has("item") && itemObj.get("item").isJsonObject()) {
                                    var it = itemObj.getAsJsonObject("item");
                                    if (it.has("items") && it.get("items").isJsonArray() && it.getAsJsonArray("items").size() > 0) {
                                        for (var subEl : it.getAsJsonArray("items")) {
                                            if (!subEl.isJsonObject()) continue;
                                            var subObj = subEl.getAsJsonObject();
                                            int subQty = subObj.has("amount") && subObj.get("amount").isJsonPrimitive()
                                                ? Math.max(1, subObj.get("amount").getAsInt())
                                                : 1;
                                            deliverAdminItemSpec(player, subObj, subQty, sender, enNow);
                                        }
                                    } else {
                                        int singleQty = it.has("amount") && it.get("amount").isJsonPrimitive()
                                            ? Math.max(1, it.get("amount").getAsInt())
                                            : qty;
                                        deliverAdminItemSpec(player, it, singleQty, sender, enNow);
                                    }
                                }
                            }

                            if (msg != null && !msg.isBlank()) {
                                player.sendMessage("§7«" + msg + "»");
                            }
                            claimedCount++;
                        }

                        player.saveData();
                        player.playSound(player.getLocation(), Sound.UI_TOAST_CHALLENGE_COMPLETE, 1.0f, 1.0f);
                        player.sendMessage(String.format(Locale.ROOT,
                            enNow ? "§a§l[Mail] §fSuccessfully collected %d delivery(ies)!" : "§a§l[Почта] §fУспешно получено посылок: %d!", claimedCount));
                    });
                } else {
                    getServer().getScheduler().runTask(this, () -> {
                        if (player.isOnline()) player.sendMessage(tr(player, "§c[Почта] Не удалось забрать посылки. Попробуйте позже.", "§c[Mail] Failed to claim deliveries. Try again shortly."));
                    });
                }
            } catch (Exception e) {
                getLogger().warning("Mail claim failed: " + e.getMessage());
            }
        });
    }

    static final class BankGuiHolder implements org.bukkit.inventory.InventoryHolder {
        private org.bukkit.inventory.Inventory inventory;
        private final long pocketCoins;
        private final long bankCoins;
        private final boolean linked;
        private final String webAccount;

        BankGuiHolder(long pocketCoins, long bankCoins, boolean linked, String webAccount) {
            this.pocketCoins = pocketCoins;
            this.bankCoins = bankCoins;
            this.linked = linked;
            this.webAccount = webAccount;
        }

        public void setInventory(org.bukkit.inventory.Inventory inventory) { this.inventory = inventory; }
        @Override public org.bukkit.inventory.Inventory getInventory() { return inventory; }
        public long getPocketCoins() { return pocketCoins; }
        public long getBankCoins() { return bankCoins; }
        public boolean isLinked() { return linked; }
        public String getWebAccount() { return webAccount; }
    }

    @EventHandler
    public void onBankGuiClick(InventoryClickEvent event) {
        if (!(event.getWhoClicked() instanceof Player player)) return;
        org.bukkit.inventory.InventoryHolder holder = event.getInventory().getHolder();
        if (!(holder instanceof BankGuiHolder bankHolder)) return;

        event.setCancelled(true);
        if (event.getClickedInventory() != event.getInventory()) return;

        int slot = event.getSlot();
        boolean en = isEnglish(getPlayerLang(player));
        if (!bankHolder.isLinked()) {
            player.sendMessage(en
                ? "§c[Bank] Your Minecraft account is not linked to the web! Use /website link <code> first."
                : "§c[Банк] Ваш аккаунт не привязан к сайту! Сначала введите /website link <код>.");
            player.playSound(player.getLocation(), Sound.ENTITY_VILLAGER_NO, 1.0f, 1.0f);
            player.closeInventory();
            return;
        }

        if (slot == 10) {
            performBankAction(player, "deposit", 100);
        } else if (slot == 11) {
            performBankAction(player, "deposit", 1000);
        } else if (slot == 12) {
            if (bankHolder.getPocketCoins() > 0) {
                performBankAction(player, "deposit", bankHolder.getPocketCoins());
            } else {
                player.sendMessage(en ? "§c[Bank] You have no pocket coins to deposit." : "§c[Банк] В кармане нет монет для внесения.");
                player.playSound(player.getLocation(), Sound.ENTITY_VILLAGER_NO, 1.0f, 1.0f);
            }
        } else if (slot == 14) {
            performBankAction(player, "withdraw", 100);
        } else if (slot == 15) {
            performBankAction(player, "withdraw", 1000);
        } else if (slot == 16) {
            if (bankHolder.getBankCoins() > 0) {
                performBankAction(player, "withdraw", bankHolder.getBankCoins());
            } else {
                player.sendMessage(en ? "§c[Bank] You have no web bank coins to withdraw." : "§c[Банк] На счёте в веб-банке нет монет для снятия.");
                player.playSound(player.getLocation(), Sound.ENTITY_VILLAGER_NO, 1.0f, 1.0f);
            }
        }
    }

    private void handleBankCommand(Player player, String[] args) {
        boolean en = isEnglish(getPlayerLang(player));
        if (args.length == 0 || (args.length == 1 && (args[0].equalsIgnoreCase("gui") || args[0].equalsIgnoreCase("menu")))) {
            openBankGui(player);
            return;
        }
        if (args[0].equalsIgnoreCase("bal") || args[0].equalsIgnoreCase("balance") || args[0].equalsIgnoreCase("info")) {
            showBankBalance(player);
            return;
        }
        if (args[0].equalsIgnoreCase("deposit")) {
            if (args.length < 2) {
                player.sendMessage(en ? "§e[Bank] Usage: /bank deposit <amount|all>" : "§e[Банк] Использование: /bank deposit <сумма|all>");
                return;
            }
            if (args[1].equalsIgnoreCase("all")) {
                openBankGui(player);
                return;
            }
            try {
                long amount = Long.parseLong(args[1].trim());
                if (amount <= 0) throw new NumberFormatException();
                performBankAction(player, "deposit", amount);
            } catch (NumberFormatException e) {
                player.sendMessage(en ? "§c[Bank] Please provide a valid positive amount." : "§c[Банк] Введите положительное число.");
            }
            return;
        }
        if (args[0].equalsIgnoreCase("withdraw")) {
            if (args.length < 2) {
                player.sendMessage(en ? "§e[Bank] Usage: /bank withdraw <amount|all>" : "§e[Банк] Использование: /bank withdraw <сумма|all>");
                return;
            }
            if (args[1].equalsIgnoreCase("all")) {
                openBankGui(player);
                return;
            }
            try {
                long amount = Long.parseLong(args[1].trim());
                if (amount <= 0) throw new NumberFormatException();
                performBankAction(player, "withdraw", amount);
            } catch (NumberFormatException e) {
                player.sendMessage(en ? "§c[Bank] Please provide a valid positive amount." : "§c[Банк] Введите положительное число.");
            }
            return;
        }
        player.sendMessage(en ? "§e[Bank] Usage: /bank (opens GUI) or /bank [deposit <amount>|withdraw <amount>|bal]" : "§e[Банк] Использование: /bank (меню) или /bank [deposit <сумма>|withdraw <сумма>|bal]");
    }

    private void showBankBalance(Player player) {
        UUID uuid = player.getUniqueId();
        getServer().getScheduler().runTaskAsynchronously(this, () -> {
            try {
                var body = new com.google.gson.JsonObject();
                body.addProperty("uuid", uuid.toString());
                var resp = post(bankStatusUrl, body.toString(), requestTimeout);
                if (resp != null && resp.statusCode() == 200) {
                    var obj = com.google.gson.JsonParser.parseString(resp.body()).getAsJsonObject();
                    boolean linked = obj.has("linked") && obj.get("linked").getAsBoolean();
                    long pocket = obj.has("pocket_coins") ? obj.get("pocket_coins").getAsLong() : 0;
                    long bank = obj.has("bank_coins") ? obj.get("bank_coins").getAsLong() : 0;
                    String username = obj.has("username") && !obj.get("username").isJsonNull() ? obj.get("username").getAsString() : "";

                    getServer().getScheduler().runTask(this, () -> {
                        if (!player.isOnline()) return;
                        boolean enNow = isEnglish(getPlayerLang(player));
                        if (enNow) {
                            player.sendMessage("§6§l═══════════════════[ §eWeb Bank §6§l]═══════════════════");
                            player.sendMessage("§7 Pocket Coins: §a" + pocket + " §7(in-game trading & shops)");
                            player.sendMessage("§7 Web Bank: §b" + bank + " §7(web minigames & staking)");
                            if (linked) {
                                player.sendMessage("§7 Web Account: §f" + username + " §a(Linked)");
                            } else {
                                player.sendMessage("§7 Web Account: §cNot Linked §7(Link via /website link <code>)");
                            }
                            player.sendMessage("§6§l═════════════════════════════════════════════════");
                        } else {
                            player.sendMessage("§6§l═══════════════════[ §eВеб-банк §6§l]═══════════════════");
                            player.sendMessage("§7 В кармане: §a" + pocket + " §7(торговля и магазины в игре)");
                            player.sendMessage("§7 Веб-банк: §b" + bank + " §7(мини-игры и ставки на сайте)");
                            if (linked) {
                                player.sendMessage("§7 Веб-аккаунт: §f" + username + " §a(Привязан)");
                            } else {
                                player.sendMessage("§7 Веб-аккаунт: §cНе привязан §7(Привязка: /website link <код>)");
                            }
                            player.sendMessage("§6§l═════════════════════════════════════════════════");
                        }
                    });
                } else {
                    getServer().getScheduler().runTask(this, () -> {
                        if (player.isOnline()) player.sendMessage(tr(player, "§c[Банк] Статус банка сейчас недоступен.", "§c[Bank] Bank status is currently unavailable."));
                    });
                }
            } catch (Exception e) {
                getLogger().warning("Failed to show bank balance: " + e.getMessage());
            }
        });
    }

    private void openBankGui(Player player) {
        UUID uuid = player.getUniqueId();
        getServer().getScheduler().runTaskAsynchronously(this, () -> {
            try {
                var body = new com.google.gson.JsonObject();
                body.addProperty("uuid", uuid.toString());
                var resp = post(bankStatusUrl, body.toString(), requestTimeout);
                if (resp != null && resp.statusCode() == 200) {
                    var obj = com.google.gson.JsonParser.parseString(resp.body()).getAsJsonObject();
                    boolean linked = obj.has("linked") && obj.get("linked").getAsBoolean();
                    long pocket = obj.has("pocket_coins") ? obj.get("pocket_coins").getAsLong() : 0;
                    long bank = obj.has("bank_coins") ? obj.get("bank_coins").getAsLong() : 0;
                    String username = obj.has("username") && !obj.get("username").isJsonNull() ? obj.get("username").getAsString() : "";

                    getServer().getScheduler().runTask(this, () -> {
                        if (!player.isOnline()) return;
                        boolean enNow = isEnglish(getPlayerLang(player));
                        BankGuiHolder holder = new BankGuiHolder(pocket, bank, linked, username);
                        org.bukkit.inventory.Inventory inv = org.bukkit.Bukkit.createInventory(holder, 27,
                            net.kyori.adventure.text.Component.text(enNow ? "§1§lWeb Bank & Pocket" : "§1§lВеб-банк и карман"));
                        holder.setInventory(inv);

                        ItemStack bg = new ItemStack(Material.GRAY_STAINED_GLASS_PANE);
                        ItemMeta bgMeta = bg.getItemMeta();
                        if (bgMeta != null) {
                            bgMeta.displayName(net.kyori.adventure.text.Component.text(" "));
                            bg.setItemMeta(bgMeta);
                        }
                        for (int i = 0; i < 27; i++) {
                            inv.setItem(i, bg);
                        }

                        // Slot 13: Overview
                        ItemStack overview = new ItemStack(Material.NETHER_STAR);
                        ItemMeta ovm = overview.getItemMeta();
                        if (ovm != null) {
                            ovm.displayName(net.kyori.adventure.text.Component.text(enNow ? "§e§lBank & Pocket Overview" : "§e§lСводка банка и кармана"));
                            List<net.kyori.adventure.text.Component> lore = new ArrayList<>();
                            lore.add(net.kyori.adventure.text.Component.text(enNow
                                ? ("§7Pocket Money: §a" + pocket + " coins §8(in-game)")
                                : ("§7В кармане: §a" + pocket + " монет §8(в игре)")));
                            lore.add(net.kyori.adventure.text.Component.text(enNow
                                ? ("§7Web Bank: §b" + bank + " coins §8(minigames)")
                                : ("§7Веб-банк: §b" + bank + " монет §8(мини-игры)")));
                            lore.add(net.kyori.adventure.text.Component.text(linked
                                ? ((enNow ? "§7Linked Account: §f" : "§7Привязанный аккаунт: §f") + username)
                                : (enNow ? "§cAccount Not Linked (/website link)" : "§cАккаунт не привязан (/website link)")));
                            ovm.lore(lore);
                            overview.setItemMeta(ovm);
                        }
                        inv.setItem(13, overview);

                        // Slot 10: Deposit 100
                        ItemStack dep100 = new ItemStack(Material.GOLD_NUGGET);
                        ItemMeta d100m = dep100.getItemMeta();
                        if (d100m != null) {
                            d100m.displayName(net.kyori.adventure.text.Component.text(enNow ? "§a§lDeposit 100 Coins" : "§a§lВнести 100 монет"));
                            d100m.lore(enNow ? List.of(
                                net.kyori.adventure.text.Component.text("§7Move §f100 coins §7from pocket"),
                                net.kyori.adventure.text.Component.text("§7into your Web Bank account.")
                            ) : List.of(
                                net.kyori.adventure.text.Component.text("§7Перевести §f100 монет §7из кармана"),
                                net.kyori.adventure.text.Component.text("§7на счёт в Веб-банке.")
                            ));
                            dep100.setItemMeta(d100m);
                        }
                        inv.setItem(10, dep100);

                        // Slot 11: Deposit 1,000
                        ItemStack dep1k = new ItemStack(Material.GOLD_INGOT);
                        ItemMeta d1km = dep1k.getItemMeta();
                        if (d1km != null) {
                            d1km.displayName(net.kyori.adventure.text.Component.text(enNow ? "§a§lDeposit 1,000 Coins" : "§a§lВнести 1,000 монет"));
                            d1km.lore(enNow ? List.of(
                                net.kyori.adventure.text.Component.text("§7Move §f1,000 coins §7from pocket"),
                                net.kyori.adventure.text.Component.text("§7into your Web Bank account.")
                            ) : List.of(
                                net.kyori.adventure.text.Component.text("§7Перевести §f1,000 монет §7из кармана"),
                                net.kyori.adventure.text.Component.text("§7на счёт в Веб-банке.")
                            ));
                            dep1k.setItemMeta(d1km);
                        }
                        inv.setItem(11, dep1k);

                        // Slot 12: Deposit All
                        ItemStack depAll = new ItemStack(Material.CHEST);
                        ItemMeta dallm = depAll.getItemMeta();
                        if (dallm != null) {
                            dallm.displayName(net.kyori.adventure.text.Component.text(enNow ? "§2§lDeposit ALL Coins" : "§2§lВнести ВСЕ монеты"));
                            dallm.lore(enNow ? List.of(
                                net.kyori.adventure.text.Component.text("§7Move all §a" + pocket + " coins §7from"),
                                net.kyori.adventure.text.Component.text("§7pocket into your Web Bank account.")
                            ) : List.of(
                                net.kyori.adventure.text.Component.text("§7Перевести все §a" + pocket + " монет §7из"),
                                net.kyori.adventure.text.Component.text("§7кармана в Веб-банк.")
                            ));
                            depAll.setItemMeta(dallm);
                        }
                        inv.setItem(12, depAll);

                        // Slot 14: Withdraw 100
                        ItemStack with100 = new ItemStack(Material.EMERALD);
                        ItemMeta w100m = with100.getItemMeta();
                        if (w100m != null) {
                            w100m.displayName(net.kyori.adventure.text.Component.text(enNow ? "§b§lWithdraw 100 Coins" : "§b§lСнять 100 монет"));
                            w100m.lore(enNow ? List.of(
                                net.kyori.adventure.text.Component.text("§7Move §f100 coins §7from Web Bank"),
                                net.kyori.adventure.text.Component.text("§7into your pocket money.")
                            ) : List.of(
                                net.kyori.adventure.text.Component.text("§7Перевести §f100 монет §7из Веб-банка"),
                                net.kyori.adventure.text.Component.text("§7в карман.")
                            ));
                            with100.setItemMeta(w100m);
                        }
                        inv.setItem(14, with100);

                        // Slot 15: Withdraw 1,000
                        ItemStack with1k = new ItemStack(Material.EMERALD_BLOCK);
                        ItemMeta w1km = with1k.getItemMeta();
                        if (w1km != null) {
                            w1km.displayName(net.kyori.adventure.text.Component.text(enNow ? "§b§lWithdraw 1,000 Coins" : "§b§lСнять 1,000 монет"));
                            w1km.lore(enNow ? List.of(
                                net.kyori.adventure.text.Component.text("§7Move §f1,000 coins §7from Web Bank"),
                                net.kyori.adventure.text.Component.text("§7into your pocket money.")
                            ) : List.of(
                                net.kyori.adventure.text.Component.text("§7Перевести §f1,000 монет §7из Веб-банка"),
                                net.kyori.adventure.text.Component.text("§7в карман.")
                            ));
                            with1k.setItemMeta(w1km);
                        }
                        inv.setItem(15, with1k);

                        // Slot 16: Withdraw All
                        ItemStack withAll = new ItemStack(Material.DISPENSER);
                        ItemMeta wallm = withAll.getItemMeta();
                        if (wallm != null) {
                            wallm.displayName(net.kyori.adventure.text.Component.text(enNow ? "§3§lWithdraw ALL Coins" : "§3§lСнять ВСЕ монеты"));
                            wallm.lore(enNow ? List.of(
                                net.kyori.adventure.text.Component.text("§7Move all §b" + bank + " coins §7from"),
                                net.kyori.adventure.text.Component.text("§7Web Bank into your pocket.")
                            ) : List.of(
                                net.kyori.adventure.text.Component.text("§7Перевести все §b" + bank + " монет §7из"),
                                net.kyori.adventure.text.Component.text("§7Веб-банка в карман.")
                            ));
                            withAll.setItemMeta(wallm);
                        }
                        inv.setItem(16, withAll);

                        player.openInventory(inv);
                        player.playSound(player.getLocation(), Sound.BLOCK_CHEST_OPEN, 0.8f, 1.2f);
                    });
                }
            } catch (Exception e) {
                getLogger().warning("Failed to open bank GUI: " + e.getMessage());
            }
        });
    }

    private void performBankAction(Player player, String action, long amount) {
        UUID uuid = player.getUniqueId();
        getServer().getScheduler().runTaskAsynchronously(this, () -> {
            try {
                var body = new com.google.gson.JsonObject();
                body.addProperty("uuid", uuid.toString());
                body.addProperty("action", action);
                body.addProperty("amount", amount);
                var resp = post(bankActionUrl, body.toString(), requestTimeout);
                if (resp != null && resp.statusCode() == 200) {
                    var obj = com.google.gson.JsonParser.parseString(resp.body()).getAsJsonObject();
                    boolean success = obj.has("success") && obj.get("success").getAsBoolean();
                    String msg = obj.has("message") ? obj.get("message").getAsString() : "";
                    long pocket = obj.has("pocket_coins") ? obj.get("pocket_coins").getAsLong() : 0;
                    long bank = obj.has("bank_coins") ? obj.get("bank_coins").getAsLong() : 0;

                    getServer().getScheduler().runTask(this, () -> {
                        if (!player.isOnline()) return;
                        boolean enNow = isEnglish(getPlayerLang(player));
                        if (success) {
                            player.sendMessage((enNow ? "§a[Bank] " : "§a[Банк] ") + msg);
                            player.sendMessage(String.format(Locale.ROOT,
                                enNow ? "§7 Pocket: §a%d coins §7| Web Bank: §b%d coins" : "§7 Карман: §a%d монет §7| Веб-банк: §b%d монет",
                                pocket, bank));
                            player.playSound(player.getLocation(), Sound.ENTITY_PLAYER_LEVELUP, 1.0f, 1.5f);
                            // Refresh GUI if open
                            if (player.getOpenInventory().getTopInventory().getHolder() instanceof BankGuiHolder) {
                                openBankGui(player);
                            }
                        } else {
                            player.sendMessage((enNow ? "§c[Bank] " : "§c[Банк] ") + msg);
                            player.playSound(player.getLocation(), Sound.ENTITY_VILLAGER_NO, 1.0f, 1.0f);
                        }
                    });
                } else {
                    getServer().getScheduler().runTask(this, () -> {
                        if (player.isOnline()) {
                            player.sendMessage(tr(player, "§c[Банк] Сервис банка сейчас недоступен. Попробуйте позже.", "§c[Bank] Bank service unavailable. Try again shortly."));
                            player.playSound(player.getLocation(), Sound.ENTITY_VILLAGER_NO, 1.0f, 1.0f);
                        }
                    });
                }
            } catch (Exception e) {
                getLogger().warning("Failed bank action: " + e.getMessage());
            }
        });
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

    /** Bounded NBT codec. Keeps every player tag, and atomically replaces only the
     * selected inventory entry plus a replay receipt in Bukkit's persistent data. */
    static final class InventoryNbt {
        static final String RECEIPT = "linkbridge:inventory_delete";
        record Tag(int type, Object value) {}
        record Tags(int type, List<Tag> values) {}
        final Map<String, Tag> root;
        private InventoryNbt(Map<String, Tag> root) { this.root = root; }
        static Map<String, Tag> compound(Tag tag) throws IOException {
            if (tag == null || tag.type != 10) throw new IOException("Expected compound");
            @SuppressWarnings("unchecked") var map = (Map<String, Tag>) tag.value;
            return map;
        }
        static InventoryNbt read(byte[] compressed) throws IOException {
            try (var gzip = new GZIPInputStream(new ByteArrayInputStream(compressed))) {
                byte[] bytes = gzip.readNBytes(16 * 1024 * 1024 + 1);
                if (bytes.length > 16 * 1024 * 1024) throw new IOException("Player data too large");
                var in = new DataInputStream(new ByteArrayInputStream(bytes));
                if (in.readUnsignedByte() != 10) throw new IOException("Invalid NBT root");
                in.readUTF();
                var result = new InventoryNbt(compound(readTag(in, 10, 0)));
                if (in.available() != 0) throw new IOException("Trailing NBT");
                return result;
            }
        }
        static int length(DataInputStream in) throws IOException {
            int n = in.readInt();
            if (n < 0 || n > 1048576) throw new IOException("Invalid NBT length");
            return n;
        }
        private static Tag readTag(DataInputStream in, int type, int depth) throws IOException {
            if (depth > 64) throw new IOException("NBT nesting limit");
            Object value = switch (type) {
                case 1 -> in.readByte(); case 2 -> in.readShort(); case 3 -> in.readInt();
                case 4 -> in.readLong(); case 5 -> in.readFloat(); case 6 -> in.readDouble();
                case 7 -> { byte[] a = new byte[length(in)]; in.readFully(a); yield a; }
                case 8 -> in.readUTF();
                case 9 -> {
                    int child = in.readUnsignedByte(), count = length(in);
                    if (child == 0 && count != 0) throw new IOException("Invalid list");
                    var list = new ArrayList<Tag>();
                    for (int i=0; i<count; i++) list.add(readTag(in, child, depth+1));
                    yield new Tags(child, list);
                }
                case 10 -> {
                    var map = new TreeMap<String, Tag>();
                    int child;
                    while ((child = in.readUnsignedByte()) != 0) {
                        String name = in.readUTF();
                        if (map.put(name, readTag(in, child, depth+1)) != null) throw new IOException("Duplicate tag");
                    }
                    yield map;
                }
                case 11 -> { int[] a = new int[length(in)]; for(int i=0;i<a.length;i++) a[i]=in.readInt(); yield a; }
                case 12 -> { long[] a = new long[length(in)]; for(int i=0;i<a.length;i++) a[i]=in.readLong(); yield a; }
                default -> throw new IOException("Unknown NBT type");
            };
            return new Tag(type, value);
        }
        private static void writeTag(DataOutputStream out, Tag tag) throws IOException {
            switch(tag.type) {
                case 1 -> out.writeByte((Byte)tag.value); case 2 -> out.writeShort((Short)tag.value);
                case 3 -> out.writeInt((Integer)tag.value); case 4 -> out.writeLong((Long)tag.value);
                case 5 -> out.writeFloat((Float)tag.value); case 6 -> out.writeDouble((Double)tag.value);
                case 7 -> { var a=(byte[])tag.value; out.writeInt(a.length); out.write(a); }
                case 8 -> out.writeUTF((String)tag.value);
                case 9 -> {
                    var a=(Tags)tag.value;
                    int elemType = (a.type == 0 && !a.values.isEmpty()) ? a.values.get(0).type : a.type;
                    out.writeByte(elemType);
                    out.writeInt(a.values.size());
                    for(var t:a.values) writeTag(out,t);
                }
                case 10 -> {
                    for(var entry:new TreeMap<>(compound(tag)).entrySet()) {
                        out.writeByte(entry.getValue().type); out.writeUTF(entry.getKey()); writeTag(out,entry.getValue());
                    }
                    out.writeByte(0);
                }
                case 11 -> { var a=(int[])tag.value; out.writeInt(a.length); for(int n:a) out.writeInt(n); }
                case 12 -> { var a=(long[])tag.value; out.writeInt(a.length); for(long n:a) out.writeLong(n); }
                default -> throw new IOException("Unknown NBT type");
            }
        }
        byte[] bytes() throws IOException {
            var buffer = new ByteArrayOutputStream();
            try(var out=new DataOutputStream(new GZIPOutputStream(buffer))) {
                out.writeByte(10); out.writeUTF(""); writeTag(out,new Tag(10,root));
            }
            return buffer.toByteArray();
        }
        static String fingerprint(byte[] item) throws Exception { return fingerprint(read(item).root); }
        static String fingerprint(Map<String, Tag> item) throws Exception {
            var normalized = new TreeMap<>(item);
            normalized.remove("DataVersion"); normalized.remove("Slot"); normalized.remove("slot");
            var buffer = new ByteArrayOutputStream();
            writeTag(new DataOutputStream(buffer), new Tag(10,normalized));
            return HexFormat.of().formatHex(MessageDigest.getInstance("SHA-256").digest(buffer.toByteArray()));
        }
        Tags inventory() throws IOException {
            Tag tag = root.get("Inventory");
            if(tag == null) tag = root.get("inventory");
            if(tag == null) return new Tags(10,new ArrayList<>());
            if(tag.type != 9) throw new IOException("Unsupported inventory format");
            Tags tags = (Tags)tag.value;
            if(tags.type != 10 && !(tags.type == 0 && tags.values.isEmpty())) throw new IOException("Unsupported inventory entries");
            return tags;
        }
        static int slot(Map<String, Tag> entry) throws IOException {
            Tag tag = entry.getOrDefault("Slot",entry.get("slot"));
            if(tag == null || !(tag.value instanceof Number n)) throw new IOException("Unsupported slot format");
            int raw = n.intValue() & 255;
            if(raw <= 35) return raw;
            if(raw >= 100 && raw <= 103) return raw - 64;
            if(raw == 150) return 40;
            throw new IOException("Unsupported inventory slot");
        }
        static Map<String, Tag> item(Map<String, Tag> entry) throws IOException {
            return entry.containsKey("item") ? compound(entry.get("item")) : entry;
        }
        // Since 1.21.5, armor and off hand are in the equipment compound,
        // while storage remains in Inventory. Never treat those as empty storage.
        static final String[] EQUIPMENT = {"feet", "legs", "chest", "head", "offhand"};
        Map<Integer, Map<String,Tag>> slots() throws IOException {
            var result = new TreeMap<Integer,Map<String,Tag>>();
            for(var tag:inventory().values) {
                var entry = compound(tag);
                if(result.put(slot(entry),item(entry)) != null) throw new IOException("Duplicate slot");
            }
            if(root.containsKey("equipment")) {
                var equipment = compound(root.get("equipment"));
                for(int i=0;i<EQUIPMENT.length;i++) {
                    var entry = equipment.get(EQUIPMENT[i]);
                    if(entry != null && result.put(i+36,compound(entry)) != null) throw new IOException("Duplicate equipment");
                }
            }
            return result;
        }
        Map<Integer, Map<String, Tag>> enderSlots() throws IOException {
            var result = new TreeMap<Integer, Map<String, Tag>>();
            Tag tag = root.get("EnderItems");
            if (tag == null) return result;
            if (tag.type != 9) throw new IOException("Unsupported EnderItems format");
            Tags tags = (Tags) tag.value;
            if (tags.type != 10 && !(tags.type == 0 && tags.values.isEmpty())) throw new IOException("Unsupported EnderItems entries");
            for (var child : tags.values) {
                var entry = compound(child);
                Tag slotTag = entry.getOrDefault("Slot", entry.get("slot"));
                if (slotTag == null || !(slotTag.value instanceof Number n)) continue;
                int s = n.intValue() & 255;
                if (s >= 0 && s < 27) result.put(s, item(entry));
            }
            return result;
        }
        boolean delete(int index, String expected, String id) throws Exception {
            if((id + ":deleted").equals(receipt())) return true;
            if((id + ":conflict").equals(receipt())) return false;
            var current = slots().get(index);
            if(current == null || !expected.equals(fingerprint(current))) {
                receipt(id + ":conflict");
                return false;
            }
            if(index >= 36 && root.containsKey("equipment")
                && compound(root.get("equipment")).containsKey(EQUIPMENT[index-36])) {
                compound(root.get("equipment")).remove(EQUIPMENT[index-36]);
            } else {
                inventory().values.removeIf(tag -> {
                    try { return slot(compound(tag)) == index; }
                    catch(IOException error) { throw new java.io.UncheckedIOException(error); }
                });
            }
            receipt(id + ":deleted");
            return true;
        }
        // Lossless partial escrow / insertion in the modern saved-player layout.
        void replaceMarketItem(int index, Map<String,Tag> replacement) throws IOException {
            if(index<0 || index>40) throw new IOException("Invalid slot");
            if(index>=36 && root.containsKey("equipment")) {
                var equipment=compound(root.get("equipment"));
                if(replacement==null) equipment.remove(EQUIPMENT[index-36]);
                else {
                    var copy=new TreeMap<>(replacement); copy.remove("DataVersion"); copy.remove("Slot"); copy.remove("slot");
                    equipment.put(EQUIPMENT[index-36],new Tag(10,copy));
                }
            } else {
                String invKey = (root.containsKey("inventory") && !root.containsKey("Inventory")) ? "inventory" : "Inventory";
                Tags entries=inventory();
                if(!root.containsKey(invKey)) root.put(invKey,new Tag(9,entries));
                entries.values.removeIf(tag -> {
                    try { return slot(compound(tag))==index; }
                    catch(IOException error) { throw new java.io.UncheckedIOException(error); }
                });
                if(replacement!=null) {
                    var copy=new TreeMap<>(replacement); copy.remove("DataVersion"); copy.remove("slot");
                    copy.put("Slot",new Tag(1,(byte)(index<36?index:index==40?150:index+64)));
                    entries.values.add(new Tag(10,copy));
                    if(entries.type == 0) {
                        root.put(invKey, new Tag(9, new Tags(10, entries.values)));
                    }
                }
            }
        }
        String economyReceipt() throws IOException {
            Tag values=root.get("BukkitValues");if(values==null)return "";
            Tag value=compound(values).get("linkbridge:economy_task");
            return value!=null&&value.type==8?(String)value.value:"";
        }
        String marketReceipt() throws IOException {
            Tag values=root.get("BukkitValues");
            if(values==null) return "";
            Tag value=compound(values).get("linkbridge:marketplace");
            return value!=null && value.type==8 ? (String)value.value : "";
        }
        void marketReceipt(String receipt) throws IOException {
            if(!root.containsKey("BukkitValues")) root.put("BukkitValues",new Tag(10,new TreeMap<String,Tag>()));
            compound(root.get("BukkitValues")).put("linkbridge:marketplace",new Tag(8,receipt));
        }
        String receipt() throws IOException {
            Tag values = root.get("BukkitValues");
            if(values == null) return "";
            Tag receipt = compound(values).get(RECEIPT);
            return receipt != null && receipt.type == 8 ? (String)receipt.value : "";
        }
        void receipt(String id) throws IOException {
            if(!root.containsKey("BukkitValues")) root.put("BukkitValues",new Tag(10,new TreeMap<String,Tag>()));
            compound(root.get("BukkitValues")).put(RECEIPT,new Tag(8,id));
        }
        byte[] itemBytes(Map<String,Tag> item) throws IOException {
            var copy = new TreeMap<>(item);
            copy.remove("Slot"); copy.remove("slot");
            Tag version = root.get("DataVersion");
            if(version == null) throw new IOException("Missing data version");
            copy.put("DataVersion",version);
            return new InventoryNbt(copy).bytes();
        }
        void save(Path file) throws IOException {
            Path staged = Files.createTempFile(file.getParent(), ".linkbridge-", ".dat");
            try {
                try(var channel=java.nio.channels.FileChannel.open(staged,StandardOpenOption.WRITE)) {
                    var buffer=java.nio.ByteBuffer.wrap(bytes());
                    while(buffer.hasRemaining()) channel.write(buffer);
                    channel.force(true);
                }
                Files.copy(file,file.resolveSibling(file.getFileName()+".linkbridge-backup"),StandardCopyOption.REPLACE_EXISTING);
                Files.move(staged,file,StandardCopyOption.ATOMIC_MOVE,StandardCopyOption.REPLACE_EXISTING);
            } finally { Files.deleteIfExists(staged); }
        }
    }

    // --- Dedicated In-Game Staff Characters (Admin / Moderator) ----------------

    private boolean isStaffCharacter(Player player) {
        return player != null && staffRanks.containsKey(player.getUniqueId());
    }

    private boolean isStaffCharacter(UUID uuid) {
        return uuid != null && staffRanks.containsKey(uuid);
    }

    private boolean isStaffAdmin(Player player) {
        return player != null && "admin".equalsIgnoreCase(staffRanks.get(player.getUniqueId()));
    }

    private static boolean isGameModeCommand(String rawCommand) {
        if (rawCommand == null) return false;
        String trimmed = rawCommand.trim();
        while (trimmed.startsWith("/")) {
            trimmed = trimmed.substring(1).trim();
        }
        if (trimmed.isEmpty()) return false;
        String cmd = trimmed.split("\\s+", 2)[0].toLowerCase(Locale.ROOT);
        return cmd.equals("gamemode") || cmd.equals("gm") || cmd.equals("gmc")
            || cmd.equals("gms") || cmd.equals("gma") || cmd.equals("gmsp")
            || cmd.equals("minecraft:gamemode") || cmd.equals("essentials:gamemode")
            || cmd.equals("essentials:gm");
    }

    private void clearStaffAttachment(UUID uuid) {
        PermissionAttachment existing = staffAttachments.remove(uuid);
        if (existing != null) {
            try {
                existing.remove();
            } catch (Exception ignored) {}
        }
    }

    private void applyStaffState(Player player, String rank) {
        if (player == null || !player.isOnline()) return;
        UUID uuid = player.getUniqueId();
        boolean isAdmin = "admin".equalsIgnoreCase(rank);
        if (staffActiveKey != null) {
            player.getPersistentDataContainer().set(staffActiveKey, org.bukkit.persistence.PersistentDataType.BYTE, (byte) 1);
        }
        if (staffDemoteResetKey != null) {
            player.getPersistentDataContainer().remove(staffDemoteResetKey);
        }
        if (!isAdmin && player.getGameMode() != GameMode.SPECTATOR) {
            player.setGameMode(GameMode.SPECTATOR);
        }
        clearStaffAttachment(uuid);
        PermissionAttachment att = player.addAttachment(this);
        // Base Moderator permissions
        att.setPermission("linkbridge.staff", true);
        att.setPermission("linkbridge.inspect", true);
        att.setPermission("grim.alerts", true);
        att.setPermission("coreprotect.inspect", true);
        att.setPermission("coreprotect.lookup", true);
        att.setPermission("coreprotect.near", true);
        att.setPermission("minecraft.command.teleport", true);
        att.setPermission("bukkit.command.teleport", true);
        att.setPermission("essentials.tp", true);
        att.setPermission("essentials.tpo", true);
        att.setPermission("essentials.tppos", true);
        att.setPermission("essentials.kick", true);
        att.setPermission("bukkit.command.kick", true);
        att.setPermission("essentials.mute", true);
        att.setPermission("essentials.invsee", true);
        att.setPermission("essentials.enderchest", true);
        // Additional Admin permissions
        if (isAdmin) {
            att.setPermission("minecraft.command.ban", true);
            att.setPermission("minecraft.command.pardon", true);
            att.setPermission("essentials.ban", true);
            att.setPermission("essentials.tempban", true);
            att.setPermission("essentials.unban", true);
            att.setPermission("coreprotect.rollback", true);
            att.setPermission("coreprotect.restore", true);
            att.setPermission("essentials.broadcast", true);
            att.setPermission("minecraft.command.say", true);
            att.setPermission("minecraft.command.weather", true);
            att.setPermission("essentials.weather", true);
            att.setPermission("minecraft.command.time", true);
            att.setPermission("essentials.time", true);
            att.setPermission("essentials.time.set", true);
            att.setPermission("minecraft.command.kill", true);
            att.setPermission("essentials.kill", true);
            att.setPermission("minecraft.command.clear", true);
            att.setPermission("essentials.clearinventory", true);
            att.setPermission("minecraft.command.whitelist", true);
            att.setPermission("minecraft.command.gamemode", true);
            att.setPermission("bukkit.command.gamemode", true);
            att.setPermission("essentials.gamemode", true);
            att.setPermission("essentials.gamemode.survival", true);
            att.setPermission("essentials.gamemode.creative", true);
            att.setPermission("essentials.gamemode.adventure", true);
            att.setPermission("essentials.gamemode.spectator", true);
        } else {
            // Explicitly deny gamemode for Moderators
            att.setPermission("minecraft.command.gamemode", false);
            att.setPermission("bukkit.command.gamemode", false);
            att.setPermission("essentials.gamemode", false);
        }
        // Explicitly deny op commands for both ranks
        att.setPermission("minecraft.command.op", false);
        att.setPermission("minecraft.command.deop", false);
        att.setPermission("minecraft.command.op.give", false);
        att.setPermission("minecraft.command.op.take", false);
        staffAttachments.put(uuid, att);
        player.recalculatePermissions();
        applyStaffVisibility(player);
    }

    private void applyStaffVisibility(Player staff) {
        if (staff == null || !staff.isOnline()) return;
        UUID staffId = staff.getUniqueId();
        boolean hidden = vanishedStaff.contains(staffId);
        for (Player other : getServer().getOnlinePlayers()) {
            if (other.getUniqueId().equals(staffId)) continue;
            if (hidden && !isStaffCharacter(other)) {
                other.hidePlayer(this, staff);
            } else {
                other.showPlayer(this, staff);
            }
            // Staff members always see all other staff (including vanished colleagues).
            if (isStaffCharacter(staff)) {
                staff.showPlayer(this, other);
            }
        }
        updateBlueMapPlayerVisibility(staff, !hidden);
    }

    private void revokeOnlineStaff(Player player) {
        UUID uuid = player.getUniqueId();
        if (staffDemoteResetKey != null) {
            player.getPersistentDataContainer().set(staffDemoteResetKey, org.bukkit.persistence.PersistentDataType.BYTE, (byte) 1);
        }
        if (staffActiveKey != null) {
            player.getPersistentDataContainer().remove(staffActiveKey);
        }
        clearStaffAttachment(uuid);
        vanishedStaff.remove(uuid);
        for (Player other : getServer().getOnlinePlayers()) {
            if (!other.getUniqueId().equals(uuid)) {
                other.showPlayer(this, player);
            }
        }
        updateBlueMapPlayerVisibility(player, true);
        player.recalculatePermissions();
        player.kick(Component.text(tr(player,
            "§cВаши служебные права отозваны на сайте.",
            "§cYour staff privileges have been revoked on the website.")));
    }

    private void applySyncedStaffCharacters(Map<UUID, String> nextStaff) {
        Map<UUID, String> previous = new HashMap<>(staffRanks);
        staffRanks.keySet().retainAll(nextStaff.keySet());
        staffRanks.putAll(nextStaff);

        for (Player player : getServer().getOnlinePlayers()) {
            UUID uuid = player.getUniqueId();
            String nextRank = nextStaff.get(uuid);
            String prevRank = previous.get(uuid);
            boolean hadActiveKey = staffActiveKey != null
                && player.getPersistentDataContainer().has(staffActiveKey, org.bukkit.persistence.PersistentDataType.BYTE);

            if (nextRank != null) {
                if (prevRank == null) {
                    vanishedStaff.add(uuid);
                }
                boolean needsModeLock = !"admin".equalsIgnoreCase(nextRank) && player.getGameMode() != GameMode.SPECTATOR;
                if (!nextRank.equals(prevRank) || !staffAttachments.containsKey(uuid) || needsModeLock) {
                    applyStaffState(player, nextRank);
                } else {
                    applyStaffVisibility(player);
                }
            } else if (prevRank != null || hadActiveKey) {
                revokeOnlineStaff(player);
            }
        }
    }

    private boolean handleStaffJoin(Player player, PlayerJoinEvent event) {
        UUID uuid = player.getUniqueId();
        boolean needsReset = staffDemoteResetKey != null
            && player.getPersistentDataContainer().has(staffDemoteResetKey, org.bukkit.persistence.PersistentDataType.BYTE);
        boolean hadActiveKey = staffActiveKey != null
            && player.getPersistentDataContainer().has(staffActiveKey, org.bukkit.persistence.PersistentDataType.BYTE);
        String rank = staffRanks.get(uuid);

        if (rank != null) {
            event.joinMessage(null);
            vanishedStaff.add(uuid);
            applyStaffState(player, rank);
            boolean isAdm = "admin".equalsIgnoreCase(rank);
            player.sendMessage(tr(player,
                "§b[Staff] §7Вы вошли как служебный персонаж (" + (isAdm ? "§c[Admin]" : "§b[Moder]") + "§7) в режиме §fSpectator §7и §f/vanish§7. Вход скрыт.",
                "§b[Staff] §7Joined as staff (" + (isAdm ? "§c[Admin]" : "§b[Moder]") + "§7) in §fSpectator §7and §f/vanish§7. Join hidden."));
            return true;
        }
        if (needsReset || hadActiveKey) {
            if (staffDemoteResetKey != null) {
                player.getPersistentDataContainer().remove(staffDemoteResetKey);
            }
            if (staffActiveKey != null) {
                player.getPersistentDataContainer().remove(staffActiveKey);
            }
            clearStaffAttachment(uuid);
            vanishedStaff.remove(uuid);
            player.setGameMode(GameMode.SURVIVAL);
            if (!getServer().getWorlds().isEmpty()) {
                player.teleport(getServer().getWorlds().get(0).getSpawnLocation());
            }
            player.sendMessage(tr(player,
                "§e[Staff] Служебный статус снят — вы возвращены в Survival на спавне.",
                "§e[Staff] Staff status removed — returned to Survival at spawn."));
        }
        return false;
    }

    @EventHandler(priority = EventPriority.HIGHEST, ignoreCancelled = true)
    public void onStaffGameModeChange(PlayerGameModeChangeEvent event) {
        Player player = event.getPlayer();
        if (isStaffCharacter(player) && !isStaffAdmin(player) && event.getNewGameMode() != GameMode.SPECTATOR) {
            event.setCancelled(true);
            player.sendMessage(tr(player,
                "§c[Staff] Служебный персонаж модератора зафиксирован в режиме Spectator.",
                "§c[Staff] Moderator staff characters are locked to Spectator mode."));
        }
    }

    @EventHandler(priority = EventPriority.MONITOR)
    public void onStaffWorldChange(PlayerChangedWorldEvent event) {
        Player player = event.getPlayer();
        if (isStaffCharacter(player)) {
            if (!isStaffAdmin(player) && player.getGameMode() != GameMode.SPECTATOR) {
                player.setGameMode(GameMode.SPECTATOR);
            }
            applyStaffVisibility(player);
        }
    }

    @EventHandler(priority = EventPriority.MONITOR)
    public void onStaffRespawn(PlayerRespawnEvent event) {
        Player player = event.getPlayer();
        if (isStaffCharacter(player)) {
            getServer().getScheduler().runTask(this, () -> {
                if (player.isOnline() && isStaffCharacter(player)) {
                    if (!isStaffAdmin(player)) {
                        player.setGameMode(GameMode.SPECTATOR);
                    }
                    applyStaffVisibility(player);
                }
            });
        }
    }

    @EventHandler(priority = EventPriority.HIGHEST)
    public void onPaperServerListPing(PaperServerListPingEvent event) {
        if (vanishedStaff.isEmpty()) return;
        event.getListedPlayers().removeIf(info -> info.id() != null && vanishedStaff.contains(info.id()));
        int visible = (int) getServer().getOnlinePlayers().stream()
            .filter(p -> !vanishedStaff.contains(p.getUniqueId()))
            .count();
        event.setNumPlayers(visible);
    }

    private void vanishCommand(Player player) {
        if (!isStaffCharacter(player)) {
            player.sendMessage(tr(player,
                "§cЭта команда доступна только служебным персонажам.",
                "§cThis command is only available to staff characters."));
            return;
        }
        UUID uuid = player.getUniqueId();
        boolean nowHidden;
        if (vanishedStaff.contains(uuid)) {
            vanishedStaff.remove(uuid);
            nowHidden = false;
        } else {
            vanishedStaff.add(uuid);
            nowHidden = true;
        }
        applyStaffVisibility(player);
        if (nowHidden) {
            player.sendMessage(tr(player,
                "§b[Staff] §7Режим §f/vanish §aВКЛЮЧЁН§7: вы скрыты из таба, /list, BlueMap и счётчика онлайна. Обычный чат заблокирован.",
                "§b[Staff] §7Vanish §aENABLED§7: hidden from tablist, /list, BlueMap, and online counters. Chat blocked."));
        } else {
            String rankTag = "admin".equalsIgnoreCase(staffRanks.get(uuid)) ? "§c[Admin]" : "§b[Moder]";
            player.sendMessage(tr(player,
                "§b[Staff] §7Режим §f/vanish §cВЫКЛЮЧЕН§7: вы видны в табе и чате как " + rankTag + "§7.",
                "§b[Staff] §7Vanish §cDISABLED§7: visible in tablist and chat as " + rankTag + "§7."));
        }
    }

    private void staffLinkCommand(Player player, String[] args) {
        if (args.length != 1 || args[0].trim().isEmpty()) {
            player.sendMessage(tr(player,
                "§e[Staff] Использование: §f/stafflink <КОД> §7(код берётся в Админ/Модер-панели сайта)",
                "§e[Staff] Usage: §f/stafflink <CODE> §7(generate a code in the web Admin/Mod panel)"));
            return;
        }
        if (staffLinkUrl.isBlank() || serviceToken.isBlank()) {
            player.sendMessage(tr(player,
                "§c[Staff] Привязка служебных персонажей отключена на сервере.",
                "§c[Staff] Staff character linking is disabled on this server."));
            return;
        }
        if (!allowAttempt(player.getUniqueId())) {
            player.sendMessage(tr(player,
                "§e[Staff] Подождите пару секунд и повторите.",
                "§e[Staff] Wait a few seconds and try again."));
            return;
        }
        String code = args[0].trim().toUpperCase(Locale.ROOT);
        UUID uuid = player.getUniqueId();
        String username = player.getName();
        String body = "{\"code\":\"" + jsonEscape(code)
            + "\",\"uuid\":\"" + jsonEscape(uuid.toString())
            + "\",\"username\":\"" + jsonEscape(username) + "\"}";

        getServer().getScheduler().runTaskAsynchronously(this, () -> {
            try {
                HttpResponse<String> resp = post(staffLinkUrl, body, requestTimeout);
                int status = resp == null ? 0 : resp.statusCode();
                String respBody = resp == null ? "" : resp.body();
                getServer().getScheduler().runTask(this, () -> {
                    if (!player.isOnline()) return;
                    if (status == 200) {
                        String rank = "moderator";
                        try {
                            var obj = com.google.gson.JsonParser.parseString(respBody).getAsJsonObject();
                            if (obj.has("rank")) {
                                rank = obj.get("rank").getAsString().trim().toLowerCase(Locale.ROOT);
                            }
                        } catch (Exception ignored) {}
                        staffRanks.put(uuid, rank);
                        vanishedStaff.add(uuid);
                        applyStaffState(player, rank);
                        boolean isAdm = "admin".equalsIgnoreCase(rank);
                        player.sendMessage(tr(player,
                            "§a[Staff] Служебный персонаж привязан! Ранг: " + (isAdm ? "§c[Admin]" : "§b[Moder]") + "§a. Вы переведены в Spectator и /vanish.",
                            "§a[Staff] Staff character linked! Rank: " + (isAdm ? "§c[Admin]" : "§b[Moder]") + "§a. Switched to Spectator and /vanish."));
                    } else if (status == 404) {
                        player.sendMessage(tr(player,
                            "§c[Staff] Код недействителен, уже использован или истёк.",
                            "§c[Staff] Code is invalid, already used, or expired."));
                    } else if (status == 403) {
                        player.sendMessage(tr(player,
                            "§c[Staff] У аккаунта на сайте нет прав администратора или модератора.",
                            "§c[Staff] The website account does not have admin or moderator permissions."));
                    } else if (status == 409) {
                        player.sendMessage(tr(player,
                            "§c[Staff] Этот игровой аккаунт уже привязан как обычный игрок или другой служебный персонаж. Используйте отдельный аккаунт.",
                            "§c[Staff] This Minecraft account is already linked as a regular player or another staff character. Use a separate account."));
                    } else {
                        player.sendMessage(tr(player,
                            "§c[Staff] Ошибка привязки (HTTP " + status + "). Попробуйте позже.",
                            "§c[Staff] Linking failed (HTTP " + status + "). Try again later."));
                    }
                });
            } catch (Exception e) {
                getServer().getScheduler().runTask(this, () -> {
                    if (player.isOnline()) {
                        player.sendMessage(tr(player,
                            "§c[Staff] Не удалось связаться с панелью.",
                            "§c[Staff] Could not reach the web panel."));
                    }
                });
            }
        });
    }
}
