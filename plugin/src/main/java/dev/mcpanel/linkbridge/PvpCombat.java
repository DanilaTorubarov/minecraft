package dev.mcpanel.linkbridge;

import java.util.ArrayList;
import java.util.Locale;
import java.util.Map;
import java.util.UUID;
import java.util.concurrent.ConcurrentHashMap;
import net.kyori.adventure.text.Component;
import org.bukkit.Color;
import org.bukkit.GameMode;
import org.bukkit.Sound;
import org.bukkit.Location;
import org.bukkit.Material;
import org.bukkit.World;
import org.bukkit.block.Block;
import org.bukkit.command.Command;
import org.bukkit.entity.EnderPearl;
import org.bukkit.entity.Entity;
import org.bukkit.entity.Player;
import org.bukkit.entity.Projectile;
import org.bukkit.entity.TNTPrimed;
import org.bukkit.entity.Tameable;
import org.bukkit.event.EventHandler;
import org.bukkit.event.EventPriority;
import org.bukkit.event.Listener;
import org.bukkit.event.entity.EntityDamageByEntityEvent;
import org.bukkit.event.entity.EntityToggleGlideEvent;
import org.bukkit.event.entity.ProjectileLaunchEvent;
import org.bukkit.event.inventory.InventoryOpenEvent;
import org.bukkit.event.inventory.InventoryType;
import org.bukkit.event.player.PlayerCommandPreprocessEvent;
import org.bukkit.event.player.PlayerPortalEvent;
import org.bukkit.event.player.PlayerQuitEvent;

/** Fight mode, combat log rules and simple cheat checks. */
final class PvpCombat implements Listener {

    private final LinkBridgePlugin plugin;

    private final Map<UUID, net.kyori.adventure.bossbar.BossBar> pvpBossBars = new ConcurrentHashMap<>();
    /** Kicked a moment ago; read by the quit that follows. */
    private final java.util.Set<UUID> removedByServer = ConcurrentHashMap.newKeySet();
    private volatile long consoleUnlockedUntilMs = 0L;

