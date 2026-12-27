package dev.mcpanel.linkbridge;

import java.util.ArrayList;
import java.util.List;
import java.util.Locale;
import java.util.Set;
import java.util.UUID;
import net.kyori.adventure.text.Component;
import org.bukkit.GameMode;
import org.bukkit.Sound;
import org.bukkit.Location;
import org.bukkit.Material;
import org.bukkit.NamespacedKey;
import org.bukkit.Particle;
import org.bukkit.World;
import org.bukkit.block.Block;
import org.bukkit.block.BlockFace;
import org.bukkit.block.data.Bisected;
import org.bukkit.block.data.Directional;
import org.bukkit.block.data.type.Bed;
import org.bukkit.block.data.type.Door;
import org.bukkit.event.player.PlayerInteractEvent;
import org.bukkit.entity.ArmorStand;
import org.bukkit.entity.Creeper;
import org.bukkit.entity.Entity;
import org.bukkit.entity.ItemFrame;
import org.bukkit.entity.Player;
import org.bukkit.entity.Projectile;
import org.bukkit.entity.TNTPrimed;
import org.bukkit.event.EventHandler;
import org.bukkit.event.EventPriority;
import org.bukkit.event.Listener;
import org.bukkit.event.block.BlockBreakEvent;
import org.bukkit.event.block.BlockBurnEvent;
import org.bukkit.event.block.BlockDispenseEvent;
import org.bukkit.event.block.BlockExplodeEvent;
import org.bukkit.event.block.BlockFromToEvent;
import org.bukkit.event.block.BlockIgniteEvent;
import org.bukkit.event.block.BlockPlaceEvent;
import org.bukkit.event.block.TNTPrimeEvent;
import org.bukkit.event.entity.EntityChangeBlockEvent;
import org.bukkit.event.entity.EntityDamageByEntityEvent;
import org.bukkit.event.entity.EntityExplodeEvent;
import org.bukkit.event.entity.EntityInteractEvent;
import org.bukkit.event.entity.EntityTargetLivingEntityEvent;
import org.bukkit.event.hanging.HangingBreakByEntityEvent;
import org.bukkit.event.inventory.InventoryClickEvent;
import org.bukkit.event.inventory.InventoryDragEvent;
import org.bukkit.event.inventory.InventoryMoveItemEvent;
import org.bukkit.event.player.PlayerBucketFillEvent;
import org.bukkit.event.player.PlayerInteractEntityEvent;
import org.bukkit.inventory.ItemStack;
import org.bukkit.inventory.meta.Damageable;

/** What strangers cannot do inside a protected zone. */
final class PrivateGuard implements Listener {

    private final LinkBridgePlugin plugin;


    PrivateGuard(LinkBridgePlugin plugin) {
        this.plugin = plugin;
    }


    @EventHandler(priority = EventPriority.NORMAL, ignoreCancelled = true)
    public void onPrivateBlockBreak(BlockBreakEvent event) {
        Player player = event.getPlayer();
        Block block = event.getBlock();
        if (!plugin.isAuthenticated(player)) {
            event.setCancelled(true);
            plugin.mining.resyncBlockForClient(player, block);
            return;
        }
        String worldName = block.getWorld().getName();

        if (worldName.equals("mine_world")) {
            int oreTier = FuelRules.oreTier(block.getType().name());
            if (oreTier > 0) {
                int pickaxeTier = plugin.mining.getProspectorPickaxeTier(player.getInventory().getItemInMainHand());
                if (!PickaxeRules.canMineTier(pickaxeTier, oreTier)) {
                    event.setCancelled(true);
                    plugin.mining.resyncBlockForClient(player, block);
                    boolean en = Languages.isEnglish(plugin.languages.getPlayerLang(player));
                    plugin.hud.notice(player, en
                        ? "§c[Mine] You need a " + PickaxeRules.pickaxeName(oreTier, true) + " to extract this fuel crystal!"
                        : "§c[Шахта] Для добычи этого кристалла нужна «" + PickaxeRules.pickaxeName(oreTier, false) + "»!");
                    player.playSound(player.getLocation(), org.bukkit.Sound.BLOCK_ANVIL_LAND, 0.5f, 0.5f);
                    return;
                }
                event.setCancelled(true);
                // At the player's feet: bedrock takes the ore's place, and an item inside a block is
                // pushed up, never down, so a crystal from the ceiling vanished into the rock.
                var crystal = player.getWorld().dropItem(player.getLocation(),
                    plugin.customItems.createFuelCrystalItem(oreTier, plugin.languages.getPlayerLang(player)));
                crystal.setVelocity(new org.bukkit.util.Vector());
                crystal.setPickupDelay(0);
                block.getWorld().playSound(block.getLocation(), org.bukkit.Sound.BLOCK_AMETHYST_CLUSTER_BREAK, 1.0f, 1.0f);
                long cooldownMs = switch (oreTier) {
                    case 1 -> 30_000L;
                    case 2 -> 60_000L;
                    case 3 -> 90_000L;
                    case 4 -> 120_000L;
                    default -> 30_000L;
                };
                plugin.mineOres.mined(block, cooldownMs);
                return;
            }
            if (block.getType() == Material.BEDROCK) {
                event.setCancelled(true);
                plugin.mining.resyncBlockForClient(player, block);
                return;
            }
            // Allow breaking to navigate the cavern, but drop no items and give no exp!
            event.setDropItems(false);
            event.setExpToDrop(0);
            return;
        }

        int heldProspectorTier = plugin.mining.getProspectorPickaxeTier(player.getInventory().getItemInMainHand());
        if (!PickaxeRules.canUseInWorld(heldProspectorTier, worldName)) {
            event.setCancelled(true);
            plugin.mining.resyncBlockForClient(player, block);
            plugin.hud.notice(player, plugin.languages.tr(player,
                "§c[Шахта] Кирки старателя работают только в измерении шахты (/mine)!",
                "§c[Mine] Prospector pickaxes only work in the Mining Dimension (/mine)!"));
            return;
        }

        PlacedPrivateBlock core = plugin.privateBlocks.getPlacedCoreAt(block.getLocation());
        if (core != null) {
            if (!core.ownerUuid.equals(player.getUniqueId())) {
                event.setCancelled(true);
                plugin.mining.resyncBlockForClient(player, block);
                plugin.hud.notice(player, plugin.languages.tr(player,
                    "§c[Приват] Только владелец (" + core.ownerName + ") может снять это ядро привата!",
                    "§c[Protected] Only the owner (" + core.ownerName + ") can dismantle this protection core!"));
                return;
            }
            event.setCancelled(true);
            block.setType(Material.AIR);
            plugin.privateBlocks.dismantlePrivateCore(player, core, block.getLocation());
            return;
        }

        String brokenKey = plugin.privateBlocks.blockKey(block.getLocation());
        if (block.getType() == Material.TNT && plugin.activeRaidTntBlocks.containsKey(brokenKey)) {
            plugin.activeRaidTntBlocks.remove(brokenKey);
            event.setDropItems(false);
            if (player.getGameMode() != GameMode.CREATIVE) {
                block.getWorld().dropItemNaturally(
                    block.getLocation().clone().add(0.5, 0.5, 0.5),
                    plugin.customItems.createRaidTntItem(1, plugin.languages.getPlayerLang(player))
                );
            }
            return;
        }

        PlacedPrivateBlock pb = plugin.privateBlocks.getProtectingBlock(block.getLocation());
        if (pb != null && !plugin.clans.canAccessZone(player.getUniqueId(), pb)) {
            ActiveBreach breach = plugin.activeBreaches.get(pb.id);
            String key = plugin.privateBlocks.blockKey(block.getLocation());
            if (breach != null && breach.raiderPlacedBlocks.containsKey(key)) {
                org.bukkit.block.data.BlockData bData = block.getBlockData();
                // Breaking these leaves water, which still has to go when the raid ends.
                if (BreachRestoreRules.leavesWaterWhenBroken(block.getType().name(),
                        bData instanceof org.bukkit.block.data.Waterlogged wl && wl.isWaterlogged())) {
                    return;
                }
                breach.raiderPlacedBlocks.remove(key);
                breach.raiderPlacedBy.remove(key);
                if (bData instanceof Door door) {
                    BlockFace pFace = door.getHalf() == Bisected.Half.TOP ? BlockFace.DOWN : BlockFace.UP;
                    Block partner = block.getRelative(pFace);
                    if (partner.getType() == block.getType()) {
                        String pKey = plugin.privateBlocks.blockKey(partner.getLocation());
                        breach.raiderPlacedBlocks.remove(pKey);
                        breach.raiderPlacedBy.remove(pKey);
                    }
                } else if (bData instanceof Bed bed) {
                    BlockFace pFace = bed.getPart() == Bed.Part.HEAD
                        ? bed.getFacing().getOppositeFace()
                        : bed.getFacing();
                    Block partner = block.getRelative(pFace);
                    if (partner.getType() == block.getType()) {
                        String pKey = plugin.privateBlocks.blockKey(partner.getLocation());
                        breach.raiderPlacedBlocks.remove(pKey);
                        breach.raiderPlacedBy.remove(pKey);
                    }
                }
                return;
            }
            event.setCancelled(true);
            plugin.mining.resyncBlockForClient(player, block);
            if (breach != null) {
                plugin.hud.notice(player, plugin.languages.tr(player,
                    "§c[Рейд] Можно ломать только блоки, которые вы сами поставили во время рейда!",
                    "§c[Raid] You can only break blocks you placed during the raid!"));
            } else {
                plugin.hud.notice(player, plugin.languages.tr(player,
                    "§c[Приват] Территория игрока " + pb.ownerName + "!",
                    "§c[Protected] Zone owned by " + pb.ownerName + "!"));
            }
        }
    }

