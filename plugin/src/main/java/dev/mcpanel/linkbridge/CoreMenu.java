package dev.mcpanel.linkbridge;

import java.util.List;
import java.util.Locale;
import net.kyori.adventure.text.Component;
import org.bukkit.Sound;
import org.bukkit.Material;
import org.bukkit.entity.Player;
import org.bukkit.inventory.Inventory;
import org.bukkit.inventory.ItemStack;
import org.bukkit.inventory.meta.ItemMeta;

/** The menu of a placed core and its fuel. */
final class CoreMenu {

    private final LinkBridgePlugin plugin;


    CoreMenu(LinkBridgePlugin plugin) {
        this.plugin = plugin;
    }


    void openCoreGui(Player player, PlacedPrivateBlock clickedCore) {
        PlacedPrivateBlock core = clickedCore.clusterPrimary != null ? clickedCore.clusterPrimary : clickedCore;
        int chunks = PrivateRules.radiusToChunks(core.radius);
        boolean en = Languages.isEnglish(plugin.languages.getPlayerLang(player));
        String title = en
            ? "Core #" + core.blockIndex + " (" + core.clusterCoreCount + "/3 cores, " + chunks + "x" + chunks + " chunks)"
            : "Ядро #" + core.blockIndex + " (" + core.clusterCoreCount + "/3 ядра, " + chunks + "×" + chunks + " чанков)";
        org.bukkit.inventory.Inventory inv = org.bukkit.Bukkit.createInventory(null, 27, Component.text(title));
        plugin.activeCoreGuis.put(player.getUniqueId(), core);
        plugin.activeGuiClickedCores.put(player.getUniqueId(), clickedCore);
        updateCoreGuiItems(player, inv, core);
        player.openInventory(inv);
    }

