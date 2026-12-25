package dev.mcpanel.linkbridge;

import java.net.http.HttpResponse;
import java.util.HashMap;
import java.util.Locale;
import java.util.Map;
import java.util.UUID;
import java.util.concurrent.ConcurrentHashMap;
import net.kyori.adventure.text.Component;
import org.bukkit.GameMode;
import org.bukkit.entity.Player;
import org.bukkit.event.EventHandler;
import org.bukkit.event.EventPriority;
import org.bukkit.event.Listener;
import org.bukkit.event.player.PlayerJoinEvent;
import org.bukkit.event.player.PlayerGameModeChangeEvent;
import org.bukkit.event.player.PlayerChangedWorldEvent;
import org.bukkit.event.player.PlayerRespawnEvent;
import org.bukkit.permissions.PermissionAttachment;
import com.destroystokyo.paper.event.server.PaperServerListPingEvent;

/** In-game staff characters and vanish. */
final class StaffMode implements Listener {

    private final LinkBridgePlugin plugin;

    private final Map<UUID, PermissionAttachment> staffAttachments = new ConcurrentHashMap<>();

    StaffMode(LinkBridgePlugin plugin) {
        this.plugin = plugin;
    }


    boolean isStaffCharacter(Player player) {
        return player != null && plugin.staffRanks.containsKey(player.getUniqueId());
    }

    private boolean isStaffCharacter(UUID uuid) {
        return uuid != null && plugin.staffRanks.containsKey(uuid);
    }

    /** Whether the viewer may learn that this player is online: hidden staff is known only to staff. */
    boolean mayKnowOnline(Player viewer, Player target) {
        return !plugin.vanishedStaff.contains(target.getUniqueId()) || isStaffCharacter(viewer);
    }

    /** Players online without hidden staff: the only count players may see. */
    int visibleOnline() {
        return (int) plugin.getServer().getOnlinePlayers().stream()
            .filter(p -> !plugin.vanishedStaff.contains(p.getUniqueId()))
            .count();
    }

    boolean isStaffAdmin(Player player) {
        return player != null && "admin".equalsIgnoreCase(plugin.staffRanks.get(player.getUniqueId()));
    }