    @EventHandler(priority = EventPriority.NORMAL, ignoreCancelled = true)
    public void onPrivateBlockPlace(BlockPlaceEvent event) {
        Player player = event.getPlayer();
        Block block = event.getBlockPlaced();
        if (!plugin.isAuthenticated(player)) {
            event.setCancelled(true);
            plugin.mining.resyncBlockNextTick(player, block);
            return;
        }
        String worldName = block.getWorld().getName();

        if (worldName.equals("mine_world")) {
            event.setCancelled(true);
            plugin.mining.resyncBlockNextTick(player, block);
            plugin.hud.notice(player, plugin.languages.tr(player,
                "§c[Шахта] Нельзя ставить блоки в измерении шахты!",
                "§c[Mine] You cannot place blocks in the Mining Dimension!"));
            return;
        }

        ItemStack item = event.getItemInHand();
        if (item != null && item.hasItemMeta()) {
            var pdc = item.getItemMeta().getPersistentDataContainer();
            if (pdc.has(new NamespacedKey(plugin, "breach_charge"), org.bukkit.persistence.PersistentDataType.BYTE)) {
                event.setCancelled(true);
                plugin.mining.resyncBlockNextTick(player, block);
                return;
            }
            int blockIndex = plugin.customItems.getProtectionCoreIndex(item);
            if (blockIndex > 0) {
                UUID itemOwner = plugin.customItems.getProtectionCoreOwner(item);
                if (itemOwner != null && !itemOwner.equals(player.getUniqueId())) {
                    event.setCancelled(true);
                    plugin.mining.resyncBlockNextTick(player, block);
                    item.setAmount(0);
                    plugin.hud.notice(player, plugin.languages.tr(player,
                        "§c[Приват] Это чужое Ядро привата — оно привязано к владельцу.",
                        "§c[Private] That Protection Core belongs to another player and cannot be placed."));
                    return;
                }

                if (!plugin.privateOwnershipLoaded) {
                    event.setCancelled(true);
                    plugin.mining.resyncBlockNextTick(player, block);
                    plugin.privateBlocks.loadAllPlacedPrivateBlocks();
                    plugin.hud.notice(player, plugin.languages.tr(player,
                        "§e[Приват] Данные приватов загружаются, повторите установку через пару секунд.",
                        "§e[Private] Syncing ownership data, please try placing again in a moment."));
                    return;
                }

                OwnedPrivateMeta ownedMeta = plugin.ownedPrivateBlocks.get(player.getUniqueId() + ":" + blockIndex);
                if (ownedMeta == null) {
                    event.setCancelled(true);
                    plugin.mining.resyncBlockNextTick(player, block);
                    item.setAmount(0);
                    plugin.hud.notice(player, plugin.languages.tr(player,
                        "§c[Приват] У вас не куплено Ядро привата #" + blockIndex + "! Купите его через /ps buy.",
                        "§c[Private] You do not own Protection Core #" + blockIndex + "! Purchase one with /ps buy."));
                    return;
                }

                Location loc = block.getLocation();

                if (plugin.spawnArea.zoneTouchesSpawn(loc.getWorld(), loc.getBlockX(), loc.getBlockZ(), 8)) {
                    event.setCancelled(true);
                    plugin.mining.resyncBlockNextTick(player, block);
                    plugin.hud.notice(player, plugin.languages.tr(player,
                        "§c[Приват] Слишком близко к спавну. Отойдите ещё на несколько блоков.",
                        "§c[Private] Too close to spawn. Move a few blocks further away."));
                    return;
                }

                PlacedPrivateBlock overlapping = plugin.privateBlocks.findForeignOverlapAtPlacement(player.getUniqueId(), loc, 8);
                if (overlapping == null) {
                    PlacedPrivateBlock pointOverlap = plugin.privateBlocks.getProtectingBlock(loc);
                    if (pointOverlap != null && !pointOverlap.ownerUuid.equals(player.getUniqueId())
                            && !plugin.clans.isSameClan(player.getUniqueId(), pointOverlap.ownerUuid)) {
                        overlapping = pointOverlap;
                    }
                }
                if (overlapping != null) {
                    event.setCancelled(true);
                    plugin.mining.resyncBlockNextTick(player, block);
                    plugin.hud.notice(player, plugin.languages.tr(player,
                        "§c[Приват] Слишком близко к привату игрока " + overlapping.ownerName + " (зоны пересекаются)!",
                        "§c[Private] You cannot place a core whose protection zone overlaps " + overlapping.ownerName + "'s territory!"));
                    return;
                }

                PlacedPrivateBlock alreadyPlaced = plugin.privateBlocks.getPlacedBlockByUserAndIndex(player.getUniqueId(), blockIndex);
                if (alreadyPlaced != null && alreadyPlaced.placed) {
                    World oldW = plugin.getServer().getWorld(alreadyPlaced.world);
                    if (oldW != null && oldW.getBlockAt(alreadyPlaced.x, alreadyPlaced.y, alreadyPlaced.z).getType() == Material.LODESTONE) {
                        event.setCancelled(true);
                        plugin.mining.resyncBlockNextTick(player, block);
                        plugin.hud.notice(player, String.format(Locale.ROOT,
                            plugin.languages.tr(player,
                                "§c[Приват] Ядро #%d уже стоит: %s (%d, %d, %d). Сначала снимите его.",
                                "§c[Private] Core #%d is already placed: %s (%d, %d, %d). Remove it first."),
                            blockIndex, alreadyPlaced.world, alreadyPlaced.x, alreadyPlaced.y, alreadyPlaced.z));
                        return;
                    } else {
                        plugin.placedPrivateBlocks.remove(alreadyPlaced.world + ":" + alreadyPlaced.x + ":" + alreadyPlaced.y + ":" + alreadyPlaced.z);
                    }
                }

                PlacedPrivateBlock pb = new PlacedPrivateBlock(
                    ownedMeta.id(),
                    player.getUniqueId(),
                    player.getName(),
                    blockIndex,
                    loc.getWorld().getName(),
                    loc.getBlockX(),
                    loc.getBlockY(),
                    loc.getBlockZ(),
                    true,
                    Math.max(8, ownedMeta.radius()),
                    0L,
                    ownedMeta.fuelTier(),
                    ownedMeta.t1(),
                    ownedMeta.t2(),
                    ownedMeta.t3(),
                    ownedMeta.t4(),
                    ownedMeta.members()
                );
                pb.mutationGen.incrementAndGet();
                plugin.placedPrivateBlocks.put(plugin.privateBlocks.blockKey(loc), pb);
                List<PlacedPrivateBlock> changed = plugin.privateBlocks.recomputePrivateClusters();
                for (PlacedPrivateBlock other : changed) {
                    other.mutationGen.incrementAndGet();
                    plugin.privateBlocks.updateOwnedMetaFromBlock(other);
                }
                plugin.privateBlocks.updateOwnedMetaFromBlock(pb);
                plugin.privateBlocks.syncPrivatePlacementAsync(pb, "place");
                plugin.questLog.questProgress(player, "starter_private", 8, 1);
                block.getWorld().spawnParticle(Particle.TOTEM_OF_UNDYING, loc.clone().add(0.5, 0.5, 0.5), 25);
                player.playSound(loc, org.bukkit.Sound.BLOCK_BEACON_ACTIVATE, 1.0f, 1.0f);
                if (pb.clusterCoreCount > 1 && pb.clusterPrimary != null) {
                    int chunks = PrivateRules.radiusToChunks(pb.clusterPrimary.radius);
                    player.sendMessage(String.format(Locale.ROOT,
                        plugin.languages.tr(player,
                            "§a[Приват] Ядро привата #%d объединено (%d/3 ядра)! Общая зона расширена до %d×%d чанков.",
                            "§a[Private] Linked Protection Core #%d (%d/3 cores)! Shared zone expanded to %dx%d chunks."),
                        blockIndex, pb.clusterCoreCount, chunks, chunks));
                } else {
                    player.sendMessage(plugin.languages.tr(player,
                        "§6[Приват] Ядро привата установлено!",
                        "§6[Private] Protection core placed!"));
                    player.sendMessage(plugin.languages.tr(player,
                        "§eНажмите ПКМ по ядру, чтобы заправить топливные кристаллы и расширить зону.",
                        "§eRight-click the core to deposit fuel crystals and expand your zone."));
                }
                return;
            }
        }

        PlacedPrivateBlock pb = plugin.privateBlocks.getProtectingBlock(block.getLocation());
        if (plugin.customItems.isRaidTnt(item)) {
            boolean inZone = pb != null;
            boolean isMember = pb != null && plugin.clans.canAccessZone(player.getUniqueId(), pb);
            boolean underRaid = pb != null && plugin.activeBreaches.containsKey(pb.id);
            if (!PrivateRules.canPlaceRaidTnt(inZone, isMember, underRaid)) {
                event.setCancelled(true);
                plugin.mining.resyncBlockNextTick(player, block);
                if (!inZone) {
                    plugin.hud.notice(player, plugin.languages.tr(player,
                        "§c[Рейд] Рейдовый динамит можно ставить только в чужом привате во время рейда!",
                        "§c[Raid] Raid TNT can only be placed inside an enemy private zone during a raid!"));
                } else if (isMember) {
                    plugin.hud.notice(player, plugin.languages.tr(player,
                        "§c[Рейд] Нельзя ставить Рейдовый динамит в своём или союзном привате!",
                        "§c[Raid] You cannot place Raid TNT inside your own or allied territory!"));
                } else {
                    plugin.hud.notice(player, plugin.languages.tr(player,
                        "§c[Рейд] Сначала начните рейд с помощью Пробивного заряда!",
                        "§c[Raid] Start the raid with a Breach Charge first!"));
                }
                return;
            }
            org.bukkit.block.BlockState replacedState = event.getBlockReplacedState();
            if (replacedState != null) {
                Material replacedType = replacedState.getType();
                if (!replacedType.isAir() && replacedType != Material.CAVE_AIR && replacedType != Material.VOID_AIR
                        && !Raids.isProtectedContainerOrCoreMaterial(replacedType)) {
                    ActiveBreach tntBreach = plugin.activeBreaches.get(pb.id);
                    if (tntBreach != null) {
                        tntBreach.recordIfAbsent(plugin.privateBlocks.blockKey(block.getLocation()),
                            new BreachedBlock(block.getLocation().clone(), replacedState.getBlockData().clone()));
                    }
                }
            }
            plugin.activeRaidTntBlocks.put(plugin.privateBlocks.blockKey(block.getLocation()), pb.id);
            return;
        }

        if (pb != null && !plugin.clans.canAccessZone(player.getUniqueId(), pb)) {
            ActiveBreach breach = plugin.activeBreaches.get(pb.id);
            if (breach != null) {
                if (block.getType() == Material.TNT) {
                    event.setCancelled(true);
                    plugin.mining.resyncBlockNextTick(player, block);
                    plugin.hud.notice(player, plugin.languages.tr(player,
                        "§c[Рейд] Для рейда используйте Рейдовый динамит (/raid)!",
                        "§c[Raid] Use Raid TNT (/raid) during a raid!"));
                    return;
                }
                if (PrivateRules.canStrangerPlaceRaidBlock(block.getType().name())) {
                    String key = plugin.privateBlocks.blockKey(block.getLocation());
                    org.bukkit.block.BlockState replacedState = event.getBlockReplacedState();
                    if (replacedState != null) {
                        Material replacedType = replacedState.getType();
                        if (!replacedType.isAir() && replacedType != Material.CAVE_AIR && replacedType != Material.VOID_AIR
                                && plugin.privateBlocks.getPlacedCoreAt(block.getLocation()) == null
                                && !PrivateRules.isIndestructibleCoreMaterial(replacedType.name())
                                && !PrivateRules.isRaidLootContainer(replacedType.name())) {
                            breach.recordIfAbsent(key, new BreachedBlock(block.getLocation().clone(), replacedState.getBlockData().clone()));
                        }
                    }
                    breach.raiderPlacedBlocks.put(key, block.getLocation().clone());
                    breach.raiderPlacedBy.put(key, player.getUniqueId());
                    org.bukkit.block.data.BlockData placedData = block.getBlockData();
                    if (placedData instanceof Door || BreachRestoreRules.isTwoBlockTall(block.getType().name())) {
                        Block partner = block.getRelative(BlockFace.UP);
                        if (partner.getType() == block.getType()) {
                            String pKey = plugin.privateBlocks.blockKey(partner.getLocation());
                            breach.raiderPlacedBlocks.put(pKey, partner.getLocation().clone());
                            breach.raiderPlacedBy.put(pKey, player.getUniqueId());
                        }
                    } else if (placedData instanceof Bed bed) {
                        BlockFace pFace = bed.getPart() == Bed.Part.HEAD
                            ? bed.getFacing().getOppositeFace()
                            : bed.getFacing();
                        Block partner = block.getRelative(pFace);
                        if (partner.getType() == block.getType()) {
                            String pKey = plugin.privateBlocks.blockKey(partner.getLocation());
                            breach.raiderPlacedBlocks.put(pKey, partner.getLocation().clone());
                            breach.raiderPlacedBy.put(pKey, player.getUniqueId());
                        }
                    }
                    return;
                }
                event.setCancelled(true);
                plugin.mining.resyncBlockNextTick(player, block);
                plugin.hud.notice(player, plugin.languages.tr(player,
                    "§c[Рейд] Этот блок нельзя ставить во время рейда!",
                    "§c[Raid] This block cannot be placed during a raid!"));
                return;
            }
            event.setCancelled(true);
            plugin.mining.resyncBlockNextTick(player, block);
            plugin.hud.notice(player, plugin.languages.tr(player,
                "§c[Приват] Территория игрока " + pb.ownerName + "! Строить нельзя без рейда.",
                "§c[Protected] Zone owned by " + pb.ownerName + "! Cannot build or place blocks without a raid."));
        }
    }

