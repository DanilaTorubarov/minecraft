package dev.mcpanel.linkbridge;

import java.net.http.HttpResponse;
import java.nio.charset.StandardCharsets;
import java.util.ArrayList;
import java.util.List;
import java.util.Locale;
import java.util.Map;
import java.util.UUID;
import java.util.concurrent.ConcurrentHashMap;
import org.bukkit.Sound;
import org.bukkit.entity.Player;

/** /report: player and bug reports with replies. */
final class ReportCommands {

    private final LinkBridgePlugin plugin;

    private static final String REPORT_PREFIX = "[Reports] ";
    private static final int REPORT_SUBJECT_MAX = 120;
    private static final int REPORT_BODY_MAX = 4000;
    /** Player UUID to the epoch millisecond of their last /report send. */
    private final Map<UUID, Long> lastReport = new ConcurrentHashMap<>();

    ReportCommands(LinkBridgePlugin plugin) {
        this.plugin = plugin;
    }


    /**
     * One report per player per cooldown window, measured on this side so a
     * mistyped command never reaches the panel at all. The panel runs a second,
     * authoritative 60-second cooldown per Minecraft UUID; this map only keeps
     * rejected spam off the wire and stays independent of the shared three-second
     * /website guard.
     */
    private boolean allowReport(UUID uuid) {
        if (plugin.reportCooldownMillis <= 0) {
            return true;
        }
        long now = System.currentTimeMillis();
        lastReport.entrySet().removeIf(entry -> now - entry.getValue() >= plugin.reportCooldownMillis);
        return lastReport.putIfAbsent(uuid, now) == null;
    }

