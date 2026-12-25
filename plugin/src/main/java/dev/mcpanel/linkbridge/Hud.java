package dev.mcpanel.linkbridge;

import java.net.http.HttpResponse;
import java.util.ArrayList;
import java.util.List;
import java.util.Locale;
import java.util.Map;
import java.util.UUID;
import net.kyori.adventure.text.Component;
import org.bukkit.Sound;
import org.bukkit.Material;
import org.bukkit.entity.Player;

/** Scoreboard, tab list, action bar and name tags. */
final class Hud {

    private final LinkBridgePlugin plugin;

    private long tabTick = 0;

    private long scoreboardTick = 0;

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

    private static final String[] SCOREBOARD_ENTRIES = {
        "§0§r", "§1§r", "§2§r", "§3§r", "§4§r", "§5§r", "§6§r", "§7§r", "§8§r", "§9§r", "§a§r", "§b§r"
    };

    Hud(LinkBridgePlugin plugin) {
        this.plugin = plugin;
    }


    private boolean isActionBarDisabled(Player player) {
        if (player == null) return false;
        UUID uuid = player.getUniqueId();
        if (plugin.actionBarDisabled.contains(uuid)) return true;
        if (plugin.actionBarOffKey != null && player.getPersistentDataContainer().has(plugin.actionBarOffKey, org.bukkit.persistence.PersistentDataType.BYTE)) {
            plugin.actionBarDisabled.add(uuid);
            return true;
        }
        return false;
    }

    void sendHudActionBar(Player player, int priority, long durationMs, String message) {
        if (player == null || !player.isOnline() || message == null || message.isEmpty()) return;
        if (priority < LinkBridgePlugin.AB_PRIO_CRITICAL && isActionBarDisabled(player)) return;
        UUID uuid = player.getUniqueId();
        long now = System.currentTimeMillis();
        ActionBarEntry current = plugin.activeActionBars.get(uuid);
        if (current != null && now < current.expiresAtMs() && priority < current.priority()) {
            return;
        }
        plugin.activeActionBars.put(uuid, new ActionBarEntry(priority, now + Math.max(500L, durationMs), message));
        player.sendActionBar(Component.text(message));
    }

    /** Longest text that still fits above the hotbar on a usual screen. */
    static final int NOTICE_LENGTH = 80;
    private static final java.util.regex.Pattern NOTICE_TAG = java.util.regex.Pattern.compile("^((?:§.)*)\\[[^\\]]+\\]\\s*");
    private final Map<UUID, ActionBarEntry> chatNotices = new java.util.concurrent.ConcurrentHashMap<>();

    /** The text without its [Tag]: above the hotbar every letter counts. */
    static String noticeText(String message) {
        return NOTICE_TAG.matcher(message).replaceFirst("$1");
    }

    static boolean fitsAboveHotbar(String text) {
        return text.indexOf('\n') < 0 && text.replaceAll("§.", "").length() <= NOTICE_LENGTH;
    }

    /**
     * A short answer to what the player just did: a refusal, "wait", "teleporting". It is shown
     * above the hotbar, so the chat stays free for people. With a menu open that line is hidden
     * behind it, and a long text does not fit there; both go to the chat.
     */
    void notice(Player player, String message) {
        if (player == null || message == null || message.isBlank()) return;
        if (!plugin.getServer().isPrimaryThread()) {
            if (plugin.isEnabled()) plugin.getServer().getScheduler().runTask(plugin, () -> notice(player, message));
            return;
        }
        if (!player.isOnline()) return;
        UUID uuid = player.getUniqueId();
        long now = System.currentTimeMillis();
        String text = noticeText(message);
        var open = player.getOpenInventory().getType();
        boolean menuOpen = open != org.bukkit.event.inventory.InventoryType.CRAFTING && open != org.bukkit.event.inventory.InventoryType.CREATIVE;
        if (menuOpen || !fitsAboveHotbar(text)) {
            var last = chatNotices.get(uuid);
            if (last != null && now < last.expiresAtMs() && last.message().equals(message)) return;
            chatNotices.put(uuid, new ActionBarEntry(0, now + 3000L, message));
            player.sendMessage(message);
            return;
        }
        long shownMs = Math.clamp(2000L + 45L * text.length(), 2500L, 5000L);
        var entry = new ActionBarEntry(LinkBridgePlugin.AB_PRIO_CRITICAL, now + shownMs, text);
        plugin.activeActionBars.put(uuid, entry);
        player.sendActionBar(Component.text(text));
        // The game fades the line after two seconds; a longer text needs more time to read.
        new org.bukkit.scheduler.BukkitRunnable() {
            @Override
            public void run() {
                if (!player.isOnline() || plugin.activeActionBars.get(uuid) != entry || System.currentTimeMillis() + 1000L > entry.expiresAtMs()) {
                    cancel();
                    return;
                }
                player.sendActionBar(Component.text(text));
            }
        }.runTaskTimer(plugin, 20L, 20L);
    }

