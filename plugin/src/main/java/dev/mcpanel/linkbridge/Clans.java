package dev.mcpanel.linkbridge;

import java.net.http.HttpResponse;
import java.util.HashMap;
import java.util.HashSet;
import java.util.Locale;
import java.util.Map;
import java.util.Set;
import java.util.UUID;
import java.util.concurrent.ConcurrentHashMap;
import net.kyori.adventure.text.Component;
import org.bukkit.Sound;
import org.bukkit.Location;
import org.bukkit.Particle;
import org.bukkit.World;
import org.bukkit.entity.Player;

/** /clan. */
final class Clans {

    private final LinkBridgePlugin plugin;

    private final Map<UUID, UUID> playerToClanId = new ConcurrentHashMap<>();
    private final Map<UUID, ClanCacheEntry> clansById = new ConcurrentHashMap<>();
    private final Map<String, UUID> clanTagToId = new ConcurrentHashMap<>();

    Clans(LinkBridgePlugin plugin) {
        this.plugin = plugin;
    }


    public boolean isSameClan(UUID u1, UUID u2) {
        if (u1 == null || u2 == null) return false;
        UUID c1 = playerToClanId.get(u1);
        UUID c2 = playerToClanId.get(u2);
        return c1 != null && c1.equals(c2);
    }

    private boolean isDirectZoneMember(UUID playerUuid, PlacedPrivateBlock primary) {
        if (PrivateRules.canAccess(playerUuid, primary.ownerUuid, primary.members)) return true;
        for (PlacedPrivateBlock cand : plugin.placedPrivateBlocks.values()) {
            if (cand.placed && cand.effectivePrimary() == primary
                    && PrivateRules.canAccess(playerUuid, cand.ownerUuid, cand.members)) {
                return true;
            }
        }
        return false;
    }

    public boolean canAccessZone(UUID playerUuid, PlacedPrivateBlock pb) {
        if (pb == null) return true;
        PlacedPrivateBlock primary = pb.effectivePrimary();
        if (isDirectZoneMember(playerUuid, primary)) return true;
        return primary.clanCanBuild && isSameClan(playerUuid, primary.ownerUuid);
    }

    public boolean canAccessContainers(UUID playerUuid, PlacedPrivateBlock pb) {
        if (pb == null) return true;
        PlacedPrivateBlock primary = pb.effectivePrimary();
        if (isDirectZoneMember(playerUuid, primary)) return true;
        return (primary.clanCanContainers || primary.clanCanBuild)
                && isSameClan(playerUuid, primary.ownerUuid);
    }

    public boolean isFriendlyFireBlocked(UUID attacker, UUID victim) {
        if (attacker == null || victim == null || attacker.equals(victim)) return false;
        UUID c1Id = playerToClanId.get(attacker);
        UUID c2Id = playerToClanId.get(victim);
        if (c1Id == null || c2Id == null) return false;
        ClanCacheEntry c1 = clansById.get(c1Id);
        ClanCacheEntry c2 = clansById.get(c2Id);
        if (c1 == null || c2 == null) return false;
        if (c1Id.equals(c2Id)) {
            return !c1.friendlyFire();
        }
        boolean allied = c1.allies().contains(c2.tag()) || c2.allies().contains(c1.tag());
        return allied && !c1.friendlyFire() && !c2.friendlyFire();
    }

    public boolean areClansAtWar(UUID a, UUID b) {
        if (a == null || b == null || a.equals(b)) return false;
        UUID c1Id = playerToClanId.get(a);
        UUID c2Id = playerToClanId.get(b);
        if (c1Id == null || c2Id == null || c1Id.equals(c2Id)) return false;
        ClanCacheEntry c1 = clansById.get(c1Id);
        ClanCacheEntry c2 = clansById.get(c2Id);
        if (c1 == null || c2 == null) return false;
        return c1.wars().contains(c2.tag()) || c2.wars().contains(c1.tag());
    }