    @EventHandler(priority = EventPriority.NORMAL, ignoreCancelled = true)
    public void onPrivateFarmlandTrample(PlayerInteractEvent event) {
        if (event.getAction() != org.bukkit.event.block.Action.PHYSICAL) return;
        Block block = event.getClickedBlock();
        if (block == null || block.getType() != Material.FARMLAND) return;
        if (plugin.privateBlocks.getProtectingBlock(block.getLocation()) != null) {
            event.setCancelled(true);
        }
    }

    @EventHandler(priority = EventPriority.NORMAL, ignoreCancelled = true)
    public void onPrivateEntityFarmlandTrample(EntityInteractEvent event) {
        Block block = event.getBlock();
        if (block.getType() != Material.FARMLAND) return;
        if (plugin.privateBlocks.getProtectingBlock(block.getLocation()) != null) {
            event.setCancelled(true);
        }
    }

    @EventHandler(priority = EventPriority.NORMAL, ignoreCancelled = true)
    public void onPrivateEntityChangeBlock(EntityChangeBlockEvent event) {
        Block block = event.getBlock();
        if (plugin.privateBlocks.getPlacedCoreAt(block.getLocation()) != null) {
            event.setCancelled(true);
            return;
        }
        PlacedPrivateBlock pb = plugin.privateBlocks.getProtectingBlock(block.getLocation());
        if (pb == null) return;
        if (block.getType() == Material.FARMLAND && event.getTo() == Material.DIRT) {
            event.setCancelled(true);
            return;
        }
        if (block.getType() == Material.TNT && plugin.activeRaidTntBlocks.containsKey(plugin.privateBlocks.blockKey(block.getLocation()))) {
            return;
        }
        Entity entity = event.getEntity();
        if (entity instanceof Player player) {
            if (!plugin.isAuthenticated(player) || !plugin.clans.canAccessZone(player.getUniqueId(), pb)) {
                event.setCancelled(true);
            }
            return;
        }
        if (entity instanceof Projectile proj) {
            if (!(proj.getShooter() instanceof Player shooter) || !plugin.clans.canAccessZone(shooter.getUniqueId(), pb)) {
                event.setCancelled(true);
            }
            return;
        }
        if (entity instanceof org.bukkit.entity.Enderman
                || entity instanceof org.bukkit.entity.Wither
                || entity instanceof org.bukkit.entity.WitherSkull
                || entity instanceof org.bukkit.entity.Ravager
                || entity instanceof org.bukkit.entity.Silverfish) {
            event.setCancelled(true);
        }
    }