    void forgetNotices(UUID uuid) {
        chatNotices.remove(uuid);
    }

    void actionBarCommand(Player player, String[] args) {
        UUID uuid = player.getUniqueId();
        boolean currentlyDisabled = isActionBarDisabled(player);
        boolean enable;
        if (args.length == 0) {
            enable = currentlyDisabled;
        } else if (args[0].equalsIgnoreCase("on") || args[0].equalsIgnoreCase("show") || args[0].equalsIgnoreCase("вкл")) {
            enable = true;
        } else if (args[0].equalsIgnoreCase("off") || args[0].equalsIgnoreCase("hide") || args[0].equalsIgnoreCase("выкл")) {
            enable = false;
        } else {
            player.sendMessage(plugin.languages.tr(player,
                "§b[ActionBar] §7Использование: §f/actionbar [on|off] §7(или §f/ab§7)",
                "§b[ActionBar] §7Usage: §f/actionbar [on|off] §7(or §f/ab§7)"));
            return;
        }

        if (enable) {
            plugin.actionBarDisabled.remove(uuid);
            if (plugin.actionBarOffKey != null) {
                player.getPersistentDataContainer().remove(plugin.actionBarOffKey);
            }
            sendHudActionBar(player, LinkBridgePlugin.AB_PRIO_ZONE, 2500L, plugin.languages.tr(player,
                "§a✔ Подсказки Action Bar включены",
                "§a✔ Action Bar hints enabled"));
            player.playSound(player.getLocation(), Sound.BLOCK_NOTE_BLOCK_CHIME, 0.8f, 1.4f);
        } else {
            plugin.actionBarDisabled.add(uuid);
            if (plugin.actionBarOffKey != null) {
                player.getPersistentDataContainer().set(plugin.actionBarOffKey, org.bukkit.persistence.PersistentDataType.BYTE, (byte) 1);
            }
            player.sendMessage(plugin.languages.tr(player,
                "§b[ActionBar] §eПодсказки скрыты (ответы на действия, PvP и таймер телепорта останутся). §7Вернуть: §f/ab",
                "§b[ActionBar] §eHints hidden (answers to your actions, PvP and teleport timers remain). §7Restore: §f/ab"));
            player.playSound(player.getLocation(), Sound.BLOCK_NOTE_BLOCK_BASS, 0.8f, 1.0f);
        }
    }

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