    void reportCommand(Player player, String[] args) {
        if (plugin.serviceToken.isBlank() || plugin.serviceToken.contains("${")) {
            player.sendMessage(plugin.languages.tr(player,
                "§c[Репорты] Репорты не настроены на этом сервере.",
                REPORT_PREFIX + "Reports are not configured on this server."));
            return;
        }
        if (args.length == 0) {
            player.sendMessage(plugin.languages.tr(player,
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
            player.sendMessage(plugin.languages.tr(player,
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
            player.sendMessage(plugin.languages.tr(player,
                "§e[Репорты] Использование: /report bug <текст>, /report player <ник> <текст>, /report other <текст>",
                REPORT_PREFIX + "Usage: /report bug <text>, /report player <name> <text>, /report other <text>"));
            return;
        }

        String subject = text.length() > REPORT_SUBJECT_MAX ? text.substring(0, REPORT_SUBJECT_MAX) : text;
        String body = text.length() > REPORT_BODY_MAX ? text.substring(0, REPORT_BODY_MAX) : text;
        String uuidText = player.getUniqueId().toString();
        String username = player.getName();

        StringBuilder json = new StringBuilder();
        json.append("{\"uuid\":\"").append(LinkBridgePlugin.jsonEscape(uuidText)).append("\"");
        json.append(",\"username\":\"").append(LinkBridgePlugin.jsonEscape(username)).append("\"");
        json.append(",\"kind\":\"").append(LinkBridgePlugin.jsonEscape(kind)).append("\"");
        json.append(",\"subject\":\"").append(LinkBridgePlugin.jsonEscape(subject)).append("\"");
        json.append(",\"body\":\"").append(LinkBridgePlugin.jsonEscape(body)).append("\"");
        if (!target.isEmpty()) {
            json.append(",\"target_username\":\"").append(LinkBridgePlugin.jsonEscape(target)).append("\"");
        }
        json.append("}");

        if (!allowReport(player.getUniqueId())) {
            player.sendMessage(plugin.languages.tr(player,
                "§e[Репорты] Вы уже отправляли репорт минуту назад. Немного подождите.",
                REPORT_PREFIX + "You already sent a report a moment ago. Wait a bit and try again."));
            return;
        }

        player.sendMessage(plugin.languages.tr(player,
            "§b[Репорты] §7Отправляем обращение...",
            REPORT_PREFIX + "Sending your report..."));
        String payload = json.toString();

        // Network I/O must never run on the server thread.
        plugin.getServer().getScheduler().runTaskAsynchronously(plugin, () -> {
            HttpResponse<String> response = plugin.post(plugin.reportsUrl, payload, plugin.requestTimeout);
            int status = response == null ? -1 : response.statusCode();
            try {
                if (!plugin.isEnabled()) {
                    return;
                }
                plugin.getServer().getScheduler().runTask(plugin, () -> {
                    // The report carries the reporter's identity; never deliver a
                    // receipt after logout or disconnect.
                    if (!player.isOnline() || !plugin.isAuthenticated(player)) return;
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
        if (plugin.reportsMineUrl.isBlank() || plugin.serviceToken.isBlank() || plugin.serviceToken.contains("${")) {
            player.sendMessage(plugin.languages.tr(player,
                "§c[Репорты] Репорты не настроены на этом сервере.",
                REPORT_PREFIX + "Reports are not configured on this server."));
            return;
        }
        String uuidText = player.getUniqueId().toString().toLowerCase(Locale.ROOT);
        String url = plugin.reportsMineUrl + "?uuid=" + java.net.URLEncoder.encode(uuidText, java.nio.charset.StandardCharsets.UTF_8);
        plugin.getServer().getScheduler().runTaskAsynchronously(plugin, () -> {
            HttpResponse<String> response = plugin.get(url, plugin.requestTimeout);
            if (!plugin.isEnabled()) return;
            if (response == null || response.statusCode() != 200 || response.body() == null) {
                plugin.getServer().getScheduler().runTask(plugin, () -> {
                    if (!player.isOnline() || !plugin.isAuthenticated(player)) return;
                    player.sendMessage(plugin.languages.tr(player,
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
            plugin.getServer().getScheduler().runTask(plugin, () -> {
                if (!player.isOnline() || !plugin.isAuthenticated(player)) return;
                boolean en = plugin.languages.isEnglish(player);
                if (arr.isEmpty()) {
                    player.sendMessage(plugin.languages.tr(player,
                        "§7[Репорты] У вас пока нет отправленных репортов.",
                        REPORT_PREFIX + "You have not submitted any reports yet."));
                    return;
                }
                player.sendMessage(plugin.languages.tr(player,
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

    void pollReportNotifications() {
        if (!plugin.isEnabled() || plugin.reportNotifPendingUrl.isBlank() || plugin.reportNotifAckUrl.isBlank()
                || plugin.serviceToken.isBlank() || plugin.serviceToken.contains("${")) {
            return;
        }
        var online = plugin.getServer().getOnlinePlayers();
        if (online.isEmpty()) {
            return;
        }
        List<String> uuids = new java.util.ArrayList<>();
        for (Player p : online) {
            if (plugin.isAuthenticated(p)) {
                uuids.add(p.getUniqueId().toString().toLowerCase(Locale.ROOT));
            }
        }
        if (uuids.isEmpty()) {
            return;
        }
        String joined = String.join(",", uuids);
        String url = plugin.reportNotifPendingUrl + "?uuids=" + java.net.URLEncoder.encode(joined, java.nio.charset.StandardCharsets.UTF_8);
        HttpResponse<String> response = plugin.get(url, plugin.requestTimeout);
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
            Player target = plugin.getServer().getPlayer(targetUuid);
            if (target == null || !target.isOnline() || !plugin.isAuthenticated(target)) {
                continue;
            }
            ackKeys.add(key);
            plugin.getServer().getScheduler().runTask(plugin, () -> {
                if (!target.isOnline() || !plugin.isAuthenticated(target)) return;
                boolean en = plugin.languages.isEnglish(target);
                if ("market_sold".equals(kind)) {
                    target.sendMessage(en
                        ? "§6[Market] §a" + subject + ": §f" + body
                        : "§6[Маркет] §a" + subject + ": §f" + body);
                    try {
                        target.playSound(target.getLocation(), org.bukkit.Sound.ENTITY_EXPERIENCE_ORB_PICKUP, 0.9f, 1.2f);
                    } catch (Exception ignored) {}
                } else if ("reply".equals(kind)) {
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
            plugin.post(plugin.reportNotifAckUrl, ackBody.toString(), plugin.requestTimeout);
        }
    }

    private void reportReplyCommand(Player player, String text) {
        if (text.isEmpty()) {
            player.sendMessage(plugin.languages.tr(player,
                "§e[Репорты] Использование: /report reply <текст>",
                REPORT_PREFIX + "Usage: /report reply <text>"));
            return;
        }
        if (plugin.reportsReplyUrl.isBlank() || plugin.serviceToken.isBlank() || plugin.serviceToken.contains("${")) {
            player.sendMessage(plugin.languages.tr(player,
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
        plugin.getServer().getScheduler().runTaskAsynchronously(plugin, () -> {
            HttpResponse<String> response = plugin.post(plugin.reportsReplyUrl, json, plugin.requestTimeout);
            int code = response == null ? -1 : response.statusCode();
            if (!plugin.isEnabled()) return;
            plugin.getServer().getScheduler().runTask(plugin, () -> {
                if (!player.isOnline() || !plugin.isAuthenticated(player)) return;
                if (code == 201 || code == 200) {
                    player.sendMessage(plugin.languages.tr(player,
                        "§a[Репорты] Ваш ответ добавлен к последнему открытому репорту.",
                        REPORT_PREFIX + "Your reply was added to your latest open report."));
                } else if (code == 404) {
                    player.sendMessage(plugin.languages.tr(player,
                        "§e[Репорты] У вас нет открытых репортов для ответа.",
                        REPORT_PREFIX + "You have no open reports to reply to."));
                } else if (code == 409) {
                    player.sendMessage(plugin.languages.tr(player,
                        "§e[Репорты] Репорт уже закрыт для ответов.",
                        REPORT_PREFIX + "That report is closed for replies."));
                } else {
                    player.sendMessage(plugin.languages.tr(player,
                        "§c[Репорты] Не удалось отправить ответ.",
                        REPORT_PREFIX + "Could not send your reply."));
                }
            });
        });
    }

    private void respondReport(Player player, int status) {
        if (!plugin.isEnabled()) {
            return;
        }
        boolean en = plugin.languages.isEnglish(player);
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
}