    @EventHandler(priority = EventPriority.HIGHEST, ignoreCancelled = true)
    public void onPrivateTntPrime(TNTPrimeEvent event) {
        String key = plugin.privateBlocks.blockKey(event.getBlock().getLocation());
        String zoneId = plugin.activeRaidTntBlocks.remove(key);
        if (zoneId == null) return;
        event.setCancelled(true);
        Location tntLoc = event.getBlock().getLocation().clone().add(0.5, 0.0, 0.5);
        event.getBlock().setType(Material.AIR);
        TNTPrimed primed = event.getBlock().getWorld().spawn(tntLoc, TNTPrimed.class);
        if (event.getPrimingEntity() != null) {
            primed.setSource(event.getPrimingEntity());
        }
        primed.setFuseTicks(event.getCause() == TNTPrimeEvent.PrimeCause.EXPLOSION ? 15 : 80);
        primed.getPersistentDataContainer().set(plugin.raidTntKey, org.bukkit.persistence.PersistentDataType.BYTE, (byte) 1);
        primed.getPersistentDataContainer().set(plugin.breachZoneKey, org.bukkit.persistence.PersistentDataType.STRING, zoneId);
        event.getBlock().getWorld().playSound(tntLoc, Sound.ENTITY_TNT_PRIMED, 1.0f, 1.0f);
    }

    @EventHandler(priority = EventPriority.NORMAL, ignoreCancelled = true)
    public void onPrivateInteract(PlayerInteractEvent event) {
        if (event.getAction() != org.bukkit.event.block.Action.RIGHT_CLICK_BLOCK) return;
        Block block = event.getClickedBlock();
        if (block == null) return;
        Player player = event.getPlayer();
        if (!plugin.isAuthenticated(player)) {
            event.setCancelled(true);
            return;
        }

        if (block.getType() == Material.TNT && plugin.activeRaidTntBlocks.containsKey(plugin.privateBlocks.blockKey(block.getLocation()))) {
            ItemStack tool = event.getHand() != null ? player.getInventory().getItem(event.getHand()) : null;
            if (tool != null && (tool.getType() == Material.FLINT_AND_STEEL || tool.getType() == Material.FIRE_CHARGE)) {
                String zoneId = plugin.activeRaidTntBlocks.remove(plugin.privateBlocks.blockKey(block.getLocation()));
                Location tntLoc = block.getLocation().clone().add(0.5, 0.0, 0.5);
                block.setType(Material.AIR);
                TNTPrimed primed = (TNTPrimed) block.getWorld().spawn(tntLoc, TNTPrimed.class);
                primed.setSource(player);
                primed.setFuseTicks(80);
                primed.getPersistentDataContainer().set(plugin.raidTntKey, org.bukkit.persistence.PersistentDataType.BYTE, (byte) 1);
                if (zoneId != null) {
                    primed.getPersistentDataContainer().set(plugin.breachZoneKey, org.bukkit.persistence.PersistentDataType.STRING, zoneId);
                }
                block.getWorld().playSound(tntLoc, Sound.ENTITY_TNT_PRIMED, 1.0f, 1.0f);
                if (tool.getType() == Material.FLINT_AND_STEEL) {
                    Damageable dmg = (Damageable) tool.getItemMeta();
                    if (dmg != null) {
                        dmg.setDamage(dmg.getDamage() + 1);
                        tool.setItemMeta(dmg);
                    }
                } else {
                    tool.setAmount(tool.getAmount() - 1);
                }
                event.setCancelled(true);
                return;
            }
        }

        if (event.getHand() != org.bukkit.inventory.EquipmentSlot.HAND) return;

        ItemStack heldCheck = player.getInventory().getItemInMainHand();
        if (heldCheck != null) {
            String matName = heldCheck.getType().name();
            if (matName.endsWith("MINECART") || matName.endsWith("_BOAT") || matName.endsWith("_RAFT")) {
                PlacedPrivateBlock vehiclePb = plugin.privateBlocks.getProtectingBlock(block.getRelative(event.getBlockFace()).getLocation());
                if (vehiclePb == null) vehiclePb = plugin.privateBlocks.getProtectingBlock(block.getLocation());
                if (vehiclePb != null && !plugin.clans.canAccessZone(player.getUniqueId(), vehiclePb)) {
                    event.setCancelled(true);
                    plugin.hud.notice(player, plugin.languages.tr(player,
                        "§c[Приват] Нельзя ставить транспорт в чужом привате!",
                        "§c[Protected] You cannot place vehicles inside someone else's territory!"));
                    return;
                }
            }
        }

        ItemStack hand = player.getInventory().getItemInMainHand();
        if (hand != null && hand.hasItemMeta()) {
            var pdc = hand.getItemMeta().getPersistentDataContainer();
            if (pdc.has(new NamespacedKey(plugin, "breach_charge"), org.bukkit.persistence.PersistentDataType.BYTE)) {
                event.setCancelled(true);
                PlacedPrivateBlock targetZone = plugin.privateBlocks.getProtectingBlock(block.getLocation());
                if (targetZone == null || targetZone.effectiveFuelSeconds() <= 0) {
                    plugin.hud.notice(player, plugin.languages.tr(player,
                        "§c[Рейд] Пробивной заряд можно ставить только в активном чужом привате!",
                        "§c[Raid] Breach Charges can only be armed inside an active enemy territory!"));
                    return;
                }
                if (plugin.clans.canAccessZone(player.getUniqueId(), targetZone)) {
                    plugin.hud.notice(player, plugin.languages.tr(player,
                        "§c[Рейд] Нельзя начать рейд на свой или союзный приват!",
                        "§c[Raid] You cannot raid your own or allied territory!"));
                    return;
                }
                if (plugin.activeBreaches.containsKey(targetZone.id)) {
                    plugin.hud.notice(player, plugin.languages.tr(player,
                        "§c[Рейд] Этот приват уже под рейдом!",
                        "§c[Raid] This zone is already breached!"));
                    return;
                }
                boolean alreadyPrimed = plugin.primedCharges.stream().anyMatch(pc -> pc.zoneId.equals(targetZone.id));
                if (alreadyPrimed) {
                    plugin.hud.notice(player, plugin.languages.tr(player,
                        "§c[Рейд] На этом привате уже тикает Пробивной заряд!",
                        "§c[Raid] A breach charge is already ticking on this zone!"));
                    return;
                }

                hand.setAmount(hand.getAmount() - 1);
                Location armLoc = block.getLocation().clone().add(0.5, 0.5, 0.5);
                plugin.primedCharges.add(new PrimedCharge(targetZone.id, armLoc, player.getUniqueId(), player.getName(), RaidRules.FUSE_SECONDS));
                block.getWorld().playSound(armLoc, Sound.ENTITY_TNT_PRIMED, 1.0f, 1.0f);
                plugin.hud.notice(player, plugin.languages.tr(player,
                    "§c§l[Рейд] Пробивной заряд установлен! Взрыв через " + RaidRules.FUSE_SECONDS + " сек. Отойдите!",
                    "§c§l[Raid] Breach Charge armed! Detonation in " + RaidRules.FUSE_SECONDS + " seconds! Stand back!"));

                Player owner = plugin.getServer().getPlayer(targetZone.ownerUuid);
                if (owner != null && owner.isOnline()) {
                    owner.sendMessage(String.format(Locale.ROOT,
                        plugin.languages.tr(owner,
                            "§4§l[ТРЕВОГА РЕЙДА] §cВаш приват (%d, %d, %d) штурмует %s! 10 секунд до прорыва!",
                            "§4§l[RAID ALERT] §cYour base at (%d, %d, %d) is being breached by %s! 10 seconds until breach!"),
                        targetZone.x, targetZone.y, targetZone.z, player.getName()));
                    owner.playSound(owner.getLocation(), Sound.ENTITY_WITHER_SPAWN, 1.0f, 0.5f);
                }
                for (UUID memberUuid : targetZone.members) {
                    Player member = plugin.getServer().getPlayer(memberUuid);
                    if (member != null && member.isOnline()) {
                        member.sendMessage(String.format(Locale.ROOT,
                            plugin.languages.tr(member,
                                "§4§l[ТРЕВОГА РЕЙДА] §cПриват вашего отряда (%d, %d, %d) штурмует %s! 10 секунд до прорыва!",
                                "§4§l[RAID ALERT] §cYour team base at (%d, %d, %d) is being breached by %s! 10 seconds until breach!"),
                            targetZone.x, targetZone.y, targetZone.z, player.getName()));
                    }
                }
                return;
            }
        }

        PlacedPrivateBlock core = plugin.privateBlocks.getPlacedCoreAt(block.getLocation());
        if (core != null) {
            event.setCancelled(true);
            PlacedPrivateBlock displayCore = core.clusterPrimary != null ? core.clusterPrimary : core;
            if (core.ownerUuid.equals(player.getUniqueId())) {
                plugin.coreMenu.openCoreGui(player, core);
            } else {
                int size = PrivateRules.radiusToSize(displayCore.radius);
                int chunks = PrivateRules.radiusToChunks(displayCore.radius);
                boolean en = Languages.isEnglish(plugin.languages.getPlayerLang(player));
                player.sendMessage(String.format(Locale.ROOT,
                    en ? "§6[Protected] §7Owner: §f%s §7| Size: §e%dx%d blocks (%dx%d chunks, %d/3 cores, Full Height) §7| Protection: %s"
                       : "§6[Приват] §7Владелец: §f%s §7| Размер: §e%d×%d бл. (%d×%d чанков, %d/3 ядра, вся высота) §7| Статус: %s",
                    displayCore.ownerName, size, size, chunks, chunks, displayCore.clusterCoreCount,
                    displayCore.fuelSeconds > 0
                        ? (en ? "§aActive" : "§aАктивен")
                        : (en ? "§cDormant (No Fuel)" : "§cНеактивен (нет топлива)")));
            }
            return;
        }

        Material type = block.getType();
        String typeName = type.name();
        if (PrivateRules.isProtectedInteractable(typeName)) {
            PlacedPrivateBlock pb = plugin.privateBlocks.getProtectingBlock(block.getLocation());
            boolean allowed = PrivateRules.canOpenInRaid(typeName)
                    ? plugin.clans.canAccessContainers(player.getUniqueId(), pb)
                    : plugin.clans.canAccessZone(player.getUniqueId(), pb);
            if (pb != null && !allowed) {
                boolean underRaid = plugin.activeBreaches.containsKey(pb.id);
                if (!PrivateRules.canStrangerInteract(typeName, underRaid)) {
                    event.setCancelled(true);
                    if (!underRaid && PrivateRules.canOpenInRaid(typeName)) {
                        plugin.hud.notice(player, plugin.languages.tr(player,
                            "§c[Приват] Сундуки закрыты! Их открывает только Пробивной заряд.",
                            "§c[Protected] Containers are locked! Arm a Breach Charge to raid them."));
                    } else {
                        plugin.hud.notice(player, plugin.languages.tr(player,
                            "§c[Приват] Нельзя использовать этот блок в чужом привате!",
                            "§c[Protected] You cannot use this block inside someone else's territory!"));
                    }
                }
            }
        }
    }