    PvpCombat(LinkBridgePlugin plugin) {
        this.plugin = plugin;
    }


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
        PvpCombatTag tag = plugin.pvpCombatTags.get(uuid);
        if (tag == null) return null;
        if (PvpCombatRules.remainingMillis(tag.expiresAtMs(), System.currentTimeMillis()) <= 0L) {
            plugin.pvpCombatTags.remove(uuid, tag);
            Player online = plugin.getServer().getPlayer(uuid);
            if (online != null) {
                hidePvpBossBar(online);
            } else {
                pvpBossBars.remove(uuid);
            }
            return null;
        }
        return tag;
    }

    boolean isInPvpCombat(Player player) {
        return player != null && activePvpTag(player.getUniqueId()) != null;
    }

    void hidePvpBossBar(Player player) {
        if (player == null) return;
        net.kyori.adventure.bossbar.BossBar bar = pvpBossBars.remove(player.getUniqueId());
        if (bar != null) {
            try {
                player.hideBossBar(bar);
            } catch (Exception ignored) {}
        }
    }

    void clearOpponentPvpIfSoleTarget(UUID opponentUuid, UUID defeatedUuid, String ruMessage, String enMessage) {
        if (opponentUuid == null || defeatedUuid == null) return;
        PvpCombatTag oppTag = plugin.pvpCombatTags.get(opponentUuid);
        if (oppTag != null && oppTag.opponentUuid().equals(defeatedUuid)) {
            if (plugin.pvpCombatTags.remove(opponentUuid, oppTag)) {
                Player oppPlayer = plugin.getServer().getPlayer(opponentUuid);
                if (oppPlayer != null && oppPlayer.isOnline()) {
                    hidePvpBossBar(oppPlayer);
                    plugin.hud.notice(oppPlayer, plugin.languages.tr(oppPlayer, ruMessage, enMessage));
                    oppPlayer.playSound(oppPlayer.getLocation(), Sound.BLOCK_NOTE_BLOCK_CHIME, 0.7f, 1.35f);
                } else {
                    pvpBossBars.remove(opponentUuid);
                }
            }
        }
    }

    void clearAllPvpCombatTags() {
        for (UUID uuid : new ArrayList<>(pvpBossBars.keySet())) {
            Player player = plugin.getServer().getPlayer(uuid);
            if (player != null) {
                hidePvpBossBar(player);
            } else {
                pvpBossBars.remove(uuid);
            }
        }
        plugin.pvpCombatTags.clear();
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
        plugin.pvpCombatTags.put(uuid, new PvpCombatTag(expiresAt, opponent.getUniqueId(), opponent.getName()));

        if (plugin.activeTeleportWarmups.containsKey(uuid)) {
            plugin.teleports.cancelTeleportWarmup(player, plugin.languages.tr(player,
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
        Component title = Component.text(plugin.languages.tr(player,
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
            plugin.hud.notice(player, plugin.languages.tr(player,
                "§c⚔ Бой с §f" + opponent.getName() + "§c: не выходите из игры 30 секунд!",
                "§c⚔ Fighting §f" + opponent.getName() + "§c: do not leave the game for 30 seconds!"));
            player.playSound(player.getLocation(), Sound.BLOCK_NOTE_BLOCK_PLING, 0.9f, 0.7f);
        }
    }

    void tickPvpCombat() {
        long now = System.currentTimeMillis();
        for (Map.Entry<UUID, PvpCombatTag> entry : new ArrayList<>(plugin.pvpCombatTags.entrySet())) {
            UUID uuid = entry.getKey();
            PvpCombatTag tag = entry.getValue();
            long rem = PvpCombatRules.remainingMillis(tag.expiresAtMs(), now);
            Player player = plugin.getServer().getPlayer(uuid);
            if (rem <= 0L) {
                if (plugin.pvpCombatTags.remove(uuid, tag)) {
                    if (player != null && player.isOnline()) {
                        hidePvpBossBar(player);
                        plugin.hud.notice(player, plugin.languages.tr(player,
                            "§a✔ PvP режим окончен — можно безопасно выходить.",
                            "§a✔ PvP combat ended — you may safely log out."));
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
                bar.name(Component.text(plugin.languages.tr(player,
                    "⚔ PvP Режим • " + secs + "с • Противник: " + tag.opponentName() + " (НЕ ВЫХОДИ!)",
                    "⚔ PvP Combat • " + secs + "s • Opponent: " + tag.opponentName() + " (DO NOT LOG OUT!)")));
                bar.progress(progress);
            }
        }
    }

    @EventHandler(priority = EventPriority.HIGH, ignoreCancelled = true)
    public void onClanFriendlyFire(EntityDamageByEntityEvent event) {
        if (!(event.getEntity() instanceof Player victim) || !plugin.isAuthenticated(victim)) {
            return;
        }
        Player attacker = resolvePlayerAttacker(event.getDamager());
        if (attacker == null || attacker.getUniqueId().equals(victim.getUniqueId()) || !plugin.isAuthenticated(attacker)) {
            return;
        }
        if (plugin.clans.isFriendlyFireBlocked(attacker.getUniqueId(), victim.getUniqueId())) {
            event.setCancelled(true);
            plugin.hud.notice(attacker, plugin.languages.tr(attacker,
                "§b[Клан] §7Огонь по соклановцам и союзникам выключен.",
                "§b[Clan] §7Friendly fire with clanmates & allies is disabled."));
        }
    }

    @EventHandler(priority = EventPriority.MONITOR)
    public void onClanWarDeath(org.bukkit.event.entity.PlayerDeathEvent event) {
        Player victim = event.getEntity();
        Player killer = victim.getKiller();
        if (killer != null && !killer.getUniqueId().equals(victim.getUniqueId())) {
            plugin.clans.recordWarKillAsync(killer, victim);
        }
    }

    @EventHandler(priority = EventPriority.MONITOR, ignoreCancelled = true)
    public void onPvpDamage(EntityDamageByEntityEvent event) {
        if (!(event.getEntity() instanceof Player victim) || !plugin.isAuthenticated(victim)) {
            return;
        }
        // Use raw damage (not finalDamage): enchanted golden apples (Absorption/Resistance),
        // shields, and high Protection can reduce finalDamage to 0.0 even on real uncancelled PvP hits.
        if (event.getDamage() <= 0.0) {
            return;
        }
        Player attacker = resolvePlayerAttacker(event.getDamager());
        if (attacker == null || attacker.getUniqueId().equals(victim.getUniqueId()) || !plugin.isAuthenticated(attacker)) {
            return;
        }
        enterOrRefreshPvpCombat(victim, attacker);
        enterOrRefreshPvpCombat(attacker, victim);
        checkTriggerBotPattern(attacker);
    }

    private void checkTriggerBotPattern(Player attacker) {
        if (attacker == null || !attacker.isOnline()
                || attacker.getGameMode() == GameMode.CREATIVE
                || attacker.getGameMode() == GameMode.SPECTATOR
                || plugin.staffMode.isStaffCharacter(attacker)
                || attacker.getUniqueId().getMostSignificantBits() == 0L
                || attacker.getName().startsWith(".")) {
            return;
        }
        UUID uuid = attacker.getUniqueId();
        long now = System.currentTimeMillis();
        Long prev = plugin.lastPvpHitAt.put(uuid, now);
        if (prev == null) return;
        long dt = now - prev;
        if (dt > 2_500L) {
            plugin.pvpHitIntervals.remove(uuid);
            return;
        }
        if (dt < 75L) {
            int flags = plugin.triggerBotFlags.merge(uuid, 1, Integer::sum);
            notifyTriggerBotFlag(attacker, flags, "instant-hit " + dt + "ms");
            return;
        }
        java.util.Deque<Long> samples = plugin.pvpHitIntervals.computeIfAbsent(uuid, k -> new java.util.ArrayDeque<>());
        double mean = 0.0;
        double stddev = 999.0;
        int size;
        synchronized (samples) {
            samples.addLast(dt);
            while (samples.size() > 10) {
                samples.pollFirst();
            }
            size = samples.size();
            if (size >= 10) {
                long sum = 0L;
                for (long v : samples) sum += v;
                mean = sum / (double) size;
                double sq = 0.0;
                for (long v : samples) {
                    double d = v - mean;
                    sq += d * d;
                }
                stddev = Math.sqrt(sq / size);
                if (mean >= 450.0 && mean <= 1_150.0 && stddev < 22.0) {
                    samples.clear();
                } else {
                    return;
                }
            } else {
                return;
            }
        }
        int flags = plugin.triggerBotFlags.merge(uuid, 1, Integer::sum);
        notifyTriggerBotFlag(attacker, flags, String.format(Locale.ROOT, "mean=%.0fms sd=%.1fms", mean, stddev));
    }

    private void notifyTriggerBotFlag(Player attacker, int flags, String detail) {
        String alert = "§c[Античит] §e" + attacker.getName() + " §7подозрение на §cTriggerBot/AutoClicker §8(" + detail + ", VL " + flags + ")";
        for (Player staff : plugin.getServer().getOnlinePlayers()) {
            if (staff.isOp() || plugin.staffMode.isStaffCharacter(staff) || staff.hasPermission("grim.alerts")) {
                staff.sendMessage(Component.text(alert));
            }
        }
        plugin.getLogger().info("[AntiCheat] TriggerBot/AutoClicker flag: " + attacker.getName() + " (" + detail + ", VL " + flags + ")");
        plugin.adminConsole.reportAntiCheatAlertAsync(attacker.getName(), "TriggerBot/AutoClicker", detail, flags >= 3 ? "kick" : "flag", flags);
        if (flags >= 3) {
            plugin.triggerBotFlags.remove(attacker.getUniqueId());
            plugin.getServer().getScheduler().runTask(plugin, () -> {
                if (attacker.isOnline()) {
                    attacker.kick(Component.text(plugin.languages.tr(attacker,
                        "Подозрительная активность (TriggerBot / AutoClicker).",
                        "Suspicious activity (TriggerBot / AutoClicker).")));
                }
            });
        }
    }

    /**
     * Only a player's own exit is an escape. A kick by the server, staff or the anti-cheat is
     * not. A kick the client can provoke at will (packet or command floods, a second login)
     * still counts, or it would be the way out of every lost fight.
     */
    @EventHandler(priority = EventPriority.MONITOR, ignoreCancelled = true)
    public void onKickDuringFight(org.bukkit.event.player.PlayerKickEvent event) {
        if (PvpCombatRules.removedByServer(event.getCause().name())) removedByServer.add(event.getPlayer().getUniqueId());
    }

    @EventHandler(priority = EventPriority.LOW)
    public void onPvpPlayerQuit(PlayerQuitEvent event) {
        Player player = event.getPlayer();
        UUID uuid = player.getUniqueId();
        boolean removed = removedByServer.remove(uuid);
        PvpCombatTag tag = plugin.pvpCombatTags.remove(uuid);
        hidePvpBossBar(player);
        if (tag == null || plugin.pluginShuttingDown) {
            return;
        }
        long rem = PvpCombatRules.remainingMillis(tag.expiresAtMs(), System.currentTimeMillis());
        if (rem <= 0L || player.isDead()) {
            return;
        }
        if (removed) {
            clearOpponentPvpIfSoleTarget(tag.opponentUuid(), uuid,
                "§a⚔ Сервер отключил противника — PvP режим снят.",
                "§a⚔ The server disconnected your opponent — PvP combat ended.");
            plugin.getLogger().info("[PvP] " + player.getName() + " was kicked during a fight: no penalty.");
            return;
        }
        clearOpponentPvpIfSoleTarget(tag.opponentUuid(), uuid,
            "§a⚔ Противник вышел и погиб — PvP режим снят!",
            "§a⚔ Opponent logged out and died — PvP combat ended!");
        plugin.headMoney.leftDuringFight(uuid, tag.opponentUuid());
        player.setHealth(0.0);
        for (Player recipient : plugin.getServer().getOnlinePlayers()) {
            recipient.sendMessage(Component.text(plugin.languages.tr(recipient,
                "§c☠ §f" + player.getName() + " §cвышел из игры во время PvP с §f" + tag.opponentName() + " §cи погиб!",
                "§c☠ §f" + player.getName() + " §clogged out during PvP combat with §f" + tag.opponentName() + " §cand died!")));
        }
    }

    void enforceOpAllowlist() {
        for (org.bukkit.OfflinePlayer op : plugin.getServer().getOperators()) {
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
            player.sendMessage(plugin.languages.tr(player,
                "§cУ вас нет прав изменять статус оператора.",
                "§cYou are not permitted to modify operator status."));
            return;
        }
        if (plugin.staffMode.isStaffCharacter(player) && !plugin.staffMode.isStaffAdmin(player) && StaffMode.isGameModeCommand(event.getMessage())) {
            event.setCancelled(true);
            player.sendMessage(plugin.languages.tr(player,
                "§c[Staff] Служебный персонаж модератора может находиться только в режиме Spectator.",
                "§c[Staff] Moderator staff characters are locked to Spectator mode."));
        }
    }

    @EventHandler(priority = EventPriority.HIGHEST)
    public void onServerCommand(org.bukkit.event.server.ServerCommandEvent event) {
        if (plugin.trustedConsoleDispatch) {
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
            plugin.getLogger().info("[Console][SSH] " + sanitized);
            plugin.getServer().getScheduler().runTaskAsynchronously(plugin, () ->
                plugin.post(plugin.internalBase + "/admin/console/audit", "{\"command\":\"" + LinkBridgePlugin.jsonEscape(sanitized) + "\"}", plugin.requestTimeout));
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
            plugin.hud.notice(player, plugin.languages.tr(player,
                "§c⚔ Команда заблокирована в PvP (" + secs + "с)!",
                "§c⚔ Command blocked during PvP (" + secs + "s)!"));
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
            plugin.hud.notice(player, plugin.languages.tr(player,
                "§c⚔ Элитры отключены в PvP режиме (" + secs + "с)!",
                "§c⚔ Elytra gliding is disabled during PvP (" + secs + "s)!"));
        }
    }

    @EventHandler(priority = EventPriority.HIGHEST, ignoreCancelled = true)
    public void onPvpPortal(PlayerPortalEvent event) {
        Player player = event.getPlayer();
        PvpCombatTag tag = activePvpTag(player.getUniqueId());
        if (tag != null) {
            long secs = PvpCombatRules.remainingSecondsCeil(tag.expiresAtMs(), System.currentTimeMillis());
            event.setCancelled(true);
            plugin.hud.notice(player, plugin.languages.tr(player,
                "§c⚔ Порталы недоступны в PvP режиме (" + secs + "с)!",
                "§c⚔ Portals are disabled during PvP (" + secs + "s)!"));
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
            plugin.hud.notice(player, plugin.languages.tr(player,
                "§c⚔ Эндер-сундук недоступен в PvP режиме (" + secs + "с)!",
                "§c⚔ Ender Chest is disabled during PvP (" + secs + "s)!"));
        }
    }

    void checkAirStuckPlayers() {
        for (Player player : plugin.getServer().getOnlinePlayers()) {
            if (!player.isOnline() || !plugin.isAuthenticated(player) || player.isDead()) {
                plugin.airHoverState.remove(player.getUniqueId());
                continue;
            }
            if (plugin.staffMode.isStaffCharacter(player)
                    || player.getGameMode() == GameMode.CREATIVE
                    || player.getGameMode() == GameMode.SPECTATOR
                    || player.isFlying()
                    || player.getAllowFlight()
                    || player.isInsideVehicle()
                    || player.isInWater()
                    || player.isSwimming()
                    || player.isClimbing()
                    || player.hasPotionEffect(org.bukkit.potion.PotionEffectType.LEVITATION)
                    || player.hasPotionEffect(org.bukkit.potion.PotionEffectType.SLOW_FALLING)
                    || player.getUniqueId().getMostSignificantBits() == 0L
                    || player.getName().startsWith(".")) {
                plugin.airHoverState.remove(player.getUniqueId());
                continue;
            }
            Location loc = player.getLocation();
            if (loc.getWorld() == null || !isSuspendedInAir(loc)) {
                plugin.airHoverState.remove(player.getUniqueId());
                continue;
            }
            UUID uuid = player.getUniqueId();
            double x = loc.getX();
            double y = loc.getY();
            double z = loc.getZ();
            boolean gliding = player.isGliding();
            AirHoverInfo prev = plugin.airHoverState.get(uuid);
            boolean stalled = false;
            if (prev != null) {
                double dy = Math.abs(y - prev.y());
                double dx = x - prev.x();
                double dz = z - prev.z();
                double horizSq = dx * dx + dz * dz;
                stalled = gliding ? (dy < 0.08 && horizSq < 0.04) : (dy < 0.05);
            }
            if (stalled) {
                int count = prev.checks() + 1;
                if (count >= 4) {
                    plugin.airHoverState.remove(uuid);
                    plugin.adminConsole.reportAntiCheatAlertAsync(player.getName(), gliding ? "ElytraFly" : "AirStuck", "hovered 2s in air", "kick", count);
                    player.kick(Component.text(gliding
                        ? plugin.languages.tr(player,
                            "Подозрительная активность (зависание на элитрах / ElytraFly).",
                            "Suspicious activity (elytra hover / ElytraFly).")
                        : plugin.languages.tr(player,
                            "Подозрительная активность (зависание в воздухе / AirStuck).",
                            "Suspicious activity (mid-air hover / AirStuck).")));
                } else {
                    plugin.airHoverState.put(uuid, new AirHoverInfo(x, y, z, count));
                }
            } else {
                plugin.airHoverState.put(uuid, new AirHoverInfo(x, y, z, 1));
            }
        }
    }

    private boolean isSuspendedInAir(Location loc) {
        org.bukkit.World world = loc.getWorld();
        int bx = loc.getBlockX();
        int by = loc.getBlockY();
        int bz = loc.getBlockZ();
        for (int dx = -1; dx <= 1; dx++) {
            for (int dz = -1; dz <= 1; dz++) {
                for (int dy = -1; dy <= 1; dy++) {
                    org.bukkit.block.Block b = world.getBlockAt(bx + dx, by + dy, bz + dz);
                    if (!b.isPassable() || b.isLiquid()) {
                        return false;
                    }
                    org.bukkit.Material type = b.getType();
                    if (type == org.bukkit.Material.COBWEB
                            || type == org.bukkit.Material.HONEY_BLOCK
                            || type == org.bukkit.Material.SLIME_BLOCK
                            || type == org.bukkit.Material.SCAFFOLDING
                            || type == org.bukkit.Material.POWDER_SNOW
                            || type == org.bukkit.Material.LADDER
                            || type == org.bukkit.Material.VINE
                            || type == org.bukkit.Material.TWISTING_VINES
                            || type == org.bukkit.Material.TWISTING_VINES_PLANT
                            || type == org.bukkit.Material.WEEPING_VINES
                            || type == org.bukkit.Material.WEEPING_VINES_PLANT
                            || type == org.bukkit.Material.SWEET_BERRY_BUSH) {
                        return false;
                    }
                }
            }
        }
        return true;
    }

    @EventHandler(priority = EventPriority.HIGH, ignoreCancelled = true)
    public void onXpBottleFastThrow(ProjectileLaunchEvent event) {
        if (!(event.getEntity() instanceof org.bukkit.entity.ThrownExpBottle)) {
            return;
        }
        if (!(event.getEntity().getShooter() instanceof Player player)) {
            return;
        }
        if (player.getGameMode() == GameMode.CREATIVE || plugin.staffMode.isStaffCharacter(player)) {
            return;
        }
        UUID uuid = player.getUniqueId();
        long now = System.currentTimeMillis();
        long last = plugin.lastXpBottleThrowAt.getOrDefault(uuid, 0L);
        java.util.Deque<Long> window = plugin.xpBottleThrowWindow.computeIfAbsent(uuid, k -> new java.util.ArrayDeque<>());
        boolean burst;
        synchronized (window) {
            while (!window.isEmpty() && now - window.peekFirst() > 1_000L) {
                window.pollFirst();
            }
            burst = window.size() >= 7;
            if (!burst && (last == 0L || now - last >= 120L)) {
                window.addLast(now);
            }
        }
        if (burst || (last > 0L && now - last < 120L)) {
            event.setCancelled(true);
            int vl = plugin.xpBottleViolations.merge(uuid, 1, Integer::sum);
            if (vl >= 8) {
                plugin.xpBottleViolations.remove(uuid);
                plugin.adminConsole.reportAntiCheatAlertAsync(player.getName(), "FastThrow", "rapid XP bottles", "kick", vl);
                plugin.getServer().getScheduler().runTask(plugin, () -> {
                    if (player.isOnline()) {
                        player.kick(Component.text(plugin.languages.tr(player,
                            "Подозрительная активность (FastThrow / быстрые пузырьки опыта).",
                            "Suspicious activity (FastThrow / rapid XP bottles).")));
                    }
                });
            } else if (vl == 1 || vl == 4) {
                plugin.hud.sendHudActionBar(player, LinkBridgePlugin.AB_PRIO_DENY, 2000L, plugin.languages.tr(player,
                    "§e[Античит] §7Слишком быстрый бросок пузырьков опыта",
                    "§e[AntiCheat] §7Throwing XP bottles too fast"));
            }
            return;
        }
        plugin.lastXpBottleThrowAt.put(uuid, now);
    }

    @EventHandler(priority = EventPriority.MONITOR, ignoreCancelled = true)
    public void onPvpEnderPearl(ProjectileLaunchEvent event) {
        if (!(event.getEntity() instanceof EnderPearl) || !(event.getEntity().getShooter() instanceof Player shooter)) {
            return;
        }
        if (!isInPvpCombat(shooter)) {
            return;
        }
        plugin.getServer().getScheduler().runTask(plugin, () -> {
            if (shooter.isOnline() && isInPvpCombat(shooter)) {
                shooter.setCooldown(Material.ENDER_PEARL, PvpCombatRules.ENDER_PEARL_COOLDOWN_TICKS);
            }
        });
    }
}