    void updateCoreGuiItems(Player player, org.bukkit.inventory.Inventory inv, PlacedPrivateBlock core) {
        boolean en = player != null && Languages.isEnglish(plugin.languages.getPlayerLang(player));
        int size = PrivateRules.radiusToSize(core.radius);
        int chunks = PrivateRules.radiusToChunks(core.radius);
        int cores = core.clusterCoreCount;
        boolean inMap = FuelRules.isInsideRenderedMap(core.world, core.x, core.z);
        int r1 = FuelRules.fuelRadius(cores, 1, inMap), c1 = PrivateRules.radiusToChunks(r1), s1 = PrivateRules.radiusToSize(r1);
        int r2 = FuelRules.fuelRadius(cores, 2, inMap), c2 = PrivateRules.radiusToChunks(r2), s2 = PrivateRules.radiusToSize(r2);
        int r3 = FuelRules.fuelRadius(cores, 3, inMap), c3 = PrivateRules.radiusToChunks(r3), s3 = PrivateRules.radiusToSize(r3);
        int r4 = FuelRules.fuelRadius(cores, 4, inMap), c4 = PrivateRules.radiusToChunks(r4), s4 = PrivateRules.radiusToSize(r4);
        ItemStack info = new ItemStack(Material.LODESTONE);
        ItemMeta im = info.getItemMeta();
        im.displayName(Component.text(en ? "§6§lProtection Core Info" : "§6§lИнформация о ядре привата"));
        im.lore(en ? List.of(
            Component.text("§7Owner: §f" + core.ownerName + " §7| Cores: §e" + cores + "/3 (Shared Fuel)"),
            Component.text(String.format(Locale.ROOT, "§7Active Size: §e%dx%d blocks §7(%dx%d chunks, Full Height)", size, size, chunks, chunks)),
            Component.text("§7Active Tier: §bTier " + core.fuelTier),
            Component.text("§7Total Fuel: " + (core.fuelSeconds > 0 ? "§a" + ExpeditionRules.formatDuration(core.fuelSeconds) : "§c00:00 (Inactive)")),
            Component.text("§7Fuel Queue:"),
            Component.text("  §d• Tier 4: §f" + ExpeditionRules.formatDuration(core.tier4Seconds) + (core.tier4Seconds > 0 ? " §a[ACTIVE]" : "")),
            Component.text("  §c• Tier 3: §f" + ExpeditionRules.formatDuration(core.tier3Seconds) + (core.tier4Seconds == 0 && core.tier3Seconds > 0 ? " §a[ACTIVE]" : "")),
            Component.text("  §b• Tier 2: §f" + ExpeditionRules.formatDuration(core.tier2Seconds) + (core.tier4Seconds == 0 && core.tier3Seconds == 0 && core.tier2Seconds > 0 ? " §a[ACTIVE]" : "")),
            Component.text("  §6• Tier 1: §f" + ExpeditionRules.formatDuration(core.tier1Seconds) + (core.tier4Seconds == 0 && core.tier3Seconds == 0 && core.tier2Seconds == 0 && core.tier1Seconds > 0 ? " §a[ACTIVE]" : "")),
            Component.text("§7Trusted Members: §f" + (core.members.isEmpty() ? "None" : core.members.size() + " players"))
        ) : List.of(
            Component.text("§7Владелец: §f" + core.ownerName + " §7| Ядра: §e" + cores + "/3 (общее топливо)"),
            Component.text(String.format(Locale.ROOT, "§7Размер зоны: §e%d×%d блоков §7(%d×%d чанков, вся высота)", size, size, chunks, chunks)),
            Component.text("§7Активный уровень: §b" + core.fuelTier + " ур."),
            Component.text("§7Всего топлива: " + (core.fuelSeconds > 0 ? "§a" + ExpeditionRules.formatDuration(core.fuelSeconds) : "§c00:00 (неактивно)")),
            Component.text("§7Очередь топлива:"),
            Component.text("  §d• 4 ур.: §f" + ExpeditionRules.formatDuration(core.tier4Seconds) + (core.tier4Seconds > 0 ? " §a[АКТИВНО]" : "")),
            Component.text("  §c• 3 ур.: §f" + ExpeditionRules.formatDuration(core.tier3Seconds) + (core.tier4Seconds == 0 && core.tier3Seconds > 0 ? " §a[АКТИВНО]" : "")),
            Component.text("  §b• 2 ур.: §f" + ExpeditionRules.formatDuration(core.tier2Seconds) + (core.tier4Seconds == 0 && core.tier3Seconds == 0 && core.tier2Seconds > 0 ? " §a[АКТИВНО]" : "")),
            Component.text("  §6• 1 ур.: §f" + ExpeditionRules.formatDuration(core.tier1Seconds) + (core.tier4Seconds == 0 && core.tier3Seconds == 0 && core.tier2Seconds == 0 && core.tier1Seconds > 0 ? " §a[АКТИВНО]" : "")),
            Component.text("§7Участники: §f" + (core.members.isEmpty() ? "Нет" : core.members.size() + " игр."))
        ));
        info.setItemMeta(im);
        inv.setItem(4, info);

        // Tier 1: Ember Shard (Slot 10)
        ItemStack t1 = new ItemStack(Material.RAW_COPPER);
        ItemMeta t1m = t1.getItemMeta();
        t1m.displayName(Component.text(String.format(Locale.ROOT, en ? "§6§lTier 1: Ember Shard (%dx%d Chunks)" : "§6§l1 ур.: Угольный осколок (%d×%d чанк.)", c1, c1)));
        boolean t1Active = core.tier4Seconds == 0 && core.tier3Seconds == 0 && core.tier2Seconds == 0 && core.tier1Seconds > 0;
        t1m.lore(en ? List.of(
            Component.text("§7Queued Time: §f" + ExpeditionRules.formatDuration(core.tier1Seconds) + (t1Active ? " §a[ACTIVE]" : (core.tier1Seconds > 0 ? " §e[QUEUED]" : " §8[EMPTY]"))),
            Component.text("§7Stored Crystals: §e" + (core.tier1Seconds / FuelRules.fuelDuration(1)) + " §7(+" + (core.tier1Seconds % FuelRules.fuelDuration(1)) + "s leftover)"),
            Component.text(""),
            Component.text("§e[Click] §7Withdraw 1 Crystal (-" + FuelRules.fuelHours(1) + "h)"),
            Component.text("§e[Shift-Click] §7Withdraw All Crystals")
        ) : List.of(
            Component.text("§7В очереди: §f" + ExpeditionRules.formatDuration(core.tier1Seconds) + (t1Active ? " §a[АКТИВНО]" : (core.tier1Seconds > 0 ? " §e[В ОЧЕРЕДИ]" : " §8[ПУСТО]"))),
            Component.text("§7Кристаллов: §e" + (core.tier1Seconds / FuelRules.fuelDuration(1)) + " §7(+" + (core.tier1Seconds % FuelRules.fuelDuration(1)) + "с остаток)"),
            Component.text(""),
            Component.text("§e[ЛКМ] §7Забрать 1 кристалл (-" + FuelRules.fuelHours(1) + "ч)"),
            Component.text("§e[Shift-ЛКМ] §7Забрать все кристаллы")
        ));
        t1.setItemMeta(t1m);
        inv.setItem(10, t1);

        // Tier 2: Cobalt Crystal (Slot 11)
        ItemStack t2 = new ItemStack(Material.PRISMARINE_CRYSTALS);
        ItemMeta t2m = t2.getItemMeta();
        t2m.displayName(Component.text(String.format(Locale.ROOT, en ? "§b§lTier 2: Cobalt Crystal (%dx%d Chunks)" : "§b§l2 ур.: Кобальтовый кристалл (%d×%d чанк.)", c2, c2)));
        boolean t2Active = core.tier4Seconds == 0 && core.tier3Seconds == 0 && core.tier2Seconds > 0;
        t2m.lore(en ? List.of(
            Component.text("§7Queued Time: §f" + ExpeditionRules.formatDuration(core.tier2Seconds) + (t2Active ? " §a[ACTIVE]" : (core.tier2Seconds > 0 ? " §e[QUEUED]" : " §8[EMPTY]"))),
            Component.text("§7Stored Crystals: §e" + (core.tier2Seconds / FuelRules.fuelDuration(2)) + " §7(+" + (core.tier2Seconds % FuelRules.fuelDuration(2)) + "s leftover)"),
            Component.text(""),
            Component.text("§e[Click] §7Withdraw 1 Crystal (-" + FuelRules.fuelHours(2) + "h)"),
            Component.text("§e[Shift-Click] §7Withdraw All Crystals")
        ) : List.of(
            Component.text("§7В очереди: §f" + ExpeditionRules.formatDuration(core.tier2Seconds) + (t2Active ? " §a[АКТИВНО]" : (core.tier2Seconds > 0 ? " §e[В ОЧЕРЕДИ]" : " §8[ПУСТО]"))),
            Component.text("§7Кристаллов: §e" + (core.tier2Seconds / FuelRules.fuelDuration(2)) + " §7(+" + (core.tier2Seconds % FuelRules.fuelDuration(2)) + "с остаток)"),
            Component.text(""),
            Component.text("§e[ЛКМ] §7Забрать 1 кристалл (-" + FuelRules.fuelHours(2) + "ч)"),
            Component.text("§e[Shift-ЛКМ] §7Забрать все кристаллы")
        ));
        t2.setItemMeta(t2m);
        inv.setItem(11, t2);

        // Tier 3: Crimson Core (Slot 12)
        ItemStack t3 = new ItemStack(Material.REDSTONE);
        ItemMeta t3m = t3.getItemMeta();
        t3m.displayName(Component.text(String.format(Locale.ROOT, en ? "§c§lTier 3: Crimson Core (%dx%d Chunks)" : "§c§l3 ур.: Багровое ядро (%d×%d чанк.)", c3, c3)));
        boolean t3Active = core.tier4Seconds == 0 && core.tier3Seconds > 0;
        t3m.lore(en ? List.of(
            Component.text("§7Queued Time: §f" + ExpeditionRules.formatDuration(core.tier3Seconds) + (t3Active ? " §a[ACTIVE]" : (core.tier3Seconds > 0 ? " §e[QUEUED]" : " §8[EMPTY]"))),
            Component.text("§7Stored Crystals: §e" + (core.tier3Seconds / FuelRules.fuelDuration(3)) + " §7(+" + (core.tier3Seconds % FuelRules.fuelDuration(3)) + "s leftover)"),
            Component.text(""),
            Component.text("§e[Click] §7Withdraw 1 Crystal (-" + FuelRules.fuelHours(3) + "h)"),
            Component.text("§e[Shift-Click] §7Withdraw All Crystals")
        ) : List.of(
            Component.text("§7В очереди: §f" + ExpeditionRules.formatDuration(core.tier3Seconds) + (t3Active ? " §a[АКТИВНО]" : (core.tier3Seconds > 0 ? " §e[В ОЧЕРЕДИ]" : " §8[ПУСТО]"))),
            Component.text("§7Кристаллов: §e" + (core.tier3Seconds / FuelRules.fuelDuration(3)) + " §7(+" + (core.tier3Seconds % FuelRules.fuelDuration(3)) + "с остаток)"),
            Component.text(""),
            Component.text("§e[ЛКМ] §7Забрать 1 кристалл (-" + FuelRules.fuelHours(3) + "ч)"),
            Component.text("§e[Shift-ЛКМ] §7Забрать все кристаллы")
        ));
        t3.setItemMeta(t3m);
        inv.setItem(12, t3);

        // Tier 4: Astral Void Crystal (Slot 13)
        ItemStack t4 = new ItemStack(Material.ECHO_SHARD);
        ItemMeta t4m = t4.getItemMeta();
        t4m.displayName(Component.text(String.format(Locale.ROOT, en ? "§d§lTier 4: Astral Void Crystal (%dx%d Chunks)" : "§d§l4 ур.: Астральный кристалл (%d×%d чанк.)", c4, c4)));
        boolean t4Active = core.tier4Seconds > 0;
        t4m.lore(en ? List.of(
            Component.text("§7Queued Time: §f" + ExpeditionRules.formatDuration(core.tier4Seconds) + (t4Active ? " §a[ACTIVE]" : (core.tier4Seconds > 0 ? " §e[QUEUED]" : " §8[EMPTY]"))),
            Component.text("§7Stored Crystals: §e" + (core.tier4Seconds / FuelRules.fuelDuration(4)) + " §7(+" + (core.tier4Seconds % FuelRules.fuelDuration(4)) + "s leftover)"),
            Component.text(""),
            Component.text("§e[Click] §7Withdraw 1 Crystal (-" + FuelRules.fuelHours(4) + "h)"),
            Component.text("§e[Shift-Click] §7Withdraw All Crystals")
        ) : List.of(
            Component.text("§7В очереди: §f" + ExpeditionRules.formatDuration(core.tier4Seconds) + (t4Active ? " §a[АКТИВНО]" : (core.tier4Seconds > 0 ? " §e[В ОЧЕРЕДИ]" : " §8[ПУСТО]"))),
            Component.text("§7Кристаллов: §e" + (core.tier4Seconds / FuelRules.fuelDuration(4)) + " §7(+" + (core.tier4Seconds % FuelRules.fuelDuration(4)) + "с остаток)"),
            Component.text(""),
            Component.text("§e[ЛКМ] §7Забрать 1 кристалл (-" + FuelRules.fuelHours(4) + "ч)"),
            Component.text("§e[Shift-ЛКМ] §7Забрать все кристаллы")
        ));
        t4.setItemMeta(t4m);
        inv.setItem(13, t4);

        // Deposit Hopper (Slot 15)
        ItemStack fuelSlot = new ItemStack(Material.HOPPER);
        ItemMeta fm = fuelSlot.getItemMeta();
        fm.displayName(Component.text(en ? "§e§lDeposit Fuel Crystals" : "§e§lПополнить топливо"));
        fm.lore(en ? List.of(
            Component.text("§7• Click with a fuel crystal on your cursor"),
            Component.text("§7• Or click this hopper to use one from inventory"),
            Component.text("§7• Or shift-click any fuel crystal in your inventory"),
            Component.text(""),
            Component.text(String.format(Locale.ROOT, "§7Available Tiers (%d/3 cores):", cores)),
            Component.text(String.format(Locale.ROOT, "§6  - Ember Shard (T1): §7+" + FuelRules.fuelHours(1) + "h (%dx%d chunks / %dx%d)", c1, c1, s1, s1)),
            Component.text(String.format(Locale.ROOT, "§b  - Cobalt Crystal (T2): §7+" + FuelRules.fuelHours(2) + "h (%dx%d chunks / %dx%d)", c2, c2, s2, s2)),
            Component.text(String.format(Locale.ROOT, "§c  - Crimson Core (T3): §7+" + FuelRules.fuelHours(3) + "h (%dx%d chunks / %dx%d)", c3, c3, s3, s3)),
            Component.text(String.format(Locale.ROOT, "§d  - Astral Void Crystal (T4): §7+" + FuelRules.fuelHours(4) + "h (%dx%d chunks / %dx%d)", c4, c4, s4, s4))
        ) : List.of(
            Component.text("§7• Нажмите воронку с кристаллом на курсоре"),
            Component.text("§7• Или нажмите воронку, чтобы взять из инвентаря"),
            Component.text("§7• Или Shift-ЛКМ по кристаллу в инвентаре"),
            Component.text(""),
            Component.text(String.format(Locale.ROOT, "§7Радиусы по уровням (%d/3 ядра):", cores)),
            Component.text(String.format(Locale.ROOT, "§6  - Угольный осколок (1 ур.): §7+" + FuelRules.fuelHours(1) + "ч (%d×%d чанк. / %d×%d)", c1, c1, s1, s1)),
            Component.text(String.format(Locale.ROOT, "§b  - Кобальтовый кристалл (2 ур.): §7+" + FuelRules.fuelHours(2) + "ч (%d×%d чанк. / %d×%d)", c2, c2, s2, s2)),
            Component.text(String.format(Locale.ROOT, "§c  - Багровое ядро (3 ур.): §7+" + FuelRules.fuelHours(3) + "ч (%d×%d чанк. / %d×%d)", c3, c3, s3, s3)),
            Component.text(String.format(Locale.ROOT, "§d  - Астральный кристалл (4 ур.): §7+" + FuelRules.fuelHours(4) + "ч (%d×%d чанк. / %d×%d)", c4, c4, s4, s4))
        ));
        fuelSlot.setItemMeta(fm);
        inv.setItem(15, fuelSlot);

        ItemStack dismantle = new ItemStack(Material.BARRIER);
        ItemMeta dm = dismantle.getItemMeta();
        dm.displayName(Component.text(en ? "§c§lDismantle Core" : "§c§lСнять ядро привата"));
        dm.lore(en ? List.of(
            Component.text("§7Click to safely dismantle this core"),
            Component.text("§7and return it to your inventory.")
        ) : List.of(
            Component.text("§7Нажмите, чтобы безопасно снять ядро"),
            Component.text("§7и вернуть его в инвентарь.")
        ));
        dismantle.setItemMeta(dm);
        inv.setItem(22, dismantle);
    }