    @EventHandler
    public void onPrivateGuiClick(InventoryClickEvent event) {
        if (!(event.getWhoClicked() instanceof Player player)) return;
        PlacedPrivateBlock core = plugin.activeCoreGuis.get(player.getUniqueId());
        if (core == null) return;

        var clickedInv = event.getClickedInventory();
        var topInv = event.getView().getTopInventory();
        var bottomInv = event.getView().getBottomInventory();

        if (clickedInv == bottomInv) {
            if (event.isShiftClick()) {
                ItemStack item = event.getCurrentItem();
                int fuelTier = plugin.customItems.getFuelCrystalTier(item);
                if (fuelTier > 0) {
                    event.setCancelled(true);
                    PlacedPrivateBlock liveCore = core.effectivePrimary();
                    if (!liveCore.canDepositCrystal(fuelTier)) {
                        plugin.hud.notice(player, plugin.languages.tr(player,
                            "§c[Приват] Бак топлива Tier " + fuelTier + " уже заполнен до максимума (" + FuelRules.maxStoredFuel() / 3600L + "ч)!",
                            "§c[Private] Tier " + fuelTier + " fuel tank is already at maximum capacity (" + FuelRules.maxStoredFuel() / 3600L + "h)!"));
                        player.playSound(player.getLocation(), Sound.BLOCK_NOTE_BLOCK_BASS, 1.0f, 0.5f);
                        return;
                    }
                    item.setAmount(item.getAmount() - 1);
                    plugin.coreMenu.applyFuelDeposit(player, liveCore, fuelTier, topInv);
                    return;
                }
            }
            return;
        }

        if (clickedInv == topInv) {
            event.setCancelled(true);
            int slot = event.getSlot();
            PlacedPrivateBlock liveCore = core.effectivePrimary();

            if (slot >= 10 && slot <= 13) {
                int tier = slot - 9; // 10 -> 1, 11 -> 2, 12 -> 3, 13 -> 4
                long duration = FuelRules.fuelDuration(tier);
                long currentSeconds = liveCore.getTierSeconds(tier);
                if (currentSeconds < duration) {
                    plugin.hud.notice(player, plugin.languages.tr(player,
                        "§c[Приват] Недостаточно топлива " + tier + " ур., чтобы забрать кристалл (нужно " + ExpeditionRules.formatDuration(duration) + ").",
                        "§c[Private] Not enough Tier " + tier + " fuel to withdraw a crystal (requires " + ExpeditionRules.formatDuration(duration) + ")."));
                    player.playSound(player.getLocation(), org.bukkit.Sound.BLOCK_NOTE_BLOCK_BASS, 1.0f, 0.5f);
                    return;
                }

                int count = event.isShiftClick() ? (int)(currentSeconds / duration) : 1;
                if (liveCore.withdrawFuel(tier, count)) {
                    plugin.privateBlocks.updateOwnedMetaFromBlock(liveCore);
                    plugin.privateBlocks.syncPrivateFuelDeltaAsync(liveCore, tier, -(duration * count));
                    String lang = plugin.languages.getPlayerLang(player);
                    for (int i = 0; i < count; i++) {
                        var leftovers = player.getInventory().addItem(plugin.customItems.createFuelCrystalItem(tier, lang));
                        for (ItemStack leftover : leftovers.values()) {
                            player.getWorld().dropItemNaturally(player.getLocation(), leftover);
                        }
                    }
                    player.playSound(player.getLocation(), org.bukkit.Sound.ENTITY_ITEM_PICKUP, 1.0f, 1.2f);
                    plugin.hud.notice(player, String.format(Locale.ROOT,
                        plugin.languages.tr(player,
                            "§a[Приват] Выдано кристаллов %2$d ур.: %1$d шт.! Осталось этого уровня: %4$s",
                            "§a[Private] Withdrew %d Tier %d crystal%s! Remaining tier fuel: %s"),
                        count, tier, (count > 1 ? "s" : ""), ExpeditionRules.formatDuration(liveCore.getTierSeconds(tier))));
                    plugin.coreMenu.updateCoreGuiItems(player, topInv, liveCore);
                }
                return;
            }

            if (slot == 15) {
                ItemStack cursor = event.getCursor();
                int fuelTier = plugin.customItems.getFuelCrystalTier(cursor);
                if (fuelTier > 0) {
                    if (!liveCore.canDepositCrystal(fuelTier)) {
                        plugin.hud.notice(player, plugin.languages.tr(player,
                            "§c[Приват] Бак топлива Tier " + fuelTier + " уже заполнен до максимума (" + FuelRules.maxStoredFuel() / 3600L + "ч)!",
                            "§c[Private] Tier " + fuelTier + " fuel tank is already at maximum capacity (" + FuelRules.maxStoredFuel() / 3600L + "h)!"));
                        player.playSound(player.getLocation(), Sound.BLOCK_NOTE_BLOCK_BASS, 1.0f, 0.5f);
                        return;
                    }
                    cursor.setAmount(cursor.getAmount() - 1);
                    plugin.coreMenu.applyFuelDeposit(player, liveCore, fuelTier, topInv);
                    return;
                }

                var inv = player.getInventory();
                boolean foundFullOnly = false;
                for (int i = 0; i < inv.getSize(); i++) {
                    ItemStack it = inv.getItem(i);
                    int itTier = plugin.customItems.getFuelCrystalTier(it);
                    if (itTier > 0) {
                        if (!liveCore.canDepositCrystal(itTier)) {
                            foundFullOnly = true;
                            continue;
                        }
                        it.setAmount(it.getAmount() - 1);
                        plugin.coreMenu.applyFuelDeposit(player, liveCore, itTier, topInv);
                        return;
                    }
                }
                if (foundFullOnly) {
                    plugin.hud.notice(player, plugin.languages.tr(player,
                        "§c[Приват] Все найденные кристаллы относятся к тирам, которые уже заполнены до " + FuelRules.maxStoredFuel() / 3600L + "ч!",
                        "§c[Private] Available crystals belong to tiers already at the " + FuelRules.maxStoredFuel() / 3600L + "h cap!"));
                    player.playSound(player.getLocation(), Sound.BLOCK_NOTE_BLOCK_BASS, 1.0f, 0.5f);
                    return;
                }

                plugin.hud.notice(player, plugin.languages.tr(player,
                    "§e[Приват] Нужен топливный кристалл из шахты: возьмите его и нажмите на воронку.",
                    "§e[Private] You need a fuel crystal from the mine: take it and click the hopper."));
                player.playSound(player.getLocation(), org.bukkit.Sound.BLOCK_NOTE_BLOCK_BASS, 1.0f, 0.5f);
            } else if (slot == 22) {
                PlacedPrivateBlock clicked = plugin.activeGuiClickedCores.getOrDefault(player.getUniqueId(), liveCore);
                player.closeInventory();
                Location loc = new Location(plugin.getServer().getWorld(clicked.world), clicked.x, clicked.y, clicked.z);
                if (loc.getBlock().getType() == Material.LODESTONE) {
                    loc.getBlock().setType(Material.AIR);
                }
                plugin.privateBlocks.dismantlePrivateCore(player, clicked, loc);
            }
        }
    }

