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
import org.bukkit.Sound;
import org.bukkit.Chunk;
import org.bukkit.Location;
import org.bukkit.Material;
import org.bukkit.Particle;
import org.bukkit.World;
import org.bukkit.block.Block;
import org.bukkit.block.BlockFace;
import org.bukkit.block.data.Bisected;
import org.bukkit.block.data.Directional;
import org.bukkit.block.data.type.Bed;
import org.bukkit.block.data.type.Door;
import org.bukkit.entity.Entity;
import org.bukkit.entity.Player;
import org.bukkit.event.EventHandler;
import org.bukkit.event.EventPriority;
import org.bukkit.event.Listener;
import org.bukkit.event.entity.EntityDamageEvent;
import org.bukkit.event.player.PlayerDropItemEvent;
import org.bukkit.inventory.Inventory;
import org.bukkit.inventory.InventoryHolder;
import org.bukkit.inventory.ItemStack;

/** Raids: breach charges, walls that grow back, territory alerts. */
final class Raids implements Listener {

    private final LinkBridgePlugin plugin;

    private final Set<Block> raidClearedBlocks = new java.util.LinkedHashSet<>();

    Raids(LinkBridgePlugin plugin) {
        this.plugin = plugin;
    }


    static boolean isProtectedContainerOrCoreMaterial(Material type) {
        return type != null && PrivateRules.isProtectedContainerOrCore(type.name());
    }

    private void recordBreachedBlockWithPartners(ActiveBreach breach, Block b, boolean clearBlock) {
        recordBreachedBlockWithPartners(breach, b, clearBlock, false);
    }

    /**
     * Removes a block during a raid explosion. No block event fires for it, so
     * Orebfuscator would keep showing fake ores on the opened wall; everything
     * cleared in this tick is handed to it once, on the next tick.
     */
    void clearRaidBlock(Block block) {
        block.setType(Material.AIR, false);
        if (!plugin.isEnabled()) return;
        if (raidClearedBlocks.isEmpty()) {
            plugin.getServer().getScheduler().runTask(plugin, this::revealRaidWalls);
        }
        raidClearedBlocks.add(block);
    }

    private void revealRaidWalls() {
        Map<World, List<Block>> byWorld = new HashMap<>();
        for (Block block : raidClearedBlocks) {
            byWorld.computeIfAbsent(block.getWorld(), w -> new ArrayList<>()).add(block);
        }
        raidClearedBlocks.clear();
        for (List<Block> blocks : byWorld.values()) {
            try {
                OrebfuscatorBridge.reveal(plugin.getServer().getServicesManager(), blocks);
            } catch (ReflectiveOperationException | RuntimeException e) {
                plugin.getLogger().log(java.util.logging.Level.WARNING, "Could not refresh raid walls through Orebfuscator", e);
            }
        }
    }

