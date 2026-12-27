package dev.mcpanel.linkbridge;

import java.util.Map;
import java.util.UUID;
import org.bukkit.Color;
import org.bukkit.Sound;
import org.bukkit.Location;
import org.bukkit.Material;
import org.bukkit.Particle;
import org.bukkit.World;
import org.bukkit.block.Block;
import org.bukkit.entity.Player;

/** Random teleports and the warm-up before any teleport. */
final class Teleports {

    private final LinkBridgePlugin plugin;


    Teleports(LinkBridgePlugin plugin) {
        this.plugin = plugin;
    }


    void teleportRandom(Player player, org.bukkit.World world, double minDist, double maxDist, int attemptsLeft) {
        teleportRandom(player, world, minDist, maxDist, 0, Math.max(10, attemptsLeft));
    }

    private void teleportRandom(Player player, org.bukkit.World world, double minDist, double maxDist, int attempt, int maxAttempts) {
        if (!player.isOnline() || attempt >= maxAttempts) {
            if (player.isOnline()) {
                plugin.hud.notice(player, plugin.languages.tr(player,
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
            plugin.getServer().getScheduler().runTask(plugin, () -> {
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
                boolean inPrivate = plugin.privateBlocks.getProtectingBlock(dest) != null;
                if (inPrivate && attempt < 5) {
                    // First 5 attempts strictly avoid private territories.
                    teleportRandom(player, world, minDist, maxDist, attempt + 1, maxAttempts);
                    return;
                }
                if (inPrivate && !SpawnArea.isNaturalSurfaceBlock(mat)) {
                    // Even after 5 attempts, never drop onto a player-built roof/floor/building.
                    teleportRandom(player, world, minDist, maxDist, attempt + 1, maxAttempts);
                    return;
                }
                player.teleport(dest);
                player.playSound(dest, org.bukkit.Sound.ENTITY_ENDERMAN_TELEPORT, 1.0f, 1.0f);
                plugin.hud.notice(player, plugin.languages.tr(player,
                    "§a[RTP] §7Вы телепортированы на §f" + tx + " " + (hy + 1) + " " + tz,
                    "§a[RTP] §7Teleported to §f" + tx + " " + (hy + 1) + " " + tz));
            })
        );
    }

    private void teleportRandomFar(Player player, org.bukkit.World world, int attemptsLeft) {
        teleportRandom(player, world, 1100.0, 4800.0, attemptsLeft);
    }

    void startShrekMouthPortalTask() {
        final org.bukkit.Particle.DustOptions redDust =
                new org.bukkit.Particle.DustOptions(org.bukkit.Color.fromRGB(220, 38, 38), 1.4f);
        final org.bukkit.Particle.DustOptions greenDust =
                new org.bukkit.Particle.DustOptions(org.bukkit.Color.fromRGB(101, 163, 13), 1.4f);

        plugin.getServer().getScheduler().runTaskTimer(plugin, () -> {
            org.bukkit.World overworld = null;
            for (org.bukkit.World w : plugin.getServer().getWorlds()) {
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
                if (plugin.spawnArea.isInShrekMouth(loc)) {
                    Long until = plugin.shrekPortalCooldowns.get(player.getUniqueId());
                    if (until == null || now >= until) {
                        plugin.shrekPortalCooldowns.put(player.getUniqueId(), now + 4000L);
                        if (!checkCombatAndCooldown(player, plugin.rtpCooldownUntil, LinkBridgePlugin.RTP_COOLDOWN_MS, "RTP")) {
                            continue;
                        }
                        plugin.rtpCooldownUntil.put(player.getUniqueId(), now + LinkBridgePlugin.RTP_COOLDOWN_MS);
                        player.playSound(loc, org.bukkit.Sound.ENTITY_ENDERMAN_TELEPORT, 1.0f, 0.7f);
                        player.addPotionEffect(new org.bukkit.potion.PotionEffect(
                                org.bukkit.potion.PotionEffectType.BLINDNESS, 20, 0, false, false, false));
                        player.sendTitle(
                                plugin.languages.tr(player, "§a§lШРЕК ПРОГЛОТИЛ!", "§a§lSHREK SWALLOWED YOU!"),
                                plugin.languages.tr(player, "§cТелепортация в дальние земли...", "§cTeleporting to far lands..."),
                                5, 25, 10);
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

    boolean checkCombatAndCooldown(Player player, java.util.Map<java.util.UUID, Long> map, long defaultMs, String label) {
        java.util.UUID id = player.getUniqueId();
        if (plugin.pvpCombat.isInPvpCombat(player)) {
            plugin.hud.notice(player, plugin.languages.tr(player,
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
            plugin.hud.notice(player, plugin.languages.tr(player,
                "§e[" + label + "] §7Перезарядка! Повторно через §f" + timeStrRu + "§7.",
                "§e[" + label + "] §7Cooldown! Try again in §f" + timeStrEn + "§7."));
            return false;
        }
        return true;
    }

    void startTeleportWarmup(Player player, String targetName, Runnable action) {
        java.util.UUID id = player.getUniqueId();
        org.bukkit.scheduler.BukkitTask prev = plugin.activeWarmups.remove(id);
        if (prev != null) {
            prev.cancel();
        }
        final org.bukkit.Location start = player.getLocation().clone();
        final double startHealth = player.getHealth();
        final int[] secondsLeft = {5};

        final org.bukkit.scheduler.BukkitTask[] holder = new org.bukkit.scheduler.BukkitTask[1];
        holder[0] = plugin.getServer().getScheduler().runTaskTimer(plugin, () -> {
            if (!player.isOnline()) {
                if (holder[0] != null) holder[0].cancel();
                plugin.activeWarmups.remove(id);
                return;
            }
            if (plugin.pvpCombat.isInPvpCombat(player)) {
                plugin.hud.notice(player, plugin.languages.tr(player,
                    "§c[Телепорт] §7Отменено: вы вступили в бой!",
                    "§c[Teleport] §7Cancelled: you entered PvP combat!"));
                if (holder[0] != null) holder[0].cancel();
                plugin.activeWarmups.remove(id);
                return;
            }
            org.bukkit.Location cur = player.getLocation();
            if (cur.getWorld() != start.getWorld()
                    || cur.distanceSquared(start) > 0.04
                    || player.getHealth() < startHealth - 0.01) {
                plugin.hud.notice(player, plugin.languages.tr(player,
                    "§c[Телепорт] §7Отменено: вы сдвинулись или получили урон.",
                    "§c[Teleport] §7Cancelled: you moved or took damage."));
                if (holder[0] != null) holder[0].cancel();
                plugin.activeWarmups.remove(id);
                return;
            }
            if (secondsLeft[0] <= 0) {
                if (holder[0] != null) holder[0].cancel();
                plugin.activeWarmups.remove(id);
                action.run();
                return;
            }
            plugin.hud.sendHudActionBar(player, LinkBridgePlugin.AB_PRIO_CRITICAL, 1500L, plugin.languages.tr(player,
                "§bТелепорт через §e" + secondsLeft[0] + " с§b: §f" + targetName + "§b. Не двигайтесь!",
                "§bTeleport in §e" + secondsLeft[0] + "s§b: §f" + targetName + "§b. Do not move!"));
            secondsLeft[0]--;
        }, 0L, 20L);
        plugin.activeWarmups.put(id, holder[0]);
    }

    void cancelTeleportWarmup(Player player, String reason) {
        org.bukkit.scheduler.BukkitTask task = plugin.activeTeleportWarmups.remove(player.getUniqueId());
        if (task != null) {
            task.cancel();
            plugin.hud.notice(player, plugin.languages.tr(player, "§c[Приват] ", "§c[Private] ") + reason);
            player.playSound(player.getLocation(), Sound.ENTITY_ITEM_BREAK, 1.0f, 0.8f);
        }
    }
}