    void updateTabList() {
        if (!plugin.isEnabled()) return;
        var players = plugin.getServer().getOnlinePlayers();
        if (players.isEmpty()) return;

        tabTick++;
        net.kyori.adventure.text.minimessage.MiniMessage mm = net.kyori.adventure.text.minimessage.MiniMessage.miniMessage();
        int online = players.size();
        int visibleOnline = plugin.staffMode.visibleOnline();
        int hiddenOnline = Math.max(0, online - visibleOnline);
        int max = plugin.getServer().getMaxPlayers();

        // 1. Shifting animated title gradient
        int colorIdx1 = (int) (tabTick % AERO_PALETTE.length);
        int colorIdx2 = (int) ((tabTick + 4) % AERO_PALETTE.length);
        String titleColor1 = AERO_PALETTE[colorIdx1];
        String titleColor2 = AERO_PALETTE[colorIdx2];

        // 2. Animated twinkling star sparks
        String sparkL = SPARKLES[(int) (tabTick % SPARKLES.length)];
        String sparkR = SPARKLES[(int) ((tabTick + 4) % SPARKLES.length)];

        // 3. Rotating MOTD slogan
        int motdIdx = (int) ((tabTick / 5) % AERO_MOTDS.length);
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

        String site = (plugin.panelUrl == null || plugin.panelUrl.isBlank() || plugin.panelUrl.contains("${"))
                ? "https://localhost"
                : plugin.panelUrl.replaceAll("/+$", "");

        // 7. Shimmering website link
        int siteColorIdx = (int) ((tabTick + 2) % AERO_PALETTE.length);
        String siteColor = AERO_PALETTE[siteColorIdx];

        for (Player p : players) {
            boolean en = plugin.languages.isEnglish(p);
            String motd = en ? motdEn : motdRu;
            boolean viewerIsStaff = plugin.staffMode.isStaffCharacter(p);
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
            String questHud = plugin.questLog.formatActiveQuestHud(p, en, 24);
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

            p.playerListName(mm.deserialize(tabName(p)));
        }
    }

    private String tabName(Player p) {
        boolean en = plugin.languages.isEnglish(p);
        int ping = p.getPing();
        String pingColor = ping < 60 ? "#4ade80" : (ping < 130 ? "#facc15" : "#f87171");
        // Animated asynchronous twinkling star next to each player's nickname + custom visual prefix
        String playerStar = SPARKLES[(int) ((tabTick + Math.abs(p.getName().hashCode())) % SPARKLES.length)];
        PlayerPrefixInfo pfx = plugin.playerPrefixes.get(p.getName().toLowerCase(Locale.ROOT));
        String prefixTag = "";
        if (plugin.staffMode.isStaffCharacter(p)) {
            boolean isAdm = "admin".equalsIgnoreCase(plugin.staffRanks.get(p.getUniqueId()));
            String rankTag = isAdm
                ? "<color:#ef4444><bold>[Admin]</bold></color> "
                : "<color:#38bdf8><bold>[Moder]</bold></color> ";
            String hiddenTag = plugin.vanishedStaff.contains(p.getUniqueId())
                ? "<color:#94a3b8>[Скрыт]</color> "
                : "";
            prefixTag = rankTag + hiddenTag;
        } else if (pfx != null && pfx.prefix() != null && !pfx.prefix().isBlank()) {
            prefixTag = pfx.tag(System.currentTimeMillis()) + " ";
        }
        return "<color:#38bdf8>" + playerStar + "</color> " + prefixTag + "<color:#f8fafc>" + p.getName() + "</color> <color:#475569>[</color><color:" + pingColor + ">" + ping + (en ? "ms" : "мс") + "</color><color:#475569>]</color>";
    }

    /** Moving prefixes need more than the usual once a second; only their owners are redrawn. */
    void animatePrefixes() {
        if (!plugin.isEnabled() || plugin.playerPrefixes.values().stream().noneMatch(PlayerPrefixInfo::animated)) return;
        List<Player> animated = new ArrayList<>();
        for (Player p : plugin.getServer().getOnlinePlayers()) {
            PlayerPrefixInfo pfx = plugin.playerPrefixes.get(p.getName().toLowerCase(Locale.ROOT));
            if (pfx != null && pfx.animated()) animated.add(p);
        }
        if (animated.isEmpty()) return;
        net.kyori.adventure.text.minimessage.MiniMessage mm = net.kyori.adventure.text.minimessage.MiniMessage.miniMessage();
        for (Player p : animated) {
            if (plugin.isAuthenticated(p)) p.playerListName(mm.deserialize(tabName(p)));
        }
        var mgr = plugin.getServer().getScoreboardManager();
        if (mgr != null) syncNametagPrefixes(mgr.getMainScoreboard(), animated, mm);
        for (org.bukkit.scoreboard.Scoreboard board : plugin.playerScoreboards.values()) {
            syncNametagPrefixes(board, animated, mm);
        }
    }

