package dev.mcpanel.linkbridge;

import java.net.http.HttpResponse;
import java.util.ArrayList;
import java.util.HashMap;
import java.util.Date;
import java.util.HashSet;
import java.util.List;
import java.util.Locale;
import java.util.Map;
import java.util.Set;
import java.util.UUID;
import java.util.concurrent.ConcurrentHashMap;
import java.util.concurrent.ConcurrentLinkedQueue;
import java.util.logging.Handler;
import java.util.logging.LogRecord;
import net.kyori.adventure.text.Component;
import net.kyori.adventure.text.format.NamedTextColor;
import org.bukkit.Location;
import org.bukkit.command.Command;
import org.bukkit.command.CommandSender;
import org.bukkit.entity.Player;
import org.bukkit.event.EventHandler;
import org.bukkit.event.EventPriority;
import org.bukkit.event.Listener;

/** The admin panel of the website: metrics, console and moderation. */
final class AdminConsole implements Listener {

    private final LinkBridgePlugin plugin;

    private final Map<String, Long> antiCheatAlertCooldown = new ConcurrentHashMap<>();

    private final ConcurrentLinkedQueue<String> adminConsoleLogQueue = new ConcurrentLinkedQueue<>();
    private final ConcurrentLinkedQueue<CommandResult> completedCommandsQueue = new ConcurrentLinkedQueue<>();
    private final Map<String, MuteInfo> activeMutes = new ConcurrentHashMap<>();
    private final Set<String> syncedMuteNames = ConcurrentHashMap.newKeySet();
    private final List<String> commandOutputStream = new ArrayList<>();
    private volatile Thread commandOutputThread;
    private volatile boolean adminSyncStartedLogged;
    /** Actions already taken from the panel but not confirmed to it yet. The panel repeats
     *  an action until it is confirmed, so an id in here must not run a second time. */
    private final Set<String> receivedAdminActions = ConcurrentHashMap.newKeySet();
    private volatile String lastAdminSyncWarning = "";
    private volatile long lastAdminSyncWarningAt;

    private static final java.util.regex.Pattern ANSI_ESCAPE =
        java.util.regex.Pattern.compile("\u001B\\[[;\\d]*m");
    private final Map<UUID, Integer> chatSpamStrikes = new ConcurrentHashMap<>();

