package dev.mcpanel.linkbridge;

import java.util.ArrayList;
import java.util.HashMap;
import java.util.HashSet;
import java.util.List;
import java.util.Locale;
import java.util.Map;
import java.util.Set;
import java.util.UUID;
import net.kyori.adventure.text.Component;
import org.bukkit.Color;
import org.bukkit.Sound;
import org.bukkit.Chunk;
import org.bukkit.Location;
import org.bukkit.Material;
import org.bukkit.NamespacedKey;
import org.bukkit.Particle;
import org.bukkit.World;
import org.bukkit.entity.Player;
import org.bukkit.inventory.ItemStack;

/** Protection cores: where they stand, clusters and syncing with the panel. */
final class PrivateBlocks {

    private final LinkBridgePlugin plugin;

    private volatile int lastLoggedPrivateBlockCount = -1;

    PrivateBlocks(LinkBridgePlugin plugin) {
        this.plugin = plugin;
    }


    void initializePrivateAndMining() {
        plugin.creeperTriggerKey = new NamespacedKey(plugin, "creeper_trigger");
        plugin.raidTntKey = new NamespacedKey(plugin, "raid_tnt");
        plugin.breachZoneKey = new NamespacedKey(plugin, "breach_zone");
        if (plugin.getCommand("ps") != null) {
            plugin.getCommand("ps").setExecutor(plugin);
            plugin.getCommand("ps").setTabCompleter((sender, cmd, alias, args) -> {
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
        if (plugin.getCommand("home") != null) {
            plugin.getCommand("home").setExecutor(plugin);
            plugin.getCommand("home").setTabCompleter((sender, cmd, alias, args) -> {
                if (args.length == 1) {
                    return List.of("1", "2", "3").stream()
                        .filter(s -> s.startsWith(args[0])).toList();
                }
                return List.of();
            });
        }
        loadAllPlacedPrivateBlocks();
        if (plugin.getCommand("raid") != null) {
            plugin.getCommand("raid").setExecutor(plugin);
            plugin.getCommand("raid").setTabCompleter((sender, cmd, alias, args) -> {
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
        if (plugin.getCommand("mine") != null) {
            plugin.getCommand("mine").setExecutor(plugin);
            plugin.getCommand("mine").setTabCompleter((sender, cmd, alias, args) -> {
                if (args.length == 1) {
                    return List.of("enter", "time", "leave", "shop").stream()
                        .filter(s -> s.startsWith(args[0].toLowerCase(Locale.ROOT))).toList();
                }
                return List.of();
            });
        }
        if (plugin.getCommand("minershop") != null) {
            plugin.getCommand("minershop").setExecutor(plugin);
            plugin.getCommand("minershop").setTabCompleter((sender, cmd, alias, args) -> {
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
            World mineWorld = plugin.getServer().getWorld("mine_world");
            if (mineWorld == null) {
                var creator = new org.bukkit.WorldCreator("mine_world");
                creator.environment(World.Environment.NORMAL);
                mineWorld = creator.createWorld();
            }
            if (mineWorld != null) {
                mineWorld.setGameRule(org.bukkit.GameRules.SPAWN_MOBS, true);
                plugin.mining.getSafeCaveSpawn(mineWorld);
                for (Chunk c : mineWorld.getLoadedChunks()) {
                    plugin.mining.sanitizeMineChunk(c);
                }
            }
        } catch (Exception error) {
            plugin.getLogger().warning("Could not initialize mine_world: " + error.getMessage());
        }

        plugin.getServer().getScheduler().runTaskTimer(plugin, () -> {
            long now = System.currentTimeMillis();

            // 1. Expedition timer
            for (var entry : plugin.activeMineExpeditions.entrySet()) {
                UUID u = entry.getKey();
                long expires = entry.getValue();
                Player p = plugin.getServer().getPlayer(u);
                if (p == null || !p.isOnline()) {
                    plugin.activeMineExpeditions.remove(u);
                    var b = plugin.expeditionBossBars.remove(u);
                    continue;
                }
                long leftSeconds = (expires - now) / 1000L;
                if (leftSeconds <= 0) {
                    plugin.mining.endMineExpedition(p, plugin.languages.tr(p,
                        "Время вылазки истекло! Вы возвращены на поверхность.",
                        "Expedition time expired! You have been returned to the surface."));
                } else {
                    var bar = plugin.expeditionBossBars.get(u);
                    if (bar != null) {
                        float progress = Math.max(0.0f, Math.min(1.0f, (float) leftSeconds / 300.0f));
                        bar.progress(progress);
                        bar.name(Component.text(plugin.languages.tr(p,
                            "⏳ [Вылазка в шахту] Осталось: " + ExpeditionRules.formatDuration(leftSeconds),
                            "⏳ [Mine Expedition] " + ExpeditionRules.formatDuration(leftSeconds) + " remaining")));
                    }
                }
            }

            // 2. Ore regeneration
            var it = plugin.regeneratingNodes.entrySet().iterator();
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
                plugin.pvpCombat.enforceOpAllowlist();
            }
            for (var pb : plugin.placedPrivateBlocks.values()) {
                if (!pb.placed) continue;
                if (pb.isClusterPrimary && pb.totalFuelSeconds() > 0) {
                    int prevTier = pb.fuelTier;
                    pb.tickSecond();
                    if (pb.fuelTier != prevTier) {
                        syncPrivateBurnDeltaAsync(pb);
                        Player owner = plugin.getServer().getPlayer(pb.ownerUuid);
                        if (owner != null && owner.isOnline()) {
                            owner.sendMessage(plugin.languages.isEnglish(owner)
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
            for (Map.Entry<UUID, PlacedPrivateBlock> entry : plugin.activeCoreGuis.entrySet()) {
                Player p = plugin.getServer().getPlayer(entry.getKey());
                if (p != null && p.isOnline()) {
                    var top = p.getOpenInventory().getTopInventory();
                    plugin.coreMenu.updateCoreGuiItems(p, top, entry.getValue().effectivePrimary());
                }
            }

            // 4. Primed Breach Charges
            for (PrimedCharge pc : plugin.primedCharges) {
                pc.ticksRemaining--;
                Location loc = pc.location;
                if (loc.getWorld() != null) {
                    loc.getWorld().spawnParticle(Particle.DUST, loc.clone().add(0, 0.5, 0), 6,
                        new Particle.DustOptions(Color.RED, 1.5f));
                    float pitch = 0.5f + (RaidRules.FUSE_SECONDS - Math.max(0, pc.ticksRemaining)) * 0.15f;
                    loc.getWorld().playSound(loc, Sound.BLOCK_NOTE_BLOCK_HAT, 1.0f, pitch);
                }
                if (pc.ticksRemaining <= 0) {
                    plugin.primedCharges.remove(pc);
                    plugin.raids.detonateBreachCharge(pc);
                }
            }

            // 5. Active Breaches auto-reconstruction & BossBar countdown
            var abIt = plugin.activeBreaches.entrySet().iterator();
            while (abIt.hasNext()) {
                var entry = abIt.next();
                ActiveBreach breach = entry.getValue();
                if (now >= breach.expiresAtMs) {
                    plugin.raids.reconstructBreachedZone(breach);
                    abIt.remove();
                } else {
                    plugin.raids.updateRaidBossBar(breach, now);
                }
            }
        }, 20L, 20L);
    }

    String blockKey(Location loc) {
        return loc.getWorld().getName() + ":" + loc.getBlockX() + ":" + loc.getBlockY() + ":" + loc.getBlockZ();
    }

    PlacedPrivateBlock getPlacedCoreAt(Location loc) {
        return plugin.placedPrivateBlocks.get(blockKey(loc));
    }

    PlacedPrivateBlock getProtectingBlock(Location loc) {
        if (loc == null || loc.getWorld() == null) return null;
        // The spawn belongs to nobody, however far fuel stretches a zone.
        if (plugin.spawnArea.isInSpawnZone(loc.getWorld(), loc.getBlockX(), loc.getBlockZ())) return null;
        return PrivateClusterRules.resolveProtectingBlock(
            plugin.placedPrivateBlocks.values(),
            loc.getWorld().getName(),
            loc.getBlockX(),
            loc.getBlockZ(),
            plugin.clans::isSameClan
        );
    }

    private PlacedPrivateBlock findSameOwnerCoreAtPlacement(UUID ownerUuid, Location loc) {
        if (ownerUuid == null || loc == null || loc.getWorld() == null) return null;
        String world = loc.getWorld().getName();
        int x = loc.getBlockX();
        int z = loc.getBlockZ();
        for (PlacedPrivateBlock pb : plugin.placedPrivateBlocks.values()) {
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

    PlacedPrivateBlock findForeignOverlapAtPlacement(UUID placerUuid, Location loc, int plannedRadius) {
        if (placerUuid == null || loc == null || loc.getWorld() == null) return null;
        String world = loc.getWorld().getName();
        int x = loc.getBlockX();
        int z = loc.getBlockZ();
        for (PlacedPrivateBlock other : plugin.placedPrivateBlocks.values()) {
            if (!other.placed || !other.world.equals(world)) continue;
            if (other.ownerUuid.equals(placerUuid) || plugin.clans.isSameClan(placerUuid, other.ownerUuid)) continue;
            int otherRange = other.effectiveFuelSeconds() > 0 ? Math.max(8, other.effectiveRadius()) : 8;
            if (PrivateRules.zonesOverlap(x, z, Math.max(8, plannedRadius), other.x, other.z, otherRange)) {
                return other.effectivePrimary();
            }
        }
        return null;
    }

    List<PlacedPrivateBlock> recomputePrivateClusters() {
        return PrivateClusterRules.recomputeClusters(plugin.placedPrivateBlocks.values());
    }

    void dismantlePrivateCore(Player player, PlacedPrivateBlock core, Location loc) {
        if (core == null || loc == null) return;
        flushPendingBurnIfAny(core.effectivePrimary());
        core.mutationGen.incrementAndGet();
        PlacedPrivateBlock nextPrimary = PrivateClusterRules.preparePrimaryDismantle(core, plugin.placedPrivateBlocks.values());
        plugin.placedPrivateBlocks.remove(blockKey(loc));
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
        var leftovers = player.getInventory().addItem(plugin.customItems.createProtectionCoreItem(core.blockIndex, player.getUniqueId(), player.getName(), plugin.languages.getPlayerLang(player)));
        if (!leftovers.isEmpty()) {
            for (ItemStack leftover : leftovers.values()) {
                loc.getWorld().dropItemNaturally(loc.clone().add(0.5, 0.5, 0.5), leftover);
            }
        }
        player.sendMessage(plugin.languages.tr(player,
            "§a[Приват] Ядро привата снято и возвращено в инвентарь.",
            "§a[Private] Protection core dismantled and returned to inventory."));
    }

    void updateOwnedMetaFromBlock(PlacedPrivateBlock pb) {
        if (pb == null || pb.ownerUuid == null) return;
        plugin.ownedPrivateBlocks.put(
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
        plugin.getServer().getScheduler().runTaskAsynchronously(plugin, () -> {
            var resp = plugin.post(plugin.internalBase + "/private/sync", payload, plugin.requestTimeout);
            if (resp == null || resp.statusCode() < 200 || resp.statusCode() >= 300) {
                plugin.getServer().getScheduler().runTask(plugin, () -> {
                    if (pb.placed) {
                        pb.pendingBurnT1 += d1;
                        pb.pendingBurnT2 += d2;
                        pb.pendingBurnT3 += d3;
                        pb.pendingBurnT4 += d4;
                    }
                });
            }
            plugin.webMap.updateBlueMapMarkers();
        });
    }

    void syncPrivateFuelDeltaAsync(PlacedPrivateBlock pb, int tier, long signedDeltaSeconds) {
        pb.mutationGen.incrementAndGet();
        pb.lastSyncedDbFuel = pb.fuelSeconds;
        var body = basePrivateSyncPayload(pb, "fuel_delta");
        body.addProperty("delta_tier_1_seconds", tier == 1 ? signedDeltaSeconds : 0L);
        body.addProperty("delta_tier_2_seconds", tier == 2 ? signedDeltaSeconds : 0L);
        body.addProperty("delta_tier_3_seconds", tier == 3 ? signedDeltaSeconds : 0L);
        body.addProperty("delta_tier_4_seconds", tier == 4 ? signedDeltaSeconds : 0L);
        String payload = body.toString();
        plugin.getServer().getScheduler().runTaskAsynchronously(plugin, () -> {
            plugin.post(plugin.internalBase + "/private/sync", payload, plugin.requestTimeout);
            plugin.webMap.updateBlueMapMarkers();
        });
    }

    void syncPrivateMembersAsync(PlacedPrivateBlock pb) {
        pb.mutationGen.incrementAndGet();
        var body = basePrivateSyncPayload(pb, "members");
        String payload = body.toString();
        plugin.getServer().getScheduler().runTaskAsynchronously(plugin, () -> {
            plugin.post(plugin.internalBase + "/private/sync", payload, plugin.requestTimeout);
        });
    }

    void syncPrivatePlacementAsync(PlacedPrivateBlock pb, String mode) {
        pb.mutationGen.incrementAndGet();
        pb.lastSyncedDbFuel = pb.fuelSeconds;
        var body = basePrivateSyncPayload(pb, mode);
        String payload = body.toString();
        plugin.getServer().getScheduler().runTaskAsynchronously(plugin, () -> {
            plugin.post(plugin.internalBase + "/private/sync", payload, plugin.requestTimeout);
            plugin.webMap.updateBlueMapMarkers();
        });
    }

    private void syncPrivateBlockAsync(PlacedPrivateBlock pb) {
        pb.mutationGen.incrementAndGet();
        pb.lastSyncedDbFuel = pb.fuelSeconds;
        var body = basePrivateSyncPayload(pb, "full");
        plugin.getServer().getScheduler().runTaskAsynchronously(plugin, () -> {
            plugin.post(plugin.internalBase + "/private/sync", body.toString(), plugin.requestTimeout);
            plugin.webMap.updateBlueMapMarkers();
        });
    }

    PlacedPrivateBlock getPlacedBlockByUserAndIndex(UUID ownerUuid, int blockIndex) {
        for (PlacedPrivateBlock pb : plugin.placedPrivateBlocks.values()) {
            if (pb.ownerUuid.equals(ownerUuid) && pb.blockIndex == blockIndex && pb.placed) {
                return pb;
            }
        }
        return null;
    }

    PlacedPrivateBlock getPlacedBlockById(String id) {
        if (id == null) return null;
        for (PlacedPrivateBlock pb : plugin.placedPrivateBlocks.values()) {
            if (id.equals(pb.id)) return pb;
        }
        return null;
    }

    boolean hasCoreItemInInventory(Player player, int blockIndex) {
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
        int idx = plugin.customItems.getProtectionCoreIndex(item);
        if (idx != blockIndex) return false;
        UUID owner = plugin.customItems.getProtectionCoreOwner(item);
        return owner == null || owner.equals(playerUuid);
    }

    void loadAllPlacedPrivateBlocks() {
        if (plugin.serviceToken.isBlank() || plugin.serviceToken.contains("${")) return;
        Map<String, Long> genSnapshot = new HashMap<>();
        for (Map.Entry<String, PlacedPrivateBlock> entry : plugin.placedPrivateBlocks.entrySet()) {
            genSnapshot.put(entry.getKey(), entry.getValue().mutationGen.get());
        }
        plugin.getServer().getScheduler().runTaskAsynchronously(plugin, () -> {
            var response = plugin.get(plugin.internalBase + "/private/list?all=true", plugin.requestTimeout);
            if (response != null && response.statusCode() == 200) {
                try {
                    var array = com.google.gson.JsonParser.parseString(response.body()).getAsJsonArray();
                    plugin.getServer().getScheduler().runTask(plugin, () -> {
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
                            PlacedPrivateBlock existing = plugin.placedPrivateBlocks.get(key);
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
                                plugin.placedPrivateBlocks.put(key, pb);
                            }
                            loaded++;
                        }

                        var it = plugin.placedPrivateBlocks.entrySet().iterator();
                        while (it.hasNext()) {
                            var entry = it.next();
                            if (!seenPlacedKeys.contains(entry.getKey())) {
                                Long snapGen = genSnapshot.get(entry.getKey());
                                if (snapGen != null && entry.getValue().mutationGen.get() == snapGen.longValue()) {
                                    it.remove();
                                }
                            }
                        }

                        plugin.ownedPrivateBlocks.clear();
                        plugin.ownedPrivateBlocks.putAll(nextOwned);
                        plugin.privateOwnershipLoaded = true;

                        recomputePrivateClusters();
                        if (loaded != lastLoggedPrivateBlockCount) {
                            lastLoggedPrivateBlockCount = loaded;
                            plugin.getLogger().info("[Private] Loaded " + loaded + " active placed private block(s) from database.");
                        }
                        plugin.webMap.updateBlueMapMarkers();
                    });
                } catch (Exception e) {
                    plugin.getLogger().warning("[Private] Could not parse placed private blocks: " + e.getMessage());
                }
            }
        });
    }
}