    boolean isInsideAnyClusterCore(int x, int z, PlacedPrivateBlock zonePrimary) {
        if (zonePrimary == null) return false;
        PlacedPrivateBlock primary = zonePrimary.effectivePrimary();
        if (plugin.spawnArea.isInSpawnZone(plugin.getServer().getWorld(primary.world), x, z)) return false;
        int effRadius = Math.max(8, primary.radius);
        for (PlacedPrivateBlock cand : plugin.placedPrivateBlocks.values()) {
            if (!cand.placed || !cand.world.equals(primary.world)) continue;
            if (cand.effectivePrimary() == primary && PrivateRules.isInside(x, z, cand.x, cand.z, effRadius)) {
                return true;
            }
        }
        return false;
    }

    void applyFuelDeposit(Player player, PlacedPrivateBlock core, int fuelTier, org.bukkit.inventory.Inventory topInv) {
        PlacedPrivateBlock liveCore = core.effectivePrimary();
        long addedSeconds = FuelRules.fuelDuration(fuelTier);
        long before = liveCore.getTierSeconds(fuelTier);
        liveCore.addFuel(fuelTier, addedSeconds);
        long actualAdded = Math.max(0L, liveCore.getTierSeconds(fuelTier) - before);
        plugin.privateBlocks.updateOwnedMetaFromBlock(liveCore);
        plugin.privateBlocks.syncPrivateFuelDeltaAsync(liveCore, fuelTier, actualAdded);
        player.playSound(player.getLocation(), org.bukkit.Sound.BLOCK_BEACON_POWER_SELECT, 1.0f, 1.0f);
        int chunks = PrivateRules.radiusToChunks(liveCore.radius);
        player.sendMessage(String.format(Locale.ROOT,
            plugin.languages.tr(player,
                "§a[Приват] Добавлено топливо %d ур. (+%s)! Активный уровень: %d ур. (%d×%d чанков) | Всего осталось: %s",
                "§a[Private] Deposited Tier %d fuel (+%s)! Current active tier: Tier %d (%dx%d chunks) | Total remaining: %s"),
            fuelTier, ExpeditionRules.formatDuration(actualAdded), liveCore.fuelTier, chunks, chunks, ExpeditionRules.formatDuration(liveCore.fuelSeconds)));
        if (topInv != null) {
            updateCoreGuiItems(player, topInv, liveCore);
        }
    }
}