    AdminConsole(LinkBridgePlugin plugin) {
        this.plugin = plugin;
    }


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
        plugin.getLogger().warning("[Admin] Console and metrics sync failed: " + detail);
    }

    void setupAdminLogCapture() {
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

    record GrimAlert(String player, String check, int vl) {}

    private static final java.util.regex.Pattern GRIM_ALERT = java.util.regex.Pattern.compile(
        "([A-Za-z0-9_.]{2,17})\\s+(?:failed|flagged|нарушил)\\s+([A-Za-z0-9_.-]+)\\*?(?:\\s*\\(?[x×]?(\\d+)\\)?)?",
        java.util.regex.Pattern.CASE_INSENSITIVE | java.util.regex.Pattern.UNICODE_CASE);
    /** How every kick in GrimAC/punishments.yml begins. */
    static final String GRIM_KICK = "Подозрительная активность";
    /** The last check each player failed: the kick itself does not name it. */
    private final Map<String, Long> reportedKicks = new ConcurrentHashMap<>();
    private final Map<UUID, GrimAlert> lastGrimAlert = new ConcurrentHashMap<>();

    /** Reads "Grim » player нарушил Check (x4) ..." in the language of GrimAC/messages.yml or in English. */
    static GrimAlert grimAlert(String line) {
        if (line == null) return null;
        String lower = line.toLowerCase(Locale.ROOT);
        // Not our own log echo, a startup error or a stack trace.
        if (!lower.contains("grim") || lower.contains("[anticheat]") || lower.contains("[error]")
                || lower.contains("exception") || lower.contains("brigadier") || lower.contains(".jar//")) {
            return null;
        }
        var m = GRIM_ALERT.matcher(line.replaceAll("§[0-9a-fk-orA-FK-OR]", ""));
        if (!m.find()) return null;
        int vl = 0;
        if (m.group(3) != null) {
            try { vl = Integer.parseInt(m.group(3)); } catch (NumberFormatException ignored) {}
        }
        return new GrimAlert(m.group(1), m.group(2), vl);
    }

    private void maybeForwardGrimAlert(String line) {
        GrimAlert alert = grimAlert(line);
        if (alert == null) return;
        Player player = plugin.getServer().getPlayerExact(alert.player());
        if (player != null) lastGrimAlert.put(player.getUniqueId(), alert);
        String clean = line.replaceAll("§[0-9a-fk-orA-FK-OR]", "").trim();
        if (clean.length() > 220) clean = clean.substring(0, 220);
        reportAntiCheatAlertAsync(alert.player(), alert.check(), clean, "flag", alert.vl());
    }

    @EventHandler(priority = EventPriority.MONITOR, ignoreCancelled = true)
    public void onAntiCheatKick(org.bukkit.event.player.PlayerKickEvent event) {
        String reason = net.kyori.adventure.text.serializer.plain.PlainTextComponentSerializer.plainText().serialize(event.reason())
            .replaceAll("§[0-9a-fk-orA-FK-OR]", "").strip();
        // Our own checks kick with the same words and have reported it already.
        Long reported = reportedKicks.remove(event.getPlayer().getName());
        if (!reason.startsWith(GRIM_KICK) || (reported != null && System.currentTimeMillis() - reported < 2_000L)) return;
        GrimAlert last = lastGrimAlert.remove(event.getPlayer().getUniqueId());
        reportAntiCheatAlertAsync(event.getPlayer().getName(), last == null ? "GrimAC" : last.check(), reason, "kick", last == null ? 0 : last.vl());
    }

    @EventHandler
    public void onAntiCheatQuit(org.bukkit.event.player.PlayerQuitEvent event) {
        lastGrimAlert.remove(event.getPlayer().getUniqueId());
    }

    private void maybeForwardMinerTrackAlert(String line) {
        if (line == null || plugin.antiCheatAlertUrl.isBlank()) return;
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
        if (plugin.antiCheatAlertUrl.isBlank() || plugin.serviceToken.isBlank() || plugin.serviceToken.contains("${")) {
            return;
        }
        String key = (username + ":" + checkName + ":" + action).toLowerCase(Locale.ROOT);
        long now = System.currentTimeMillis();
        if ("kick".equalsIgnoreCase(action)) reportedKicks.put(username, now);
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
        plugin.getServer().getScheduler().runTaskAsynchronously(plugin, () -> plugin.post(plugin.antiCheatAlertUrl, payload, plugin.requestTimeout));
    }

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
            AdminConsoleAppender appender = new AdminConsoleAppender(plugin);
            appender.start();
            config.addAppender(appender);
            config.getRootLogger().addAppender(appender, org.apache.logging.log4j.Level.ALL, null);
            context.updateLoggers();
            plugin.adminLog4jAppender = appender;
            return true;
        } catch (Throwable error) {
            plugin.getLogger().warning("Could not attach the server log stream: " + error);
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
            plugin.adminLogHandler = new Handler() {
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
            java.util.logging.Logger.getLogger("").addHandler(plugin.adminLogHandler);
        } catch (Exception e) {
            plugin.getLogger().warning("Could not attach admin console log handler: " + e.getMessage());
        }
    }

    @EventHandler(priority = EventPriority.LOWEST)
    public void onPlayerChatModeration(io.papermc.paper.event.player.AsyncChatEvent event) {
        if (event.getPlayer() == null) return;
        Player player = event.getPlayer();
        if (plugin.staffMode.isStaffCharacter(player)) {
            if (plugin.vanishedStaff.contains(player.getUniqueId())) {
                event.setCancelled(true);
                player.sendMessage(plugin.languages.tr(player,
                    "§c[Staff] Вы находитесь в /vanish — чат заблокирован, чтобы не раскрыться. Используйте /vanish для выхода.",
                    "§c[Staff] Chat is blocked while in /vanish. Use /vanish to unhide first."));
                return;
            }
            boolean isAdm = "admin".equalsIgnoreCase(plugin.staffRanks.get(player.getUniqueId()));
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
                boolean en = Languages.isEnglish(plugin.languages.getPlayerLang(player));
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
            player.sendMessage(Component.text(plugin.languages.tr(player,
                "§c[Модерация] Вы сейчас в муте и не можете писать в чат.",
                "§c[Moderation] You are currently muted.")));
            return;
        }
        // --- Chat anti-spam: 1 msg / 2s + max 5 msgs / 12s (kick -> 5m -> 10m -> 20m...) ---
        {
            UUID uuid = player.getUniqueId();
            long now = System.currentTimeMillis();
            boolean en = Languages.isEnglish(plugin.languages.getPlayerLang(player));
            java.util.Deque<Long> recent = plugin.chatRecentMessages.computeIfAbsent(uuid, k -> new java.util.ArrayDeque<>());
            boolean burstViolation;
            long lastMs;
            synchronized (recent) {
                while (!recent.isEmpty() && now - recent.peekFirst() > 12_000L) {
                    recent.pollFirst();
                }
                lastMs = plugin.lastChatMessageAt.getOrDefault(uuid, 0L);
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
                    plugin.getServer().getScheduler().runTask(plugin, () -> {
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
                plugin.hud.sendHudActionBar(player, LinkBridgePlugin.AB_PRIO_DENY, 2000L, en
                    ? "§e[Chat] §7Slow mode: 1 message every 2s (wait " + waitStr + "s)"
                    : "§e[Чат] §7Лимит: 1 сообщение раз в 2 сек (ещё " + waitStr + "с)");
                return;
            }
            plugin.lastChatMessageAt.put(uuid, now);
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

    void syncAdmin() {
        if (plugin.internalBase == null || plugin.internalBase.isBlank() || plugin.serviceToken == null || plugin.serviceToken.isBlank()) {
            warnAdminSync("the panel address or service token is not configured");
            return;
        }
        if (!adminSyncStartedLogged) {
            adminSyncStartedLogged = true;
            plugin.getLogger().info("[Admin] Console and metrics sync started.");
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
        // What the game really needs is what stayed after the last clean-up. Java leaves old data
        // lying around until it needs the room, so plain "used" is high even on an empty server.
        long keptBytes = 0L;
        for (var pool : java.lang.management.ManagementFactory.getMemoryPoolMXBeans()) {
            var kept = pool.getType() == java.lang.management.MemoryType.HEAP ? pool.getCollectionUsage() : null;
            if (kept != null) keptBytes += kept.getUsed();
        }
        long usedMb = keptBytes > 0 ? keptBytes / (1024 * 1024) : Math.max(0, totalMb - freeMb);

        // Collect online players
        com.google.gson.JsonArray playersJson = new com.google.gson.JsonArray();
        for (Player p : plugin.getServer().getOnlinePlayers()) {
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
            pObj.addProperty("is_vanished", plugin.vanishedStaff.contains(p.getUniqueId()));
            pObj.addProperty("is_staff_char", plugin.staffMode.isStaffCharacter(p));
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
        root.addProperty("server_version", plugin.getServer().getName() + " " + plugin.getServer().getMinecraftVersion());
        root.add("online_players", playersJson);
        root.add("console_logs", logsJson);
        root.add("command_results", resultsJson);
        List<String> confirming = List.copyOf(receivedAdminActions);
        com.google.gson.JsonArray receivedJson = new com.google.gson.JsonArray();
        confirming.forEach(receivedJson::add);
        root.add("received_ids", receivedJson);

        try {
            HttpResponse<String> response = plugin.post(plugin.internalBase + "/admin/sync", root.toString(), plugin.requestTimeout);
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
                    plugin.syncedBanNames.retainAll(nextBans);
                    plugin.syncedBanNames.addAll(nextBans);
                }
                if (resObj.has("player_prefixes") && resObj.get("player_prefixes").isJsonArray()) {
                    Map<String, PlayerPrefixInfo> nextPrefixes = new HashMap<>();
                    for (com.google.gson.JsonElement el : resObj.getAsJsonArray("player_prefixes")) {
                        if (!el.isJsonObject()) continue;
                        com.google.gson.JsonObject obj = el.getAsJsonObject();
                        String u = obj.has("username") ? obj.get("username").getAsString().toLowerCase(Locale.ROOT) : "";
                        String pfx = obj.has("prefix") ? obj.get("prefix").getAsString() : "";
                        String clr = obj.has("color") ? obj.get("color").getAsString() : "#38bdf8";
                        String clrTo = obj.has("color_to") && !obj.get("color_to").isJsonNull() ? obj.get("color_to").getAsString() : null;
                        String anim = obj.has("animation") ? obj.get("animation").getAsString() : "none";
                        int prio = obj.has("priority") ? obj.get("priority").getAsInt() : 100;
                        if (!u.isEmpty() && !pfx.isEmpty()) {
                            nextPrefixes.put(u, new PlayerPrefixInfo(pfx, clr, clrTo, anim, prio));
                        }
                    }
                    plugin.playerPrefixes.keySet().retainAll(nextPrefixes.keySet());
                    plugin.playerPrefixes.putAll(nextPrefixes);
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
                    plugin.getServer().getScheduler().runTask(plugin, () -> plugin.staffMode.applySyncedStaffCharacters(nextStaff));
                }
                if (resObj.has("pending_commands") || resObj.has("pending_moderations")) {
                    com.google.gson.JsonArray commandsArr = resObj.has("pending_commands") ? resObj.getAsJsonArray("pending_commands") : new com.google.gson.JsonArray();
                    com.google.gson.JsonArray moderationsArr = resObj.has("pending_moderations") ? resObj.getAsJsonArray("pending_moderations") : new com.google.gson.JsonArray();

                    commandsArr.asList().removeIf(el -> !receivedAdminActions.add(el.getAsJsonObject().get("request_id").getAsString()));
                    moderationsArr.asList().removeIf(el -> !receivedAdminActions.add(el.getAsJsonObject().get("id").getAsString()));
                    // Confirmed by this accepted request: the panel no longer repeats them.
                    receivedAdminActions.removeAll(confirming);

                    if (commandsArr.size() > 0 || moderationsArr.size() > 0) {
                        plugin.getServer().getScheduler().runTask(plugin, () -> {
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
        plugin.trustedConsoleDispatch = true;
        try {
            success = plugin.getServer().dispatchCommand(plugin.getServer().getConsoleSender(), commandLine);
        } catch (Exception e) {
            output.add("Error executing command: " + e);
            completedCommandsQueue.offer(new CommandResult(requestId, output, false));
            return;
        } finally {
            plugin.trustedConsoleDispatch = false;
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
                Player p = plugin.getServer().getPlayerExact(cleanName);
                if (p != null && p.isOnline()) {
                    boolean en = Languages.isEnglish(plugin.languages.getPlayerLang(p));
                    String fallback = en ? "Kicked by administrator" : "Кикнут администратором";
                    p.kick(Component.text((en ? "§cKicked by Administrator:\n§f" : "§cКикнут администратором:\n§f") + (reason.isBlank() ? fallback : reason)));
                }
            }
            case "ban" -> {
                Date expires = (durationSeconds != null && durationSeconds > 0)
                    ? new Date(System.currentTimeMillis() + durationSeconds * 1000L)
                    : null;
                try {
                    plugin.getServer().getBanList(org.bukkit.BanList.Type.NAME).addBan(cleanName, reason, expires, "WebAdmin");
                } catch (Throwable t) {
                    plugin.trustedConsoleDispatch = true;
                    try {
                        plugin.getServer().dispatchCommand(plugin.getServer().getConsoleSender(), "ban " + cleanName + " " + reason);
                    } finally {
                        plugin.trustedConsoleDispatch = false;
                    }
                }
                Player p = plugin.getServer().getPlayerExact(cleanName);
                if (p != null && p.isOnline()) {
                    boolean en = Languages.isEnglish(plugin.languages.getPlayerLang(p));
                    String expStr = en
                        ? (expires != null ? " until " + expires : " permanently")
                        : (expires != null ? " до " + expires : " навсегда");
                    String fallback = en ? "Banned by administrator" : "Забанен администратором";
                    p.kick(Component.text((en ? "§cYou are banned" : "§cВы заблокированы") + expStr + "!\n§f" + (en ? "Reason: " : "Причина: ") + (reason.isBlank() ? fallback : reason)));
                }
            }
            case "unban" -> {
                try {
                    plugin.getServer().getBanList(org.bukkit.BanList.Type.NAME).pardon(cleanName);
                } catch (Throwable t) {
                    plugin.trustedConsoleDispatch = true;
                    try {
                        plugin.getServer().dispatchCommand(plugin.getServer().getConsoleSender(), "pardon " + cleanName);
                    } finally {
                        plugin.trustedConsoleDispatch = false;
                    }
                }
            }
            case "mute" -> {
                long expiresAt = (durationSeconds != null && durationSeconds > 0)
                    ? System.currentTimeMillis() + durationSeconds * 1000L
                    : 0L;
                activeMutes.put(lowerName, new MuteInfo(cleanName, reason, expiresAt));
                Player p = plugin.getServer().getPlayerExact(cleanName);
                if (p != null && p.isOnline()) {
                    boolean en = Languages.isEnglish(plugin.languages.getPlayerLang(p));
                    String durStr = en
                        ? (expiresAt > 0 ? (" for " + durationSeconds + "s") : " permanently")
                        : (expiresAt > 0 ? (" на " + durationSeconds + "с") : " навсегда");
                    p.sendMessage(Component.text((en ? "§c[Muted] You have been muted" : "§c[Мут] Вам выдан мут") + durStr + ". " + (en ? "Reason: §f" : "Причина: §f") + reason));
                }
            }
            case "unmute" -> {
                activeMutes.remove(lowerName);
                Player p = plugin.getServer().getPlayerExact(cleanName);
                if (p != null && p.isOnline()) {
                    p.sendMessage(Component.text(plugin.languages.tr(p,
                        "§a[Мут снят] Вы снова можете писать в чат.",
                        "§a[Unmuted] You have been unmuted.")));
                }
            }
        }
    }
}
