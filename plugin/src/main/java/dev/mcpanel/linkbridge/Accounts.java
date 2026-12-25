package dev.mcpanel.linkbridge;

import fr.xephi.authme.api.v3.AuthMeApi;
import fr.xephi.authme.events.LoginEvent;
import fr.xephi.authme.events.RegisterEvent;
import java.net.http.HttpResponse;
import java.util.Locale;
import java.util.Map;
import java.util.UUID;
import java.util.concurrent.ConcurrentHashMap;
import net.kyori.adventure.text.Component;
import org.bukkit.entity.Player;
import org.bukkit.event.EventHandler;
import org.bukkit.event.EventPriority;
import org.bukkit.event.Listener;
import org.bukkit.event.player.AsyncPlayerPreLoginEvent;
import org.bukkit.event.player.PlayerJoinEvent;

/** Joining the server, sign-in state and linking a web account. */
final class Accounts implements Listener {

    private final LinkBridgePlugin plugin;

    /** Player UUID to the epoch millisecond of their last /website attempt. */
    private final Map<UUID, Long> lastAttempt = new ConcurrentHashMap<>();

    Accounts(LinkBridgePlugin plugin) {
        this.plugin = plugin;
    }


    void pollAuthPasswordResets() {
        if (!plugin.isEnabled() || plugin.authResetsPendingUrl.isBlank() || plugin.authResetsAckUrl.isBlank()
                || plugin.serviceToken.isBlank() || plugin.serviceToken.contains("${")) {
            return;
        }
        HttpResponse<String> response = plugin.get(plugin.authResetsPendingUrl, plugin.requestTimeout);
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
            plugin.getServer().getScheduler().runTask(plugin, () -> {
                boolean ok = false;
                String err = null;
                try {
                    AuthMeApi authMe = AuthMeApi.getInstance();
                    Player online = null;
                    if (!uuidStr.isBlank()) {
                        try {
                            online = plugin.getServer().getPlayer(UUID.fromString(uuidStr));
                        } catch (IllegalArgumentException ignored) {
                            online = null;
                        }
                    }
                    if (online == null) {
                        online = plugin.getServer().getPlayerExact(username);
                    }
                    if (online != null && online.isOnline()) {
                        String targetName = online.getName();
                        if (authMe.isRegistered(targetName)) {
                            authMe.forceUnregister(online);
                        }
                        boolean en = plugin.languages.isEnglish(online);
                        online.kick(Component.text(en
                            ? "Your Minecraft password was reset from the website. Rejoin and set a new password with /register."
                            : "Пароль вашего аккаунта сброшен через сайт. Перезайдите и задайте новый пароль командой /register."));
                    } else if (authMe.isRegistered(username)) {
                        authMe.forceUnregister(username);
                    }
                    ok = true;
                } catch (Exception ex) {
                    err = ex.getMessage() == null ? ex.getClass().getSimpleName() : ex.getMessage();
                    plugin.getLogger().warning("Failed to reset AuthMe password for " + username + ": " + err);
                }
                final boolean finalOk = ok;
                final String finalErr = err;
                plugin.getServer().getScheduler().runTaskAsynchronously(plugin,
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
        plugin.post(plugin.authResetsAckUrl, body.toString(), plugin.requestTimeout);
    }

    @EventHandler(priority = EventPriority.HIGHEST)
    public void onPreLoginBanCheck(AsyncPlayerPreLoginEvent event) {
        String name = event.getName();
        if (name != null && plugin.syncedBanNames.contains(name.toLowerCase(Locale.ROOT))) {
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
        if (plugin.staffMode.handleStaffJoin(player, event)) {
            return;
        }
        // Hide currently vanished staff from regular joining players.
        for (UUID staffId : plugin.vanishedStaff) {
            Player staffPlayer = plugin.getServer().getPlayer(staffId);
            if (staffPlayer != null && staffPlayer.isOnline() && !staffId.equals(player.getUniqueId())) {
                player.hidePlayer(plugin, staffPlayer);
            }
        }
        setupAnticheatPermissions(player);
        plugin.webMap.updateBlueMapPlayerVisibility(player, plugin.isAuthenticated(player));
        if (plugin.playerLangKey != null) {
            String savedLang = player.getPersistentDataContainer().get(plugin.playerLangKey, org.bukkit.persistence.PersistentDataType.STRING);
            if ("en".equalsIgnoreCase(savedLang)) {
                plugin.playerLanguage.put(player.getUniqueId(), "en");
            } else {
                plugin.playerLanguage.put(player.getUniqueId(), "ru");
            }
        }
        plugin.holograms.refreshLocalizedHologramsForPlayer(player);
        if (plugin.scoreboardOffKey != null && player.getPersistentDataContainer().has(plugin.scoreboardOffKey, org.bukkit.persistence.PersistentDataType.BYTE)) {
            plugin.scoreboardDisabled.add(player.getUniqueId());
        } else {
            plugin.scoreboardDisabled.remove(player.getUniqueId());
            if (plugin.isAuthenticated(player)) {
                plugin.hud.refreshBalanceForPlayerAsync(player.getUniqueId());
            }
        }
        plugin.languages.syncPlayerLocaleFromPanel(player);
        plugin.raids.refreshRaidBossBarsForPlayerNextTick(player);
    }

    /**
     * AuthMe fires these the moment a player is authenticated, which is the first
     * point at which a nudge is both useful and visible: before that the player is
     * still behind the pre-join dialog, and after it they are already in the world.
     */
    @EventHandler(priority = EventPriority.MONITOR)
    public void onLogin(LoginEvent event) {
        if (plugin.staffMode.isStaffCharacter(event.getPlayer())) {
            plugin.staffMode.applyStaffState(event.getPlayer(), plugin.staffRanks.getOrDefault(event.getPlayer().getUniqueId(), "moderator"));
            return;
        }
        setupAnticheatPermissions(event.getPlayer());
        plugin.webMap.updateBlueMapPlayerVisibility(event.getPlayer(), true);
        countLogin(event.getPlayer());
        plugin.languages.syncPlayerLocaleFromPanel(event.getPlayer());
        plugin.raids.refreshRaidBossBarsForPlayerNextTick(event.getPlayer());
        announce(event.getPlayer());
        plugin.mailbox.checkPendingMail(event.getPlayer());
        plugin.helpMenu.sendHelpWelcomeTip(event.getPlayer());
        if (!plugin.scoreboardDisabled.contains(event.getPlayer().getUniqueId())) {
            plugin.hud.refreshBalanceForPlayerAsync(event.getPlayer().getUniqueId());
        }
    }

    @EventHandler(priority = EventPriority.MONITOR)
    public void onRegister(RegisterEvent event) {
        if (plugin.staffMode.isStaffCharacter(event.getPlayer())) {
            plugin.staffMode.applyStaffState(event.getPlayer(), plugin.staffRanks.getOrDefault(event.getPlayer().getUniqueId(), "moderator"));
            return;
        }
        setupAnticheatPermissions(event.getPlayer());
        plugin.webMap.updateBlueMapPlayerVisibility(event.getPlayer(), true);
        countLogin(event.getPlayer());
        plugin.languages.syncPlayerLocaleFromPanel(event.getPlayer());
        announce(event.getPlayer());
        plugin.mailbox.checkPendingMail(event.getPlayer());
        plugin.helpMenu.sendHelpWelcomeTip(event.getPlayer());
        if (!plugin.scoreboardDisabled.contains(event.getPlayer().getUniqueId())) {
            plugin.hud.refreshBalanceForPlayerAsync(event.getPlayer().getUniqueId());
        }
    }

    static long parseBalanceCoins(String body) {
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
            player.addAttachment(plugin, "grim.exempt", true);
            player.addAttachment(plugin, "grim.nosetback", true);
            plugin.getLogger().info("[Anticheat] Exempted Bedrock player " + player.getName() + " from simulation checks.");
        }
        if (player.isOp()) {
            player.addAttachment(plugin, "grim.alerts", true);
        }
    }

    /**
     * One authenticated session. Registering counts too: the player is now in the
     * world under the identity the panel will be told about.
     */
    private void countLogin(Player player) {
        if (player != null && plugin.isAuthenticated(player) && !plugin.staffMode.isStaffCharacter(player)) {
            Statistics.addCapped(plugin.statistics.countersFor(player).logins, 1);
            plugin.economy.economyLogin(player);
        }
    }

    private void announce(Player player) {
        if (!plugin.isEnabled() || player == null || !player.isOnline()) {
            return;
        }
        // With no site to send them to, saying nothing beats sending them nowhere.
        if (plugin.panelUrl.isBlank() || plugin.panelUrl.contains("${")) {
            return;
        }
        if (plugin.serviceToken.isBlank() || plugin.serviceToken.contains("${")) {
            return;
        }

        String uuid = player.getUniqueId().toString();
        plugin.getServer().getScheduler().runTaskAsynchronously(plugin, () -> {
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
                    plugin.getLogger().warning("The panel refused the link status check (" + status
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
                plugin.getServer().getScheduler().runTask(plugin, () -> notice(player));
            } catch (Exception ignored) {
                // The plugin is shutting down.
            }
        });
    }

    private void notice(Player player) {
        if (!plugin.isEnabled() || !player.isOnline()) {
            return;
        }
        // The client turns a bare http(s) URL in chat into a link, so this needs no
        // click-event machinery and no dependency beyond the game itself.
        player.sendMessage(plugin.languages.tr(
            player,
            "§b[Oasis] §7Этот Minecraft-аккаунт ещё не привязан к сайту.",
            LinkBridgePlugin.PREFIX + "This Minecraft account is not linked to a website account yet."
        ));
        player.sendMessage(plugin.languages.tr(
            player,
            "§b[Oasis] §7Получите код на §f" + plugin.panelUrl + "§7 и введите §f/website link <код>§7.",
            LinkBridgePlugin.PREFIX + "Get a code at " + plugin.panelUrl + ", then type /website link <code> here."
        ));
    }

    /**
     * Allows one attempt per player per cooldown window. Every player reaches the
     * panel from the same source address (this container), so the panel's per-IP
     * claim budget is shared by the whole server — an unmetered /website would let a
     * single player spend all of it.
     */
    boolean allowAttempt(UUID uuid) {
        if (plugin.cooldownMillis <= 0) {
            return true;
        }
        long now = System.currentTimeMillis();
        lastAttempt.entrySet().removeIf(entry -> now - entry.getValue() >= plugin.cooldownMillis);
        return lastAttempt.putIfAbsent(uuid, now) == null;
    }

    /**
     * {@code 200} when the UUID is linked, {@code 404} when it is not; the panel
     * answers both endpoints with a bare status code, so this never parses JSON.
     * Returns {@code -1} when the panel could not be reached at all.
     */
    private int status(String uuid) {
        HttpResponse<String> response = plugin.post(plugin.statusUrl, "{\"uuid\":\"" + LinkBridgePlugin.jsonEscape(uuid) + "\"}", plugin.requestTimeout);
        return response == null ? -1 : response.statusCode();
    }

    int claim(String code, String uuid, String username) {
        String body = "{\"code\":\"" + LinkBridgePlugin.jsonEscape(code) + "\""
            + ",\"uuid\":\"" + LinkBridgePlugin.jsonEscape(uuid) + "\""
            + ",\"username\":\"" + LinkBridgePlugin.jsonEscape(username) + "\"}";
        HttpResponse<String> response = plugin.post(plugin.claimUrl, body, plugin.requestTimeout);
        return response == null ? -1 : response.statusCode();
    }

    void respond(Player player, int status) {
        if (!plugin.isEnabled()) {
            return;
        }
        boolean en = plugin.languages.isEnglish(player);
        String message = switch (status) {
            case 200 -> en
                ? LinkBridgePlugin.PREFIX + "Linked! This Minecraft account now belongs to your panel account."
                : "§a[Привязка] Готово! Этот Minecraft-аккаунт теперь привязан к вашему профилю на сайте.";
            case 400 -> en
                ? LinkBridgePlugin.PREFIX + "The panel rejected that request."
                : "§c[Привязка] Сайт отклонил этот запрос.";
            case 401 -> en
                ? LinkBridgePlugin.PREFIX + "The panel refused this server's credentials. Tell an administrator."
                : "§c[Привязка] Сайт не принял токен сервера. Сообщите администратору.";
            case 404 -> en
                ? LinkBridgePlugin.PREFIX + "That code is unknown, already used, or expired. Codes are valid for 5 minutes."
                : "§c[Привязка] Код не найден, уже использован или истёк (коды действуют 5 минут).";
            case 409 -> en
                ? LinkBridgePlugin.PREFIX + "This Minecraft account is already linked to a panel account."
                : "§e[Привязка] Этот Minecraft-аккаунт уже привязан к профилю на сайте.";
            case 422 -> en
                ? LinkBridgePlugin.PREFIX + "That website account already has the maximum number of linked Minecraft accounts. Unlink one on the website, then retry."
                : "§c[Привязка] К этому аккаунту на сайте уже привязано максимальное число персонажей Minecraft. Отвяжите одного на сайте и повторите.";
            case 503 -> en
                ? LinkBridgePlugin.PREFIX + "Linking is switched off on this server. Tell an administrator."
                : "§c[Привязка] Привязка аккаунтов на сервере отключена. Сообщите администратору.";
            case -1 -> en
                ? LinkBridgePlugin.PREFIX + "Could not reach the panel. Try again in a moment."
                : "§c[Привязка] Нет связи с сайтом. Попробуйте через пару секунд.";
            default -> en
                ? LinkBridgePlugin.PREFIX + "Unexpected answer from the panel (" + status + ")."
                : "§c[Привязка] Неожиданный ответ сайта (" + status + ").";
        };
        player.sendMessage(message);
        if (status == 200) {
            plugin.languages.syncPlayerLocaleFromPanel(player);
        }
    }

    void respondEmail(Player player, int status, String hint) {
        boolean en = plugin.languages.isEnglish(player);
        // The server already masks the address. Never echo an unexpected body
        // into chat, and never log the address or broadcast it to other players.
        if (status == 200 && hint.matches("[A-Za-z0-9]?\\*{3}@[A-Za-z0-9.-]+")) {
            player.sendMessage(en
                ? LinkBridgePlugin.PREFIX + "Your linked website email: " + hint
                : "§b[Привязка] §7Привязанная почта на сайте: §f" + hint);
            return;
        }
        String message = switch (status) {
            case 404 -> en
                ? LinkBridgePlugin.PREFIX + "This Minecraft account is not linked to a website account yet."
                : "§e[Привязка] Этот Minecraft-аккаунт ещё не привязан к сайту.";
            case 401, 503 -> en
                ? LinkBridgePlugin.PREFIX + "Website commands are unavailable. Tell an administrator."
                : "§c[Привязка] Веб-команды временно недоступны. Сообщите администратору.";
            case -1 -> en
                ? LinkBridgePlugin.PREFIX + "Could not reach the website. Try again in a moment."
                : "§c[Привязка] Нет связи с сайтом. Попробуйте чуть позже.";
            default -> en
                ? LinkBridgePlugin.PREFIX + "Could not look up your linked website email. Try again later."
                : "§c[Привязка] Не удалось проверить привязанную почту. Попробуйте позже.";
        };
        player.sendMessage(message);
    }
}