    @EventHandler
    public void onPrivateGuiDrag(org.bukkit.event.inventory.InventoryDragEvent event) {
        if (!(event.getWhoClicked() instanceof Player player)) return;
        PlacedPrivateBlock core = plugin.activeCoreGuis.get(player.getUniqueId());
        if (core == null) return;
        for (int rawSlot : event.getRawSlots()) {
            if (rawSlot < 27) {
                event.setCancelled(true);
                return;
            }
        }
    }

    @EventHandler(priority = EventPriority.NORMAL, ignoreCancelled = true)
    public void onPrivateBucketFill(PlayerBucketFillEvent event) {
        Player player = event.getPlayer();
        if (!plugin.isAuthenticated(player)) {
            event.setCancelled(true);
            return;
        }
        Block targetBlock = event.getBlock();
        PlacedPrivateBlock pb = plugin.privateBlocks.getProtectingBlock(targetBlock.getLocation());
        if (pb != null && !plugin.clans.canAccessZone(player.getUniqueId(), pb)) {
            ActiveBreach breach = plugin.activeBreaches.get(pb.id);
            if (breach == null) {
                event.setCancelled(true);
                plugin.hud.notice(player, plugin.languages.tr(player,
                    "§c[Приват] Территория игрока " + pb.ownerName + "!",
                    "§c[Protected] Zone owned by " + pb.ownerName + "!"));
                return;
            }
            if (plugin.privateBlocks.getPlacedCoreAt(targetBlock.getLocation()) != null) {
                event.setCancelled(true);
                return;
            }
            String targetKey = plugin.privateBlocks.blockKey(targetBlock.getLocation());
            if (breach.raiderPlacedBlocks.containsKey(targetKey)) {
                if (targetBlock.isLiquid() || targetBlock.getType() == Material.POWDER_SNOW) {
                    breach.raiderPlacedBlocks.remove(targetKey);
                    breach.raiderPlacedBy.remove(targetKey);
                }
            } else if (!targetBlock.getType().isAir()) {
                breach.recordIfAbsent(targetKey, new BreachedBlock(targetBlock.getLocation().clone(), targetBlock.getBlockData().clone()));
            }
        }
    }

    private boolean sameOwnerOrClan(PlacedPrivateBlock a, PlacedPrivateBlock b) {
        if (a == null || b == null) return false;
        return a.ownerUuid.equals(b.ownerUuid) || plugin.clans.isSameClan(a.ownerUuid, b.ownerUuid);
    }

    @EventHandler(priority = EventPriority.NORMAL, ignoreCancelled = true)
    public void onPrivateLiquidFlow(BlockFromToEvent event) {
        Block src = event.getBlock();
        Block dst = event.getToBlock();
        Location toLoc = dst.getLocation();
        if (plugin.privateBlocks.getPlacedCoreAt(toLoc) != null) {
            event.setCancelled(true);
            return;
        }
        PlacedPrivateBlock dstPb = plugin.privateBlocks.getProtectingBlock(toLoc);
        if (dstPb == null) return;
        ActiveBreach breach = plugin.activeBreaches.get(dstPb.id);
        if (breach != null && src.isLiquid()) {
            Material dstType = dst.getType();
            if (PrivateRules.isIndestructibleCoreMaterial(dstType.name())
                    || PrivateRules.isRaidLootContainer(dstType.name())) {
                event.setCancelled(true);
                return;
            }
            String dstKey = plugin.privateBlocks.blockKey(toLoc);
            if (!dstType.isAir() && dstType != Material.CAVE_AIR && dstType != Material.VOID_AIR
                    && !breach.raiderPlacedBlocks.containsKey(dstKey)) {
                breach.recordIfAbsent(dstKey, new BreachedBlock(toLoc.clone(), dst.getBlockData().clone()));
            }
            breach.raiderPlacedBlocks.put(dstKey, toLoc.clone());
            return;
        }
        PlacedPrivateBlock srcPb = plugin.privateBlocks.getProtectingBlock(src.getLocation());
        if (srcPb == null || !sameOwnerOrClan(srcPb, dstPb)) {
            event.setCancelled(true);
        }
    }

    @EventHandler(priority = EventPriority.MONITOR, ignoreCancelled = true)
    public void onPrivateBlockForm(org.bukkit.event.block.BlockFormEvent event) {
        Block b = event.getBlock();
        PlacedPrivateBlock pb = plugin.privateBlocks.getProtectingBlock(b.getLocation());
        if (pb == null) return;
        ActiveBreach breach = plugin.activeBreaches.get(pb.id);
        if (breach == null) return;
        if (plugin.privateBlocks.getPlacedCoreAt(b.getLocation()) != null
                || PrivateRules.isIndestructibleCoreMaterial(b.getType().name())) {
            return;
        }
        String key = plugin.privateBlocks.blockKey(b.getLocation());
        Material curType = b.getType();
        if (!curType.isAir() && curType != Material.CAVE_AIR && curType != Material.VOID_AIR
                && !breach.raiderPlacedBlocks.containsKey(key)) {
            breach.recordIfAbsent(key, new BreachedBlock(b.getLocation().clone(), b.getBlockData().clone()));
        }
        breach.raiderPlacedBlocks.put(key, b.getLocation().clone());
    }

    @EventHandler(priority = EventPriority.NORMAL, ignoreCancelled = true)
    public void onPrivateBlockBurn(BlockBurnEvent event) {
        Location loc = event.getBlock().getLocation();
        if (plugin.privateBlocks.getPlacedCoreAt(loc) != null || plugin.privateBlocks.getProtectingBlock(loc) != null) {
            event.setCancelled(true);
        }
    }

    @EventHandler(priority = EventPriority.NORMAL, ignoreCancelled = true)
    public void onPrivateBlockIgnite(BlockIgniteEvent event) {
        Location loc = event.getBlock().getLocation();
        if (plugin.privateBlocks.getPlacedCoreAt(loc) != null) {
            event.setCancelled(true);
            return;
        }
        PlacedPrivateBlock dstPb = plugin.privateBlocks.getProtectingBlock(loc);
        if (dstPb == null) return;
        if (event.getPlayer() != null) {
            if (!plugin.isAuthenticated(event.getPlayer()) || !plugin.clans.canAccessZone(event.getPlayer().getUniqueId(), dstPb)) {
                event.setCancelled(true);
            }
            return;
        }
        if (event.getIgnitingEntity() instanceof Player p) {
            if (!plugin.isAuthenticated(p) || !plugin.clans.canAccessZone(p.getUniqueId(), dstPb)) {
                event.setCancelled(true);
            }
            return;
        }
        if (event.getIgnitingEntity() instanceof Projectile proj && proj.getShooter() instanceof Player p) {
            if (!plugin.isAuthenticated(p) || !plugin.clans.canAccessZone(p.getUniqueId(), dstPb)) {
                event.setCancelled(true);
            }
            return;
        }
        if (event.getCause() != BlockIgniteEvent.IgniteCause.SPREAD
                && event.getCause() != BlockIgniteEvent.IgniteCause.LAVA
                && event.getCause() != BlockIgniteEvent.IgniteCause.LIGHTNING
                && event.getIgnitingBlock() != null
                && sameOwnerOrClan(plugin.privateBlocks.getProtectingBlock(event.getIgnitingBlock().getLocation()), dstPb)) {
            return;
        }
        event.setCancelled(true);
    }