    void scoreboardCommand(Player player, String[] args) {
        UUID uuid = player.getUniqueId();
        boolean enable;
        if (args.length == 0) {
            enable = plugin.scoreboardDisabled.contains(uuid);
        } else if (args.length == 1 && args[0].equalsIgnoreCase("on")) {
            enable = true;
        } else if (args.length == 1 && args[0].equalsIgnoreCase("off")) {
            enable = false;
        } else {
            player.sendMessage(plugin.languages.tr(player,
                "§b[HUD] §7Использование: §f/scoreboard [on|off] §7(или §f/sb§7)",
                "§b[HUD] §7Usage: §f/scoreboard [on|off] §7(or §f/sb§7)"));
            return;
        }

        if (enable) {
            plugin.scoreboardDisabled.remove(uuid);
            if (plugin.scoreboardOffKey != null) {
                player.getPersistentDataContainer().remove(plugin.scoreboardOffKey);
            }
            refreshBalanceForPlayerAsync(uuid);
            updatePlayerAeroScoreboard(player, net.kyori.adventure.text.minimessage.MiniMessage.miniMessage());
            player.sendMessage(plugin.languages.tr(player,
                "§b[HUD] §aБоковая панель (Scoreboard) включена.",
                "§b[HUD] §aHUD Scoreboard enabled."));
            player.playSound(player.getLocation(), Sound.BLOCK_NOTE_BLOCK_CHIME, 0.8f, 1.4f);
        } else {
            plugin.scoreboardDisabled.add(uuid);
            if (plugin.scoreboardOffKey != null) {
                player.getPersistentDataContainer().set(plugin.scoreboardOffKey, org.bukkit.persistence.PersistentDataType.BYTE, (byte) 1);
            }
            plugin.playerScoreboards.remove(uuid);
            var mgr = plugin.getServer().getScoreboardManager();
            if (mgr != null) {
                player.setScoreboard(mgr.getMainScoreboard());
            }
            player.sendMessage(plugin.languages.tr(player,
                "§b[HUD] §eБоковая панель (Scoreboard) скрыта. §7Вернуть: §f/sb",
                "§b[HUD] §eHUD Scoreboard hidden. §7Restore: §f/sb"));
            player.playSound(player.getLocation(), Sound.BLOCK_NOTE_BLOCK_BASS, 0.8f, 1.0f);
        }
    }

    void refreshBalanceForPlayerAsync(UUID uuid) {
        if (uuid == null || !plugin.isEnabled() || plugin.balanceUrl.isBlank()) return;
        plugin.getServer().getScheduler().runTaskAsynchronously(plugin, () -> {
            HttpResponse<String> response = plugin.post(plugin.balanceUrl, "{\"uuid\":\"" + uuid + "\"}", plugin.requestTimeout);
            if (response != null && response.statusCode() == 200) {
                try {
                    long coins = Long.parseLong(response.body().trim());
                    if (coins >= 0) {
                        plugin.cachedBalances.put(uuid, coins);
                    }
                } catch (NumberFormatException ignored) {}
            }
        });
    }

    void refreshPlayerBalanceNow(UUID uuid) {
        if (!plugin.isEnabled() || plugin.balanceUrl.isBlank() || uuid == null) return;
        plugin.getServer().getScheduler().runTaskAsynchronously(plugin, () -> {
            HttpResponse<String> response = plugin.post(plugin.balanceUrl, "{\"uuid\":\"" + uuid + "\"}", plugin.requestTimeout);
            if (response != null && response.statusCode() == 200) {
                try {
                    long coins = Long.parseLong(response.body().trim());
                    if (coins >= 0) {
                        plugin.cachedBalances.put(uuid, coins);
                    }
                } catch (NumberFormatException ignored) {}
            }
        });
    }