    void recordWarKillAsync(Player killer, Player victim) {
        if (killer == null || victim == null) return;
        UUID kId = killer.getUniqueId();
        UUID vId = victim.getUniqueId();
        if (!areClansAtWar(kId, vId)) return;
        ClanCacheEntry kc = clansById.get(playerToClanId.get(kId));
        ClanCacheEntry vc = clansById.get(playerToClanId.get(vId));
        if (kc == null || vc == null) return;

        String kName = killer.getName();
        String vName = victim.getName();
        for (Player online : plugin.getServer().getOnlinePlayers()) {
            UUID oid = online.getUniqueId();
            if (kc.members().contains(oid) || vc.members().contains(oid)) {
                online.sendMessage(plugin.languages.tr(online,
                    "§c[Война] §e[" + kc.tag() + "] " + kName + " §7убил §e[" + vc.tag() + "] " + vName + " §a(+10 XP)",
                    "§c[War] §e[" + kc.tag() + "] " + kName + " §7eliminated §e[" + vc.tag() + "] " + vName + " §a(+10 XP)"));
            }
        }
        String payload = String.format(Locale.ROOT,
            "{\"killer_uuid\":\"%s\",\"killer_username\":\"%s\",\"victim_uuid\":\"%s\",\"victim_username\":\"%s\"}",
            kId, kName, vId, vName);
        plugin.getServer().getScheduler().runTaskAsynchronously(plugin, () -> {
            try {
                plugin.post(plugin.internalBase + "/clans/war-kill", payload, plugin.requestTimeout);
            } catch (Exception ignored) {
            }
        });
    }

    private final Map<UUID, java.util.Deque<Long>> clanChatTimestamps = new ConcurrentHashMap<>();

    void sendClanChat(Player player, String rawMessage) {
        UUID uuid = player.getUniqueId();
        UUID clanId = playerToClanId.get(uuid);
        ClanCacheEntry clan = clanId != null ? clansById.get(clanId) : null;
        if (clan == null) {
            plugin.hud.notice(player, plugin.languages.tr(player,
                "§c[Клан] Вы не состоите в клане.",
                "§c[Clan] You are not in a clan."));
            return;
        }
        String msg = rawMessage.trim().replace("§", "");
        if (msg.isEmpty()) {
            plugin.hud.notice(player, plugin.languages.tr(player,
                "§eИспользование: §f/cc <сообщение>",
                "§eUsage: §f/cc <message>"));
            return;
        }
        if (msg.length() > 256) {
            msg = msg.substring(0, 256);
        }
        long now = System.currentTimeMillis();
        var times = clanChatTimestamps.computeIfAbsent(uuid, ignored -> new java.util.ArrayDeque<>());
        synchronized (times) {
            while (!times.isEmpty() && now - times.peekFirst() > 10_000L) {
                times.pollFirst();
            }
            if (!times.isEmpty() && now - times.peekLast() < 2_000L) {
                plugin.hud.notice(player, plugin.languages.tr(player,
                    "§e[Чат клана] Подождите 2 секунды между сообщениями.",
                    "§e[Clan Chat] Please wait 2 seconds between messages."));
                return;
            }
            if (times.size() >= 5) {
                plugin.hud.notice(player, plugin.languages.tr(player,
                    "§c[Чат клана] Лимит: не более 5 сообщений за 10 секунд.",
                    "§c[Clan Chat] Rate limit: max 5 messages per 10 seconds."));
                return;
            }
            times.addLast(now);
        }

        String actorName = player.getName();
        String safeBody = msg;
        for (Player online : plugin.getServer().getOnlinePlayers()) {
            if (clan.members().contains(online.getUniqueId())) {
                online.sendMessage("§3[Клан · " + clan.tag() + "] §b" + actorName + "§7: §f" + safeBody);
            }
        }
        String jsonBody = new com.google.gson.Gson().toJson(Map.of(
            "sender_uuid", uuid.toString(),
            "sender_username", actorName,
            "source", "game",
            "body", safeBody
        ));
        plugin.getServer().getScheduler().runTaskAsynchronously(plugin, () -> {
            try {
                plugin.post(plugin.internalBase + "/clans/chat", jsonBody, plugin.requestTimeout);
            } catch (Exception ignored) {
            }
        });
    }