    @EventHandler(priority = EventPriority.NORMAL, ignoreCancelled = true)
    public void onPrivateDispense(BlockDispenseEvent event) {
        if (event.getBlock().getBlockData() instanceof Directional dir) {
            Block target = event.getBlock().getRelative(dir.getFacing());
            PlacedPrivateBlock dstPb = plugin.privateBlocks.getProtectingBlock(target.getLocation());
            if (dstPb == null) return;
            PlacedPrivateBlock srcPb = plugin.privateBlocks.getProtectingBlock(event.getBlock().getLocation());
            if (srcPb == null || !sameOwnerOrClan(srcPb, dstPb)) {
                event.setCancelled(true);
            }
        }
    }

    @EventHandler(priority = EventPriority.NORMAL, ignoreCancelled = true)
    public void onPrivateHopperMove(InventoryMoveItemEvent event) {
        Location srcLoc = event.getSource().getLocation();
        if (srcLoc == null || srcLoc.getWorld() == null) return;
        PlacedPrivateBlock srcPb = plugin.privateBlocks.getProtectingBlock(srcLoc);
        if (srcPb == null) return;
        Location dstLoc = event.getDestination().getLocation();
        PlacedPrivateBlock dstPb = (dstLoc != null && dstLoc.getWorld() != null) ? plugin.privateBlocks.getProtectingBlock(dstLoc) : null;
        if (dstPb == null || !sameOwnerOrClan(srcPb, dstPb)) {
            event.setCancelled(true);
        }
    }

    @EventHandler(priority = EventPriority.HIGHEST, ignoreCancelled = true)
    public void onProtectionCoreEntityInteractGuard(PlayerInteractEntityEvent event) {
        Entity target = event.getRightClicked();
        if (target instanceof ItemFrame || target instanceof ArmorStand || target instanceof org.bukkit.entity.Allay) {
            ItemStack item = event.getPlayer().getInventory().getItem(event.getHand());
            if (plugin.customItems.isProtectionCoreItem(item)) {
                event.setCancelled(true);
                plugin.hud.notice(event.getPlayer(), plugin.languages.tr(event.getPlayer(),
                    "§c[Приват] Ядро привата нельзя помещать в рамки или на стойки.",
                    "§c[Private] Protection Cores cannot be placed into item frames or armor stands."));
            }
        }
    }

    private UUID resolveCreeperTrigger(Creeper creeper) {
        if (creeper.getTarget() instanceof Player p) {
            return p.getUniqueId();
        }

        try {
            if (plugin.creeperTriggerKey != null) {
                var pdc = creeper.getPersistentDataContainer();
                if (pdc.has(plugin.creeperTriggerKey, org.bukkit.persistence.PersistentDataType.STRING)) {
                    String stored = pdc.get(plugin.creeperTriggerKey, org.bukkit.persistence.PersistentDataType.STRING);
                    if (stored != null && !stored.isBlank()) {
                        return UUID.fromString(stored);
                    }
                }
            }
        } catch (Exception ignored) {}

        double closestDistSq = 49.0;
        UUID nearest = null;
        for (Player p : creeper.getWorld().getPlayers()) {
            if (!p.isOnline() || p.isDead()) continue;
            double dSq = p.getLocation().distanceSquared(creeper.getLocation());
            if (dSq <= closestDistSq) {
                closestDistSq = dSq;
                nearest = p.getUniqueId();
            }
        }
        return nearest;
    }

    @EventHandler(priority = EventPriority.MONITOR, ignoreCancelled = true)
    public void onCreeperTarget(EntityTargetLivingEntityEvent event) {
        if (event.getEntity() instanceof Creeper creeper && plugin.creeperTriggerKey != null) {
            if (event.getTarget() instanceof Player player) {
                creeper.getPersistentDataContainer().set(plugin.creeperTriggerKey, org.bukkit.persistence.PersistentDataType.STRING, player.getUniqueId().toString());
            }
        }
    }

    @EventHandler(priority = EventPriority.MONITOR, ignoreCancelled = true)
    public void onCreeperDamage(EntityDamageByEntityEvent event) {
        if (event.getEntity() instanceof Creeper creeper && plugin.creeperTriggerKey != null) {
            Player damager = null;
            if (event.getDamager() instanceof Player p) {
                damager = p;
            } else if (event.getDamager() instanceof Projectile proj && proj.getShooter() instanceof Player p) {
                damager = p;
            }
            if (damager != null) {
                creeper.getPersistentDataContainer().set(plugin.creeperTriggerKey, org.bukkit.persistence.PersistentDataType.STRING, damager.getUniqueId().toString());
            }
        }
    }

    @EventHandler(priority = EventPriority.MONITOR, ignoreCancelled = true)
    public void onCreeperIgnite(PlayerInteractEntityEvent event) {
        if (event.getRightClicked() instanceof Creeper creeper && plugin.creeperTriggerKey != null) {
            ItemStack item = event.getPlayer().getInventory().getItem(event.getHand());
            if (item != null && (item.getType() == Material.FLINT_AND_STEEL || item.getType() == Material.FIRE_CHARGE)) {
                creeper.getPersistentDataContainer().set(plugin.creeperTriggerKey, org.bukkit.persistence.PersistentDataType.STRING, event.getPlayer().getUniqueId().toString());
            }
        }
    }