    void refreshScoreboardBalances() {
        if (!plugin.isEnabled() || plugin.balanceUrl.isBlank()) return;
        List<UUID> targets = new ArrayList<>();
        for (Player p : plugin.getServer().getOnlinePlayers()) {
            UUID uuid = p.getUniqueId();
            if (plugin.isAuthenticated(p) && !plugin.scoreboardDisabled.contains(uuid)) {
                targets.add(uuid);
            }
        }
        for (UUID uuid : targets) {
            if (!plugin.isEnabled()) return;
            HttpResponse<String> response = plugin.post(plugin.balanceUrl, "{\"uuid\":\"" + uuid + "\"}", plugin.requestTimeout);
            if (response != null && response.statusCode() == 200) {
                try {
                    long coins = Long.parseLong(response.body().trim());
                    if (coins >= 0) {
                        plugin.cachedBalances.put(uuid, coins);
                    }
                } catch (NumberFormatException ignored) {}
            }
        }
    }

    void updateAeroScoreboards() {
        if (!plugin.isEnabled()) return;
        scoreboardTick++;
        var players = plugin.getServer().getOnlinePlayers();
        if (players.isEmpty()) {
            plugin.cachedOnlineAuthUuids = List.of();
            return;
        }
        List<String> onlineAuth = new ArrayList<>();
        net.kyori.adventure.text.minimessage.MiniMessage mm = net.kyori.adventure.text.minimessage.MiniMessage.miniMessage();
        var mgr = plugin.getServer().getScoreboardManager();
        if (mgr != null) {
            syncNametagPrefixes(mgr.getMainScoreboard(), players, mm);
        }
        for (Player p : players) {
            UUID uuid = p.getUniqueId();
            if (!plugin.isAuthenticated(p)) {
                if (plugin.playerScoreboards.remove(uuid) != null && mgr != null) {
                    p.setScoreboard(mgr.getMainScoreboard());
                }
                continue;
            }
            onlineAuth.add(uuid.toString());
            if (plugin.scoreboardDisabled.contains(uuid)) {
                if (plugin.playerScoreboards.remove(uuid) != null && mgr != null) {
                    p.setScoreboard(mgr.getMainScoreboard());
                }
                continue;
            }
            updatePlayerAeroScoreboard(p, mm);
            org.bukkit.scoreboard.Scoreboard pBoard = plugin.playerScoreboards.get(uuid);
            if (pBoard != null) {
                syncNametagPrefixes(pBoard, players, mm);
            }
        }
        plugin.cachedOnlineAuthUuids = List.copyOf(onlineAuth);
    }

    private void syncNametagPrefixes(
            org.bukkit.scoreboard.Scoreboard board,
            java.util.Collection<? extends Player> onlinePlayers,
            net.kyori.adventure.text.minimessage.MiniMessage mm) {
        if (board == null) return;
        for (Player target : onlinePlayers) {
            String teamName = "pfx_" + Integer.toHexString(target.getUniqueId().hashCode());
            PlayerPrefixInfo pfx = plugin.playerPrefixes.get(target.getName().toLowerCase(Locale.ROOT));
            org.bukkit.scoreboard.Team team = board.getTeam(teamName);
            // Teams are sent to every player, so a hidden name must not be in one.
            if (pfx == null || pfx.prefix() == null || pfx.prefix().isBlank()
                    || plugin.vanishedStaff.contains(target.getUniqueId())) {
                if (team != null) {
                    team.removeEntry(target.getName());
                    team.prefix(Component.empty());
                }
                continue;
            }
            if (team == null) {
                team = board.registerNewTeam(teamName);
            }
            team.prefix(mm.deserialize(pfx.tag(System.currentTimeMillis()) + " "));
            if (!team.hasEntry(target.getName())) {
                team.addEntry(target.getName());
            }
        }
    }