    void syncClans() {
        if (plugin.internalBase == null || plugin.internalBase.isBlank() || plugin.serviceToken == null || plugin.serviceToken.isBlank()) return;
        try {
            HttpResponse<String> resp = plugin.get(plugin.internalBase + "/clans/sync", plugin.requestTimeout);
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
                    boolean friendlyFire = c.has("friendly_fire") && !c.get("friendly_fire").isJsonNull() && c.get("friendly_fire").getAsBoolean();

                    ClanCacheEntry entry = new ClanCacheEntry(
                        clanId, tag, name, leaderUuid, coins, home, members, allies, truces, wars, friendlyFire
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
            plugin.getLogger().warning("[Clan] Failed to sync clans: " + e.getMessage());
        }
    }

    void handleClanCommand(Player player, String[] args) {
        boolean en = Languages.isEnglish(plugin.languages.getPlayerLang(player));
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
                player.sendMessage("§e/clan ally|war|neutral <tag> §7- Relations (wars require mutual consent)");
                player.sendMessage("§e/cc <message> §7- Clan chat (synced with website & Discord, 2s cooldown)");
                player.sendMessage("§e/clan disband §7- Disband your clan (Leader only)");
                player.sendMessage("§7Levels 1–5, quests, tag colors, avatar & friendly fire: website → Clans.");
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
                player.sendMessage("§e/clan ally|war|neutral <тег> §7— Отношения (войны — по обоюдному согласию)");
                player.sendMessage("§e/cc <сообщение> §7— Чат клана (связь с сайтом и Discord, задержка 2 с)");
                player.sendMessage("§e/clan disband §7— Распустить клан (только лидер)");
                player.sendMessage("§7Уровни 1–5, квесты, цвета тега, аватар и friendly fire: сайт → «Кланы».");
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

                plugin.getServer().getScheduler().runTaskAsynchronously(plugin, () -> {
                    var resp = plugin.post(plugin.internalBase + "/clans/action", body.toString(), plugin.requestTimeout);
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

                plugin.getServer().getScheduler().runTaskAsynchronously(plugin, () -> {
                    var resp = plugin.post(plugin.internalBase + "/clans/action", body.toString(), plugin.requestTimeout);
                    handleClanActionResponse(player, resp);

                    boolean ok = false;
                    if (resp != null && resp.statusCode() == 200) {
                        try {
                            var json = com.google.gson.JsonParser.parseString(resp.body()).getAsJsonObject();
                            ok = json.has("success") && json.get("success").getAsBoolean();
                        } catch (Exception ignored) {}
                    }
                    if (!ok) return;

                    plugin.getServer().getScheduler().runTask(plugin, () -> {
                        Player targetPlayer = plugin.getServer().getPlayerExact(target);
                        if (targetPlayer != null && targetPlayer.isOnline()) {
                            UUID clanId = playerToClanId.get(playerUuid);
                            ClanCacheEntry c = clanId != null ? clansById.get(clanId) : null;
                            String tag = c != null ? c.tag() : "clan";
                            targetPlayer.sendMessage(Component.text(
                                String.format(Locale.ROOT,
                                    plugin.languages.tr(targetPlayer,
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

                plugin.getServer().getScheduler().runTaskAsynchronously(plugin, () -> {
                    var resp = plugin.post(plugin.internalBase + "/clans/action", body.toString(), plugin.requestTimeout);
                    handleClanActionResponse(player, resp);
                    syncClans();
                });
            }

            case "leave" -> {
                var body = new com.google.gson.JsonObject();
                body.addProperty("action", "leave");
                body.addProperty("player_uuid", playerUuid.toString());
                body.addProperty("player_username", playerName);

                plugin.getServer().getScheduler().runTaskAsynchronously(plugin, () -> {
                    var resp = plugin.post(plugin.internalBase + "/clans/action", body.toString(), plugin.requestTimeout);
                    handleClanActionResponse(player, resp);
                    syncClans();
                });
            }

            case "sethome" -> {
                Location loc = player.getLocation();
                if ("mine_world".equals(loc.getWorld().getName())) {
                    plugin.hud.notice(player, en ? "§c[Clan] You cannot set a clan home inside the Mining Dimension." : "§c[Клан] Нельзя устанавливать точку дома клана в измерении шахты.");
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

                plugin.getServer().getScheduler().runTaskAsynchronously(plugin, () -> {
                    var resp = plugin.post(plugin.internalBase + "/clans/action", body.toString(), plugin.requestTimeout);
                    handleClanActionResponse(player, resp);
                    syncClans();
                });
            }

            case "home" -> {
                if ("mine_world".equals(player.getWorld().getName())) {
                    plugin.hud.notice(player, en ? "§c[Clan] /clan home does not work in the mine. Leave first: /mine leave" : "§c[Клан] В шахте /clan home не работает. Сначала выйдите: /mine leave");
                    return;
                }
                if (plugin.pvpCombat.isInPvpCombat(player)) {
                    plugin.hud.notice(player, en
                        ? "§c[Clan] You cannot teleport to clan home while in PvP combat!"
                        : "§c[Клан] Нельзя телепортироваться на базу клана в режиме PvP!");
                    return;
                }
                long lastCombat = plugin.lastCombatMillis.getOrDefault(playerUuid, 0L);
                long now = System.currentTimeMillis();
                if (now - lastCombat < 10_000L) {
                    long waitSec = (10_000L - (now - lastCombat) + 999) / 1000;
                    plugin.hud.notice(player, en
                        ? "§c[Clan] You cannot teleport to clan home while in combat! Wait " + waitSec + "s."
                        : "§c[Клан] Нельзя телепортироваться на базу клана во время боя! Подождите " + waitSec + " с.");
                    return;
                }
                if (plugin.activeTeleportWarmups.containsKey(playerUuid)) {
                    plugin.hud.notice(player, en ? "§e[Clan] You already have an active teleport warmup in progress." : "§e[Клан] У вас уже идёт отсчёт телепортации.");
                    return;
                }
                UUID clanId = playerToClanId.get(playerUuid);
                if (clanId == null) {
                    plugin.hud.notice(player, en ? "§c[Clan] You are not in a clan." : "§c[Клан] Вы не состоите в клане.");
                    return;
                }
                ClanCacheEntry clan = clansById.get(clanId);
                if (clan == null || clan.home() == null) {
                    plugin.hud.notice(player, en ? "§c[Clan] Your clan has no home yet. The leader sets it: /clan sethome" : "§c[Клан] У клана ещё нет дома. Лидер ставит его: /clan sethome");
                    return;
                }
                ClanHome h = clan.home();
                if ("mine_world".equals(h.world())) {
                    plugin.hud.notice(player, en ? "§c[Clan] Invalid clan home world." : "§c[Клан] Некорректный мир точки дома клана.");
                    return;
                }
                World w = plugin.getServer().getWorld(h.world());
                if (w == null) {
                    plugin.hud.notice(player, en ? "§c[Clan] Home world is currently unavailable." : "§c[Клан] Мир базы клана сейчас недоступен.");
                    return;
                }
                Location targetLoc = new Location(w, h.x(), h.y(), h.z(), h.yaw(), h.pitch());
                plugin.hud.notice(player, en ? "§a[Clan] Teleporting to clan home..." : "§a[Клан] Телепортация на базу клана...");
                player.teleport(targetLoc);
                player.playSound(targetLoc, Sound.ITEM_CHORUS_FRUIT_TELEPORT, 1.0f, 1.0f);
                player.spawnParticle(Particle.PORTAL, targetLoc.clone().add(0, 1, 0), 30);
            }

            case "bank", "bal", "balance" -> {
                UUID clanId = playerToClanId.get(playerUuid);
                if (clanId == null) {
                    plugin.hud.notice(player, en ? "§c[Clan] You are not in a clan." : "§c[Клан] Вы не состоите в клане.");
                    return;
                }
                if (args.length >= 3 && (args[1].equalsIgnoreCase("deposit") || args[1].equalsIgnoreCase("withdraw"))) {
                    boolean isDeposit = args[1].equalsIgnoreCase("deposit");
                    long amount;
                    try {
                        amount = Long.parseLong(args[2].trim());
                    } catch (NumberFormatException e) {
                        plugin.hud.notice(player, en ? "§c[Clan] Please enter a valid number of coins." : "§c[Клан] Введите корректное число монет.");
                        return;
                    }
                    var body = new com.google.gson.JsonObject();
                    body.addProperty("action", isDeposit ? "deposit" : "withdraw");
                    body.addProperty("player_uuid", playerUuid.toString());
                    body.addProperty("player_username", playerName);
                    body.addProperty("amount", amount);

                    plugin.getServer().getScheduler().runTaskAsynchronously(plugin, () -> {
                        var resp = plugin.post(plugin.internalBase + "/clans/action", body.toString(), plugin.requestTimeout);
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
                    plugin.hud.notice(player, en ? "§c[Clan] Clan information is refreshing, try again in a moment." : "§c[Клан] Данные клана обновляются, попробуйте через секунду.");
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
                    plugin.hud.notice(player, en ? "§c[Clan] Clan not found." : "§c[Клан] Клан не найден.");
                    return;
                }
                ClanCacheEntry clan = clansById.get(targetClanId);
                if (clan == null) {
                    plugin.hud.notice(player, en ? "§c[Clan] Clan not found." : "§c[Клан] Клан не найден.");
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

                plugin.getServer().getScheduler().runTaskAsynchronously(plugin, () -> {
                    var resp = plugin.post(plugin.internalBase + "/clans/action", body.toString(), plugin.requestTimeout);
                    handleClanActionResponse(player, resp);
                    syncClans();
                });
            }

            case "disband" -> {
                var body = new com.google.gson.JsonObject();
                body.addProperty("action", "disband");
                body.addProperty("player_uuid", playerUuid.toString());
                body.addProperty("player_username", playerName);

                plugin.getServer().getScheduler().runTaskAsynchronously(plugin, () -> {
                    var resp = plugin.post(plugin.internalBase + "/clans/action", body.toString(), plugin.requestTimeout);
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
                plugin.getServer().getScheduler().runTask(plugin, () -> {
                    if (!player.isOnline()) return;
                    player.sendMessage((success ? "§a" : "§c") + msg);
                    if (success) player.playSound(player.getLocation(), Sound.ENTITY_EXPERIENCE_ORB_PICKUP, 1.0f, 1.0f);
                });
            } catch (Exception e) {
                plugin.getServer().getScheduler().runTask(plugin, () -> {
                    if (player.isOnline()) plugin.hud.notice(player, plugin.languages.tr(player, "§c[Клан] Ошибка разбора ответа сервера.", "§c[Clan] Error parsing server response."));
                });
            }
        } else {
            plugin.getServer().getScheduler().runTask(plugin, () -> {
                if (player.isOnline()) plugin.hud.notice(player, plugin.languages.tr(player, "§c[Клан] Не удалось связаться с сервером.", "§c[Clan] Failed to communicate with server."));
            });
        }
    }
}