    static boolean isGameModeCommand(String rawCommand) {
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

    void clearStaffAttachment(UUID uuid) {
        PermissionAttachment existing = staffAttachments.remove(uuid);
        if (existing != null) {
            try {
                existing.remove();
            } catch (Exception ignored) {}
        }
    }

    void applyStaffState(Player player, String rank) {
        if (player == null || !player.isOnline()) return;
        UUID uuid = player.getUniqueId();
        boolean isAdmin = "admin".equalsIgnoreCase(rank);
        if (plugin.staffActiveKey != null) {
            player.getPersistentDataContainer().set(plugin.staffActiveKey, org.bukkit.persistence.PersistentDataType.BYTE, (byte) 1);
        }
        if (plugin.staffDemoteResetKey != null) {
            player.getPersistentDataContainer().remove(plugin.staffDemoteResetKey);
        }
        if (!isAdmin && player.getGameMode() != GameMode.SPECTATOR) {
            player.setGameMode(GameMode.SPECTATOR);
        }
        clearStaffAttachment(uuid);
        PermissionAttachment att = player.addAttachment(plugin);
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
            // /tp <player> <player>, coordinates and bringing a player here.
            att.setPermission("essentials.tp.others", true);
            att.setPermission("essentials.tp.position", true);
            att.setPermission("essentials.tphere", true);
            att.setPermission("essentials.tpohere", true);
            // WorldEdit asks for every command separately (worldedit.wand, worldedit.region.set, ...).
            att.setPermission("worldedit.*", true);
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
        boolean hidden = plugin.vanishedStaff.contains(staffId);
        for (Player other : plugin.getServer().getOnlinePlayers()) {
            if (other.getUniqueId().equals(staffId)) continue;
            if (hidden && !isStaffCharacter(other)) {
                other.hidePlayer(plugin, staff);
            } else {
                other.showPlayer(plugin, staff);
            }
            // Staff members always see all other staff (including vanished colleagues).
            if (isStaffCharacter(staff)) {
                staff.showPlayer(plugin, other);
            }
        }
        // Otherwise "1/2 players sleeping" gives them away and the night is not skipped.
        staff.setSleepingIgnored(hidden);
        plugin.webMap.updateBlueMapPlayerVisibility(staff, !hidden);
    }

    private void revokeOnlineStaff(Player player) {
        UUID uuid = player.getUniqueId();
        if (plugin.staffDemoteResetKey != null) {
            player.getPersistentDataContainer().set(plugin.staffDemoteResetKey, org.bukkit.persistence.PersistentDataType.BYTE, (byte) 1);
        }
        if (plugin.staffActiveKey != null) {
            player.getPersistentDataContainer().remove(plugin.staffActiveKey);
        }
        clearStaffAttachment(uuid);
        plugin.vanishedStaff.remove(uuid);
        for (Player other : plugin.getServer().getOnlinePlayers()) {
            if (!other.getUniqueId().equals(uuid)) {
                other.showPlayer(plugin, player);
            }
        }
        player.setSleepingIgnored(false);
        plugin.webMap.updateBlueMapPlayerVisibility(player, true);
        player.recalculatePermissions();
        player.kick(Component.text(plugin.languages.tr(player,
            "§cВаши служебные права отозваны на сайте.",
            "§cYour staff privileges have been revoked on the website.")));
    }

    void applySyncedStaffCharacters(Map<UUID, String> nextStaff) {
        Map<UUID, String> previous = new HashMap<>(plugin.staffRanks);
        plugin.staffRanks.keySet().retainAll(nextStaff.keySet());
        plugin.staffRanks.putAll(nextStaff);

        for (Player player : plugin.getServer().getOnlinePlayers()) {
            UUID uuid = player.getUniqueId();
            String nextRank = nextStaff.get(uuid);
            String prevRank = previous.get(uuid);
            boolean hadActiveKey = plugin.staffActiveKey != null
                && player.getPersistentDataContainer().has(plugin.staffActiveKey, org.bukkit.persistence.PersistentDataType.BYTE);

            if (nextRank != null) {
                if (prevRank == null) {
                    plugin.vanishedStaff.add(uuid);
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

    boolean handleStaffJoin(Player player, PlayerJoinEvent event) {
        UUID uuid = player.getUniqueId();
        boolean needsReset = plugin.staffDemoteResetKey != null
            && player.getPersistentDataContainer().has(plugin.staffDemoteResetKey, org.bukkit.persistence.PersistentDataType.BYTE);
        boolean hadActiveKey = plugin.staffActiveKey != null
            && player.getPersistentDataContainer().has(plugin.staffActiveKey, org.bukkit.persistence.PersistentDataType.BYTE);
        String rank = plugin.staffRanks.get(uuid);

        if (rank != null) {
            event.joinMessage(null);
            plugin.vanishedStaff.add(uuid);
            applyStaffState(player, rank);
            boolean isAdm = "admin".equalsIgnoreCase(rank);
            player.sendMessage(plugin.languages.tr(player,
                "§b[Staff] §7Вы вошли как служебный персонаж (" + (isAdm ? "§c[Admin]" : "§b[Moder]") + "§7) в режиме §fSpectator §7и §f/vanish§7. Вход скрыт.",
                "§b[Staff] §7Joined as staff (" + (isAdm ? "§c[Admin]" : "§b[Moder]") + "§7) in §fSpectator §7and §f/vanish§7. Join hidden."));
            return true;
        }
        if (needsReset || hadActiveKey) {
            if (plugin.staffDemoteResetKey != null) {
                player.getPersistentDataContainer().remove(plugin.staffDemoteResetKey);
            }
            if (plugin.staffActiveKey != null) {
                player.getPersistentDataContainer().remove(plugin.staffActiveKey);
            }
            clearStaffAttachment(uuid);
            plugin.vanishedStaff.remove(uuid);
            player.setGameMode(GameMode.SURVIVAL);
            if (!plugin.getServer().getWorlds().isEmpty()) {
                player.teleport(plugin.getServer().getWorlds().get(0).getSpawnLocation());
            }
            player.sendMessage(plugin.languages.tr(player,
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
            player.sendMessage(plugin.languages.tr(player,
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
            plugin.getServer().getScheduler().runTask(plugin, () -> {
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
        if (plugin.vanishedStaff.isEmpty()) return;
        event.getListedPlayers().removeIf(info -> info.id() != null && plugin.vanishedStaff.contains(info.id()));
        event.setNumPlayers(visibleOnline());
    }

    /** The game would tell everyone about it. */
    @EventHandler(priority = EventPriority.HIGHEST)
    public void onHiddenAdvancement(org.bukkit.event.player.PlayerAdvancementDoneEvent event) {
        if (plugin.vanishedStaff.contains(event.getPlayer().getUniqueId())) event.message(null);
    }

    @EventHandler(priority = EventPriority.HIGHEST)
    public void onHiddenDeath(org.bukkit.event.entity.PlayerDeathEvent event) {
        if (plugin.vanishedStaff.contains(event.getEntity().getUniqueId())) event.deathMessage(null);
    }

    void vanishCommand(Player player) {
        if (!isStaffCharacter(player)) {
            player.sendMessage(plugin.languages.tr(player,
                "§cЭта команда доступна только служебным персонажам.",
                "§cThis command is only available to staff characters."));
            return;
        }
        UUID uuid = player.getUniqueId();
        boolean nowHidden;
        if (plugin.vanishedStaff.contains(uuid)) {
            plugin.vanishedStaff.remove(uuid);
            nowHidden = false;
        } else {
            plugin.vanishedStaff.add(uuid);
            nowHidden = true;
        }
        applyStaffVisibility(player);
        if (nowHidden) {
            player.sendMessage(plugin.languages.tr(player,
                "§b[Staff] §7Режим §f/vanish §aВКЛЮЧЁН§7: вы скрыты из таба, /list, BlueMap и счётчика онлайна. Обычный чат заблокирован.",
                "§b[Staff] §7Vanish §aENABLED§7: hidden from tablist, /list, BlueMap, and online counters. Chat blocked."));
        } else {
            String rankTag = "admin".equalsIgnoreCase(plugin.staffRanks.get(uuid)) ? "§c[Admin]" : "§b[Moder]";
            player.sendMessage(plugin.languages.tr(player,
                "§b[Staff] §7Режим §f/vanish §cВЫКЛЮЧЕН§7: вы видны в табе и чате как " + rankTag + "§7.",
                "§b[Staff] §7Vanish §cDISABLED§7: visible in tablist and chat as " + rankTag + "§7."));
        }
    }

    void staffLinkCommand(Player player, String[] args) {
        if (args.length != 1 || args[0].trim().isEmpty()) {
            player.sendMessage(plugin.languages.tr(player,
                "§e[Staff] Использование: §f/stafflink <КОД> §7(код берётся в Админ/Модер-панели сайта)",
                "§e[Staff] Usage: §f/stafflink <CODE> §7(generate a code in the web Admin/Mod panel)"));
            return;
        }
        if (plugin.staffLinkUrl.isBlank() || plugin.serviceToken.isBlank()) {
            player.sendMessage(plugin.languages.tr(player,
                "§c[Staff] Привязка служебных персонажей отключена на сервере.",
                "§c[Staff] Staff character linking is disabled on this server."));
            return;
        }
        if (!plugin.accounts.allowAttempt(player.getUniqueId())) {
            player.sendMessage(plugin.languages.tr(player,
                "§e[Staff] Подождите пару секунд и повторите.",
                "§e[Staff] Wait a few seconds and try again."));
            return;
        }
        String code = args[0].trim().toUpperCase(Locale.ROOT);
        UUID uuid = player.getUniqueId();
        String username = player.getName();
        String body = "{\"code\":\"" + LinkBridgePlugin.jsonEscape(code)
            + "\",\"uuid\":\"" + LinkBridgePlugin.jsonEscape(uuid.toString())
            + "\",\"username\":\"" + LinkBridgePlugin.jsonEscape(username) + "\"}";

        plugin.getServer().getScheduler().runTaskAsynchronously(plugin, () -> {
            try {
                HttpResponse<String> resp = plugin.post(plugin.staffLinkUrl, body, plugin.requestTimeout);
                int status = resp == null ? 0 : resp.statusCode();
                String respBody = resp == null ? "" : resp.body();
                plugin.getServer().getScheduler().runTask(plugin, () -> {
                    if (!player.isOnline()) return;
                    if (status == 200) {
                        String rank = "moderator";
                        try {
                            var obj = com.google.gson.JsonParser.parseString(respBody).getAsJsonObject();
                            if (obj.has("rank")) {
                                rank = obj.get("rank").getAsString().trim().toLowerCase(Locale.ROOT);
                            }
                        } catch (Exception ignored) {}
                        plugin.staffRanks.put(uuid, rank);
                        plugin.vanishedStaff.add(uuid);
                        applyStaffState(player, rank);
                        boolean isAdm = "admin".equalsIgnoreCase(rank);
                        player.sendMessage(plugin.languages.tr(player,
                            "§a[Staff] Служебный персонаж привязан! Ранг: " + (isAdm ? "§c[Admin]" : "§b[Moder]") + "§a. Вы переведены в Spectator и /vanish.",
                            "§a[Staff] Staff character linked! Rank: " + (isAdm ? "§c[Admin]" : "§b[Moder]") + "§a. Switched to Spectator and /vanish."));
                    } else if (status == 404) {
                        player.sendMessage(plugin.languages.tr(player,
                            "§c[Staff] Код недействителен, уже использован или истёк.",
                            "§c[Staff] Code is invalid, already used, or expired."));
                    } else if (status == 403) {
                        player.sendMessage(plugin.languages.tr(player,
                            "§c[Staff] У аккаунта на сайте нет прав администратора или модератора.",
                            "§c[Staff] The website account does not have admin or moderator permissions."));
                    } else if (status == 409) {
                        player.sendMessage(plugin.languages.tr(player,
                            "§c[Staff] Этот игровой аккаунт уже привязан как обычный игрок или другой служебный персонаж. Используйте отдельный аккаунт.",
                            "§c[Staff] This Minecraft account is already linked as a regular player or another staff character. Use a separate account."));
                    } else {
                        player.sendMessage(plugin.languages.tr(player,
                            "§c[Staff] Ошибка привязки (HTTP " + status + "). Попробуйте позже.",
                            "§c[Staff] Linking failed (HTTP " + status + "). Try again later."));
                    }
                });
            } catch (Exception e) {
                plugin.getServer().getScheduler().runTask(plugin, () -> {
                    if (player.isOnline()) {
                        player.sendMessage(plugin.languages.tr(player,
                            "§c[Staff] Не удалось связаться с панелью.",
                            "§c[Staff] Could not reach the web panel."));
                    }
                });
            }
        });
    }
}