    void updatePlayerAeroScoreboard(Player player, net.kyori.adventure.text.minimessage.MiniMessage mm) {
        var mgr = plugin.getServer().getScoreboardManager();
        if (mgr == null) return;
        UUID uuid = player.getUniqueId();

        org.bukkit.scoreboard.Scoreboard board = plugin.playerScoreboards.computeIfAbsent(uuid, k -> {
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

        Long bal = plugin.cachedBalances.get(uuid);
        lines.add(bal != null
            ? "<color:#38bdf8>●</color> <color:#fde047><bold>" + ScoreboardRules.formatCoins(bal) + " ⛁</bold></color>"
            : "<color:#38bdf8>●</color> <color:#94a3b8>...</color>");

        String questHud = plugin.questLog.formatActiveQuestHud(player, plugin.languages.isEnglish(player), 14);
        if (questHud != null) {
            lines.add("<color:#fbbf24>★</color> " + questHud);
        }

        long nowMs = System.currentTimeMillis();
        PvpCombatTag tag = plugin.pvpCombatTags.get(uuid);
        long pvpLeft = tag != null ? PvpCombatRules.remainingSecondsCeil(tag.expiresAtMs(), nowMs) : 0L;
        if (pvpLeft > 0) {
            lines.add("<color:#f87171>⚔ PvP:</color> <color:#fca5a5><bold>" + ScoreboardRules.formatCooldown(pvpLeft) + "</bold></color>");
        }

        long tpUntil = plugin.teleportCooldowns.getOrDefault(uuid, 0L);
        long tpLeft = tpUntil > nowMs ? (tpUntil - nowMs + 999L) / 1000L : 0L;
        if (tpLeft > 0) {
            lines.add(plugin.languages.tr(player,
                "<color:#fbbf24>✦ ТП:</color> <color:#fde68a><bold>" + ScoreboardRules.formatCooldown(tpLeft) + "</bold></color>",
                "<color:#fbbf24>✦ TP:</color> <color:#fde68a><bold>" + ScoreboardRules.formatCooldown(tpLeft) + "</bold></color>"));
        }

        int pearlTicks = player.getCooldown(Material.ENDER_PEARL);
        long pearlSec = pearlTicks > 0 ? (pearlTicks + 19L) / 20L : 0L;
        if (pearlSec > 0) {
            lines.add(plugin.languages.tr(player,
                "<color:#c084fc>◎ Пёрл:</color> <color:#e9d5ff><bold>" + ScoreboardRules.formatCooldown(pearlSec) + "</bold></color>",
                "<color:#c084fc>◎ Pearl:</color> <color:#e9d5ff><bold>" + ScoreboardRules.formatCooldown(pearlSec) + "</bold></color>"));
        }

        Long mineExp = plugin.activeMineExpeditions.get(uuid);
        long mineLeft = mineExp != null && mineExp > nowMs ? (mineExp - nowMs + 999L) / 1000L : 0L;
        if (mineLeft > 0) {
            lines.add(plugin.languages.tr(player,
                "<color:#38bdf8>⛏ Шахта:</color> <color:#7dd3fc><bold>" + ExpeditionRules.formatDuration(mineLeft) + "</bold></color>",
                "<color:#38bdf8>⛏ Mine:</color> <color:#7dd3fc><bold>" + ExpeditionRules.formatDuration(mineLeft) + "</bold></color>"));
        }

        PlacedPrivateBlock zone = plugin.privateBlocks.getProtectingBlock(player.getLocation());
        if (zone != null) {
            String ownerShort = ScoreboardRules.truncateOwner(zone.ownerName, 12);
            if (plugin.clans.canAccessZone(uuid, zone)) {
                lines.add("<color:#4ade80>🛡</color> <color:#bbf7d0>" + ownerShort + "</color>");
            } else {
                lines.add("<color:#38bdf8>🛡</color> <color:#bae6fd>" + ownerShort + "</color>");
            }
        } else {
            lines.add(plugin.languages.tr(player, "<color:#94a3b8>○ Дикие</color>", "<color:#94a3b8>○ Wilderness</color>"));
        }

        int online = plugin.staffMode.visibleOnline();
        int ping = player.getPing();
        String pingColor = ping < 60 ? "#4ade80" : (ping < 130 ? "#facc15" : "#f87171");
        lines.add("<color:#4ade80>●</color> <color:#38bdf8>" + online + "</color> <color:#475569>·</color> <color:" + pingColor + ">" + ping + (plugin.languages.isEnglish(player) ? "ms" : "мс") + "</color>");

        lines.add(divider);
        lines.add(plugin.languages.tr(player, "<gradient:#bae6fd:#38bdf8>/sb — скрыть</gradient>", "<gradient:#bae6fd:#38bdf8>/sb — hide HUD</gradient>"));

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
}