    void recordBreachedBlockWithPartners(ActiveBreach breach, Block b, boolean clearBlock, boolean includeContainers) {
        if (breach == null || b == null) return;
        Material type = b.getType();
        if (type.isAir() || type == Material.CAVE_AIR || type == Material.VOID_AIR) return;
        if (plugin.privateBlocks.getPlacedCoreAt(b.getLocation()) != null || PrivateRules.isIndestructibleCoreMaterial(type.name())) return;
        if (!includeContainers && isProtectedContainerOrCoreMaterial(type)) return;

        org.bukkit.block.data.BlockData data = b.getBlockData().clone();
        String key = plugin.privateBlocks.blockKey(b.getLocation());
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
                clearRaidBlock(b);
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
            clearRaidBlock(b);
        }
    }

    void explodeRaidContainer(ActiveBreach breach, Block b) {
        if (breach == null || b == null) return;
        Material type = b.getType();
        if (type.isAir() || type == Material.CAVE_AIR || type == Material.VOID_AIR) return;
        if (plugin.privateBlocks.getPlacedCoreAt(b.getLocation()) != null || PrivateRules.isIndestructibleCoreMaterial(type.name())) return;

        String key = plugin.privateBlocks.blockKey(b.getLocation());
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
            clearRaidBlock(b);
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
        if (entityUuid == null || plugin.activeBreaches.isEmpty()) return false;
        for (ActiveBreach breach : plugin.activeBreaches.values()) {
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
        PlacedPrivateBlock pb = plugin.privateBlocks.getProtectingBlock(loc);
        if (pb == null) return;
        ActiveBreach breach = plugin.activeBreaches.get(pb.id);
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

    void detonateBreachCharge(PrimedCharge pc) {
        Location center = pc.location;
        World world = center.getWorld();
        if (world == null) return;

        world.spawnParticle(Particle.EXPLOSION_EMITTER, center, 1);
        world.playSound(center, Sound.ENTITY_GENERIC_EXPLODE, 2.0f, 0.8f);

        long expiresAt = System.currentTimeMillis() + RaidRules.BREACH_DURATION_SECONDS * 1000L;
        ActiveBreach existing = plugin.activeBreaches.get(pc.zoneId);
        ActiveBreach breach;
        if (existing != null) {
            existing.expiresAtMs = Math.max(existing.expiresAtMs, expiresAt);
            breach = existing;
        } else {
            breach = new ActiveBreach(pc.zoneId, expiresAt);
            plugin.activeBreaches.put(pc.zoneId, breach);
        }

        int radius = RaidRules.BREACH_RADIUS;
        int cx = center.getBlockX();
        int cy = center.getBlockY();
        int cz = center.getBlockZ();

        for (int dx = -radius; dx <= radius; dx++) {
            for (int dy = -radius; dy <= radius; dy++) {
                for (int dz = -radius; dz <= radius; dz++) {
                    if (dx * dx + dy * dy + dz * dz > radius * radius) continue;
                    if (plugin.spawnArea.isInSpawnZone(world, cx + dx, cz + dz)) continue;
                    Block b = world.getBlockAt(cx + dx, cy + dy, cz + dz);
                    if (PrivateRules.isRaidLootContainer(b.getType().name())) {
                        explodeRaidContainer(breach, b);
                    } else {
                        recordBreachedBlockWithPartners(breach, b, true);
                    }
                }
            }
        }

        Player planter = plugin.getServer().getPlayer(pc.planterUuid);
        if (planter != null && planter.isOnline()) {
            planter.sendMessage(plugin.languages.tr(planter,
                "§a§l[Рейд] Прорыв выполнен! У вас есть 5 минут, чтобы залутать сундуки до автовосстановления!",
                "§a§l[Raid] Zone breached! You have 5 minutes to raid containers before auto-reconstruction!"));
            planter.playSound(planter.getLocation(), Sound.ENTITY_ENDER_DRAGON_GROWL, 1.0f, 1.2f);
        }

        PlacedPrivateBlock pb = plugin.privateBlocks.getPlacedBlockById(pc.zoneId);
        if (pb != null) {
            reportTerritoryAlertAsync(pb.ownerUuid, "breach", "Base Breached!",
                String.format(Locale.ROOT, "Your base at (%d, %d, %d) was breached by %s! Containers are vulnerable for 5 minutes!", pb.x, pb.y, pb.z, pc.planterName),
                pb.blockIndex, pb.world, pb.x, pb.y, pb.z, pc.planterName);
            Player owner = plugin.getServer().getPlayer(pb.ownerUuid);
            if (owner != null && owner.isOnline()) {
                owner.sendMessage(plugin.languages.isEnglish(owner)
                    ? String.format(Locale.ROOT, "§4§l[RAID ALERT] §cYour base was breached by %s! Containers are vulnerable for 5 minutes!", pc.planterName)
                    : String.format(Locale.ROOT, "§4§l[ТРЕВОГА РЕЙДА] §cВаш приват прорвал игрок %s! Сундуки уязвимы 5 минут!", pc.planterName));
                owner.playSound(owner.getLocation(), Sound.ENTITY_WITHER_SPAWN, 1.0f, 1.0f);
            }
            for (UUID memberUuid : pb.members) {
                reportTerritoryAlertAsync(memberUuid, "breach", "Team Base Breached!",
                    String.format(Locale.ROOT, "Your team base at (%d, %d, %d) was breached by %s! Containers are vulnerable for 5 minutes!", pb.x, pb.y, pb.z, pc.planterName),
                    pb.blockIndex, pb.world, pb.x, pb.y, pb.z, pc.planterName);
                Player member = plugin.getServer().getPlayer(memberUuid);
                if (member != null && member.isOnline()) {
                    member.sendMessage(plugin.languages.isEnglish(member)
                        ? String.format(Locale.ROOT, "§4§l[RAID ALERT] §cYour team base was breached by %s! Containers are vulnerable for 5 minutes!", pc.planterName)
                        : String.format(Locale.ROOT, "§4§l[ТРЕВОГА РЕЙДА] §cПриват команды прорвал игрок %s! Сундуки уязвимы 5 минут!", pc.planterName));
                }
            }
        }
        updateRaidBossBar(breach, System.currentTimeMillis());
    }

    void refreshRaidBossBarsForPlayerNextTick(Player player) {
        if (player == null || plugin.activeBreaches.isEmpty()) return;
        plugin.getServer().getScheduler().runTask(plugin, () -> {
            if (!player.isOnline() || plugin.activeBreaches.isEmpty()) return;
            long now = System.currentTimeMillis();
            for (ActiveBreach breach : plugin.activeBreaches.values()) {
                if (now < breach.expiresAtMs) {
                    updateRaidBossBar(breach, now);
                }
            }
        });
    }

    void updateRaidBossBar(ActiveBreach breach, long now) {
        if (breach == null) return;
        long leftSeconds = Math.max(0L, (breach.expiresAtMs - now + 999L) / 1000L);
        float progress = Math.max(0.0f, Math.min(1.0f, (float) leftSeconds / (float) RaidRules.BREACH_DURATION_SECONDS));
        PlacedPrivateBlock pb = plugin.privateBlocks.getPlacedBlockById(breach.coreKey);
        String ownerName = pb != null ? pb.ownerName : "Base";
        String duration = ExpeditionRules.formatDuration(leftSeconds);
        breach.raidBossBar.progress(progress);
        breach.raidBossBar.name(Component.text("§c§l⚔ РЕЙД ПРИВАТА §f" + ownerName + " §7• §e" + duration));
        breach.raidBossBarEn.progress(progress);
        breach.raidBossBarEn.name(Component.text("§c§l⚔ BASE RAID §f" + ownerName + " §7• §e" + duration));

        Set<UUID> eligible = new HashSet<>();
        if (pb != null) {
            for (Player p : plugin.getServer().getOnlinePlayers()) {
                boolean nearZone = false;
                if (p.getWorld().getName().equals(pb.world)) {
                    int px = p.getLocation().getBlockX();
                    int pz = p.getLocation().getBlockZ();
                    if (PrivateRules.isInside(px, pz, pb.x, pb.z, pb.effectiveRadius() + 24)) {
                        nearZone = true;
                    } else if (pb.clusterCoreCount > 1 && pb.clusterPrimary != null) {
                        for (PlacedPrivateBlock core : plugin.placedPrivateBlocks.values()) {
                            if (core.clusterPrimary == pb.clusterPrimary && core.world.equals(pb.world)
                                && PrivateRules.isInside(px, pz, core.x, core.z, core.radius + 24)) {
                                nearZone = true;
                                break;
                            }
                        }
                    }
                }
                if (plugin.clans.canAccessZone(p.getUniqueId(), pb) || nearZone) {
                    UUID pid = p.getUniqueId();
                    eligible.add(pid);
                    boolean wantsEn = plugin.languages.isEnglish(p);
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
                Player p = plugin.getServer().getPlayer(u);
                if (p != null && p.isOnline()) {
                    p.hideBossBar(Boolean.TRUE.equals(wasEn) ? breach.raidBossBarEn : breach.raidBossBar);
                }
            }
        }
    }

    private void hideRaidBossBar(ActiveBreach breach) {
        if (breach == null) return;
        for (UUID u : breach.bossBarViewers) {
            Player p = plugin.getServer().getPlayer(u);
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

    void reconstructBreachedZone(ActiveBreach breach) {
        reconstructBreachedZone(breach, false);
    }

    void reconstructBreachedZone(ActiveBreach breach, boolean shutdown) {
        if (breach == null) return;
        hideRaidBossBar(breach);

        World world = null;
        Location center = null;

        // Pass 0a: remove any un-ignited Raid TNT placed inside this zone
        var tntIt = plugin.activeRaidTntBlocks.entrySet().iterator();
        while (tntIt.hasNext()) {
            var entry = tntIt.next();
            if (breach.coreKey.equals(entry.getValue())) {
                tntIt.remove();
                String[] parts = entry.getKey().split(":");
                if (parts.length == 4) {
                    World tw = plugin.getServer().getWorld(parts[0]);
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

        List<Location> touched = new ArrayList<>(breach.raiderPlacedBlocks.values());
        for (BreachedBlock bb : breach.restoredBlocksByKey.values()) touched.add(bb.location);

        // Pass 0b: remove all temporary blocks/liquids placed or formed during the raid
        for (Location rLoc : breach.raiderPlacedBlocks.values()) {
            if (rLoc == null || rLoc.getWorld() == null) continue;
            if (world == null) world = rLoc.getWorld();
            if (center == null) center = rLoc;
            Block rb = rLoc.getBlock();
            if (PrivateRules.isIndestructibleCoreMaterial(rb.getType().name()) || plugin.privateBlocks.getPlacedCoreAt(rLoc) != null) {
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
                if (PrivateRules.isIndestructibleCoreMaterial(current.getType().name()) || plugin.privateBlocks.getPlacedCoreAt(bb.location) != null) {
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
                Entity ent = plugin.getServer().getEntity(td.entityUuid);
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
                World cw = plugin.getServer().getWorld(parts[0]);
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

        // After the breach is over, so that water outside the zone cannot run back in.
        if (shutdown || !plugin.isEnabled()) settleLiquids(touched);
        else plugin.getServer().getScheduler().runTask(plugin, () -> settleLiquids(touched));

        // Pass 3: evacuate raiders outside perimeter and lift any suffocating zone members
        PlacedPrivateBlock pb = plugin.privateBlocks.getPlacedBlockById(breach.coreKey);
        if (!shutdown) {
            World targetWorld = (pb != null) ? plugin.getServer().getWorld(pb.world) : world;
            if (pb != null && targetWorld != null) {
                for (Player p : targetWorld.getPlayers()) {
                    if (!p.isOnline() || p.isDead()) continue;
                    Location ploc = p.getLocation();
                    if (!plugin.coreMenu.isInsideAnyClusterCore(ploc.getBlockX(), ploc.getBlockZ(), pb)) {
                        continue;
                    }
                    if (!plugin.clans.canAccessZone(p.getUniqueId(), pb)) {
                        int[] outXZ = PrivateRules.nearestOutsidePoint(ploc.getBlockX(), ploc.getBlockZ(), pb.x, pb.z, pb.effectiveRadius(), 2);
                        Location safeOut = findSafeStandingLocation(targetWorld, outXZ[0], ploc.getBlockY(), outXZ[1], ploc.getYaw(), ploc.getPitch());
                        p.teleport(safeOut);
                        p.playSound(safeOut, Sound.ENTITY_ENDERMAN_TELEPORT, 0.8f, 1.1f);
                        p.sendMessage(plugin.languages.tr(p,
                            "§e[Рейд] Время рейда вышло — приват восстановлен, вы перенесены за его пределы.",
                            "§e[Raid] Raid expired — base reconstructed and you were moved outside the perimeter."));
                    } else if (isSuffocatingLocation(ploc)) {
                        Location safeUp = findSafeStandingLocation(targetWorld, ploc.getBlockX(), ploc.getBlockY(), ploc.getBlockZ(), ploc.getYaw(), ploc.getPitch());
                        p.teleport(safeUp);
                        p.sendMessage(plugin.languages.tr(p,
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
                Player owner = plugin.getServer().getPlayer(pb.ownerUuid);
                if (owner != null && owner.isOnline()) {
                    owner.sendMessage(plugin.languages.tr(owner,
                        "§a§l[Рейд] Рейд завершён — все разрушенные блоки привата полностью восстановлены!",
                        "§a§l[Raid] Base breach expired. All blocks have been 100% auto-reconstructed!"));
                }
                for (UUID memberUuid : pb.members) {
                    Player member = plugin.getServer().getPlayer(memberUuid);
                    if (member != null && member.isOnline()) {
                        member.sendMessage(plugin.languages.tr(member,
                            "§a§l[Рейд] Рейд завершён — все разрушенные блоки привата полностью восстановлены!",
                            "§a§l[Raid] Base breach expired. All blocks have been 100% auto-reconstructed!"));
                    }
                }
            }
        }
    }

    /**
     * The clean-up above changes blocks without telling their neighbours. Liquid next to
     * them would hang in the air until somebody touches it, so it is told to flow or drain.
     */
    private void settleLiquids(List<Location> touched) {
        Set<Block> liquids = new java.util.LinkedHashSet<>();
        for (Location loc : touched) {
            if (loc == null || loc.getWorld() == null) continue;
            Block block = loc.getBlock();
            if (block.isLiquid()) liquids.add(block);
            for (BlockFace face : new BlockFace[] { BlockFace.UP, BlockFace.DOWN, BlockFace.NORTH, BlockFace.SOUTH, BlockFace.EAST, BlockFace.WEST }) {
                Block near = block.getRelative(face);
                if (near.isLiquid()) liquids.add(near);
            }
        }
        for (Block block : liquids) {
            if (block.isLiquid()) block.fluidTick();
        }
    }

    private void reportTerritoryAlertAsync(UUID uuid, String kind, String title, String message, int blockIndex, String world, int x, int y, int z, String actor) {
        if (plugin.internalBase == null || plugin.internalBase.isBlank() || plugin.serviceToken == null || plugin.serviceToken.isBlank()) return;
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
        plugin.getServer().getScheduler().runTaskAsynchronously(plugin, () -> {
            try {
                plugin.post(plugin.internalBase + "/territory/alert", body.toString(), plugin.requestTimeout);
            } catch (Exception e) {
                plugin.getLogger().warning("Failed to report territory alert: " + e.getMessage());
            }
        });
    }
}