    @EventHandler(priority = EventPriority.NORMAL)
    public void onPrivateEntityExplode(EntityExplodeEvent event) {
        if (event.getLocation().getWorld().getName().equals("mine_world")) {
            event.blockList().clear();
            return;
        }

        event.blockList().removeIf(b -> plugin.privateBlocks.getPlacedCoreAt(b.getLocation()) != null);

        if (event.getEntity() instanceof Creeper creeper) {
            UUID triggerUuid = resolveCreeperTrigger(creeper);

            event.blockList().removeIf(b -> {
                PlacedPrivateBlock pb = plugin.privateBlocks.getProtectingBlock(b.getLocation());
                if (pb == null) return false;

                boolean canDamage = triggerUuid != null && plugin.clans.canAccessZone(triggerUuid, pb);
                return !canDamage;
            });
            return;
        }

        if (event.getEntity() instanceof TNTPrimed tnt) {
            boolean isRaidTnt = tnt.getPersistentDataContainer().has(plugin.raidTntKey, org.bukkit.persistence.PersistentDataType.BYTE);
            if (!isRaidTnt) {
                // Plain TNT never damages private zones and never chain-ignites Raid TNT
                event.blockList().removeIf(b -> plugin.privateBlocks.getProtectingBlock(b.getLocation()) != null
                    || plugin.activeRaidTntBlocks.containsKey(plugin.privateBlocks.blockKey(b.getLocation())));
                return;
            }

            Set<Block> targets = new java.util.LinkedHashSet<>(event.blockList());
            Block centerBlock = event.getLocation().getBlock();
            boolean inLiquid = tnt.isInWater() || centerBlock.isLiquid();
            if (!inLiquid) {
                for (BlockFace face : new BlockFace[] { BlockFace.UP, BlockFace.DOWN, BlockFace.NORTH, BlockFace.SOUTH, BlockFace.EAST, BlockFace.WEST }) {
                    if (centerBlock.getRelative(face).isLiquid()) {
                        inLiquid = true;
                        break;
                    }
                }
            }
            for (int dx = -3; dx <= 3; dx++) {
                for (int dy = -3; dy <= 3; dy++) {
                    for (int dz = -3; dz <= 3; dz++) {
                        int distSq = dx * dx + dy * dy + dz * dz;
                        if (distSq > 9) continue;
                        Block cand = centerBlock.getRelative(dx, dy, dz);
                        if (cand.getType().isAir() || cand.isLiquid()) continue;
                        String candKey = plugin.privateBlocks.blockKey(cand.getLocation());
                        if (plugin.activeRaidTntBlocks.containsKey(candKey)) {
                            targets.add(cand);
                            continue;
                        }
                        PlacedPrivateBlock candPb = plugin.privateBlocks.getProtectingBlock(cand.getLocation());
                        if (candPb == null || !plugin.activeBreaches.containsKey(candPb.id)) continue;
                        String candMat = cand.getType().name();
                        if (inLiquid || ((PrivateRules.isHighBlastRaidBreakable(candMat) || PrivateRules.isRaidLootContainer(candMat)) && distSq <= 5)) {
                            targets.add(cand);
                        }
                    }
                }
            }

            // Trigger chain reaction on adjacent placed Raid TNT blocks
            for (Block b : new ArrayList<>(targets)) {
                String key = plugin.privateBlocks.blockKey(b.getLocation());
                if (plugin.activeRaidTntBlocks.containsKey(key)) {
                    String chainZone = plugin.activeRaidTntBlocks.remove(key);
                    targets.remove(b);
                    event.blockList().remove(b);
                    Location chainLoc = b.getLocation().clone().add(0.5, 0.0, 0.5);
                    plugin.raids.clearRaidBlock(b);
                    TNTPrimed chainTnt = (TNTPrimed) b.getWorld().spawn(chainLoc, TNTPrimed.class);
                    chainTnt.setFuseTicks(15);
                    chainTnt.getPersistentDataContainer().set(plugin.raidTntKey, org.bukkit.persistence.PersistentDataType.BYTE, (byte) 1);
                    if (chainZone != null) {
                        chainTnt.getPersistentDataContainer().set(plugin.breachZoneKey, org.bukkit.persistence.PersistentDataType.STRING, chainZone);
                    }
                }
            }

            boolean damagedProtectedZone = false;
            for (Block b : targets) {
                PlacedPrivateBlock pb = plugin.privateBlocks.getProtectingBlock(b.getLocation());
                if (pb == null) continue;

                event.blockList().remove(b);
                if (b.isLiquid() || plugin.privateBlocks.getPlacedCoreAt(b.getLocation()) != null) continue;

                ActiveBreach targetBreach = plugin.activeBreaches.get(pb.id);
                if (targetBreach == null) continue;

                String matName = b.getType().name();
                if (PrivateRules.isRaidLootContainer(matName)) {
                    plugin.raids.explodeRaidContainer(targetBreach, b);
                    damagedProtectedZone = true;
                } else if (PrivateRules.canTntDamageBlock(matName, false, true, true)) {
                    plugin.raids.recordBreachedBlockWithPartners(targetBreach, b, true, false);
                    damagedProtectedZone = true;
                }
            }
            if (damagedProtectedZone) {
                event.setYield(0.0f);
            }
            return;
        }

        event.blockList().removeIf(b -> plugin.privateBlocks.getProtectingBlock(b.getLocation()) != null
            || plugin.activeRaidTntBlocks.containsKey(plugin.privateBlocks.blockKey(b.getLocation())));
    }

    @EventHandler(priority = EventPriority.NORMAL)
    public void onPrivateBlockExplode(BlockExplodeEvent event) {
        if (event.getBlock().getWorld().getName().equals("mine_world")) {
            event.blockList().clear();
            return;
        }
        event.blockList().removeIf(b -> plugin.privateBlocks.getPlacedCoreAt(b.getLocation()) != null || plugin.privateBlocks.getProtectingBlock(b.getLocation()) != null);
    }

    @EventHandler(priority = EventPriority.NORMAL, ignoreCancelled = true)
    public void onPrivateHangingBreakByEntity(HangingBreakByEntityEvent event) {
        PlacedPrivateBlock pb = plugin.privateBlocks.getProtectingBlock(event.getEntity().getLocation());
        if (pb == null) return;

        Player actor = null;
        if (event.getRemover() instanceof Player p) {
            actor = p;
        } else if (event.getRemover() instanceof Projectile proj && proj.getShooter() instanceof Player p) {
            actor = p;
        }
        if (actor != null) {
            if (!plugin.isAuthenticated(actor) || !plugin.clans.canAccessZone(actor.getUniqueId(), pb)) {
                event.setCancelled(true);
            }
            return;
        }
        if (event.getRemover() instanceof Creeper creeper) {
            UUID trigger = resolveCreeperTrigger(creeper);
            if (trigger == null || !plugin.clans.canAccessZone(trigger, pb)) {
                event.setCancelled(true);
            }
        } else if (event.getRemover() instanceof TNTPrimed tnt) {
            UUID source = (tnt.getSource() instanceof Player p) ? p.getUniqueId() : null;
            if (source == null || !plugin.clans.canAccessZone(source, pb)) {
                event.setCancelled(true);
            }
        }
    }

    @EventHandler(priority = EventPriority.NORMAL, ignoreCancelled = true)
    public void onPrivateArmorStandDamage(EntityDamageByEntityEvent event) {
        if (event.getEntity() instanceof ArmorStand || event.getEntity() instanceof ItemFrame) {
            PlacedPrivateBlock pb = plugin.privateBlocks.getProtectingBlock(event.getEntity().getLocation());
            if (pb == null) return;

            Player actor = null;
            if (event.getDamager() instanceof Player p) {
                actor = p;
            } else if (event.getDamager() instanceof Projectile proj && proj.getShooter() instanceof Player p) {
                actor = p;
            }
            if (actor != null) {
                if (!plugin.isAuthenticated(actor) || !plugin.clans.canAccessZone(actor.getUniqueId(), pb)) {
                    event.setCancelled(true);
                }
                return;
            }
            if (event.getDamager() instanceof Creeper creeper) {
                UUID trigger = resolveCreeperTrigger(creeper);
                if (trigger == null || !plugin.clans.canAccessZone(trigger, pb)) {
                    event.setCancelled(true);
                }
            } else if (event.getDamager() instanceof TNTPrimed tnt) {
                UUID source = (tnt.getSource() instanceof Player p) ? p.getUniqueId() : null;
                if (source == null || !plugin.clans.canAccessZone(source, pb)) {
                    event.setCancelled(true);
                }
            }
        }
    }

    @EventHandler(priority = EventPriority.NORMAL, ignoreCancelled = true)
    public void onPrivatePistonExtend(org.bukkit.event.block.BlockPistonExtendEvent event) {
        PlacedPrivateBlock originPb = plugin.privateBlocks.getProtectingBlock(event.getBlock().getLocation());
        for (Block b : event.getBlocks()) {
            if (plugin.privateBlocks.getPlacedCoreAt(b.getLocation()) != null) {
                event.setCancelled(true);
                return;
            }
            PlacedPrivateBlock srcPb = plugin.privateBlocks.getProtectingBlock(b.getLocation());
            PlacedPrivateBlock dstPb = plugin.privateBlocks.getProtectingBlock(b.getRelative(event.getDirection()).getLocation());
            if ((dstPb != null && (originPb == null || !dstPb.id.equals(originPb.id)))
                || (srcPb != null && (originPb == null || !srcPb.id.equals(originPb.id)))) {
                event.setCancelled(true);
                return;
            }
        }
        PlacedPrivateBlock headDst = plugin.privateBlocks.getProtectingBlock(event.getBlock().getRelative(event.getDirection()).getLocation());
        if (headDst != null && (originPb == null || !headDst.id.equals(originPb.id))) {
            event.setCancelled(true);
        }
    }

    @EventHandler(priority = EventPriority.NORMAL, ignoreCancelled = true)
    public void onPrivatePistonRetract(org.bukkit.event.block.BlockPistonRetractEvent event) {
        PlacedPrivateBlock originPb = plugin.privateBlocks.getProtectingBlock(event.getBlock().getLocation());
        for (Block b : event.getBlocks()) {
            if (plugin.privateBlocks.getPlacedCoreAt(b.getLocation()) != null) {
                event.setCancelled(true);
                return;
            }
            PlacedPrivateBlock srcPb = plugin.privateBlocks.getProtectingBlock(b.getLocation());
            PlacedPrivateBlock dstPb = plugin.privateBlocks.getProtectingBlock(b.getRelative(event.getDirection()).getLocation());
            if ((dstPb != null && (originPb == null || !dstPb.id.equals(originPb.id)))
                || (srcPb != null && (originPb == null || !srcPb.id.equals(originPb.id)))) {
                event.setCancelled(true);
                return;
            }
        }
    }

    @EventHandler
    public void onPrivateGuiClose(org.bukkit.event.inventory.InventoryCloseEvent event) {
        plugin.activeCoreGuis.remove(event.getPlayer().getUniqueId());
        plugin.activeGuiClickedCores.remove(event.getPlayer().getUniqueId());
    }
}
