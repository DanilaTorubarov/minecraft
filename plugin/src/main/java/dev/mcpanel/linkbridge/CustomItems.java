package dev.mcpanel.linkbridge;

import java.util.ArrayList;
import java.util.List;
import java.util.UUID;
import net.kyori.adventure.text.Component;
import org.bukkit.Material;
import org.bukkit.NamespacedKey;
import org.bukkit.block.Block;
import org.bukkit.entity.Player;
import org.bukkit.inventory.ItemStack;
import org.bukkit.inventory.meta.ItemMeta;

/** The items the server invents: cores, fuel, pickaxes, raid charges. */
final class CustomItems {

    private final LinkBridgePlugin plugin;


    CustomItems(LinkBridgePlugin plugin) {
        this.plugin = plugin;
    }


    public ItemStack createProtectionCoreItem(int blockIndex) {
        return createProtectionCoreItem(blockIndex, null, null, "ru");
    }

    public ItemStack createProtectionCoreItem(int blockIndex, UUID ownerUuid, String ownerName) {
        return createProtectionCoreItem(blockIndex, ownerUuid, ownerName, "ru");
    }

    public ItemStack createProtectionCoreItem(int blockIndex, UUID ownerUuid, String ownerName, String lang) {
        boolean en = Languages.isEnglish(lang);
        ItemStack item = new ItemStack(Material.LODESTONE, 1);
        ItemMeta meta = item.getItemMeta();
        meta.displayName(Component.text(en ? "§6§l[Protection Core]" : "§6§l[Ядро привата]"));
        List<Component> lore = new ArrayList<>();
        lore.add(Component.text((en ? "§7Private Block #" : "§7Приватный блок №") + blockIndex));
        if (ownerName != null && !ownerName.isBlank()) {
            lore.add(Component.text(en
                ? "§7Owner: §f" + ownerName + " §8(Soulbound)"
                : "§7Владелец: §f" + ownerName + " §8(Привязан к аккаунту)"));
        }
        lore.add(Component.text(en
            ? "§ePlace on the ground to establish a private zone."
            : "§eПоставьте на землю, чтобы создать приватную зону."));
        lore.add(Component.text(en
            ? "§7Deposit fuel crystals to power and expand (1x1 up to 30x30 chunks)."
            : "§7Загружайте кристаллы топлива для питания и расширения (до 30×30 чанков)."));
        meta.lore(lore);
        var pdc = meta.getPersistentDataContainer();
        pdc.set(new NamespacedKey(plugin, "private_core"), org.bukkit.persistence.PersistentDataType.INTEGER, blockIndex);
        if (ownerUuid != null) {
            pdc.set(new NamespacedKey(plugin, "private_core_owner"), org.bukkit.persistence.PersistentDataType.STRING, ownerUuid.toString());
        }
        meta.setEnchantmentGlintOverride(true);
        item.setItemMeta(meta);
        return item;
    }

    boolean isProtectionCoreItem(ItemStack item) {
        return getProtectionCoreIndex(item) > 0;
    }

    int getProtectionCoreIndex(ItemStack item) {
        if (item == null || !item.hasItemMeta()) return 0;
        var pdc = item.getItemMeta().getPersistentDataContainer();
        var key = new NamespacedKey(plugin, "private_core");
        if (pdc.has(key, org.bukkit.persistence.PersistentDataType.INTEGER)) {
            Integer val = pdc.get(key, org.bukkit.persistence.PersistentDataType.INTEGER);
            return val != null ? val : 0;
        }
        return 0;
    }

    UUID getProtectionCoreOwner(ItemStack item) {
        if (item == null || !item.hasItemMeta()) return null;
        var pdc = item.getItemMeta().getPersistentDataContainer();
        var key = new NamespacedKey(plugin, "private_core_owner");
        if (pdc.has(key, org.bukkit.persistence.PersistentDataType.STRING)) {
            String raw = pdc.get(key, org.bukkit.persistence.PersistentDataType.STRING);
            if (raw != null && !raw.isBlank()) {
                try { return UUID.fromString(raw); } catch (IllegalArgumentException ignored) {}
            }
        }
        return null;
    }

    public ItemStack createFuelCrystalItem(int tier) {
        return createFuelCrystalItem(tier, "ru");
    }

    public ItemStack createFuelCrystalItem(int tier, String lang) {
        boolean en = Languages.isEnglish(lang);
        Material mat = switch (tier) {
            case 1 -> Material.RAW_COPPER;
            case 2 -> Material.PRISMARINE_CRYSTALS;
            case 3 -> Material.REDSTONE;
            case 4 -> Material.ECHO_SHARD;
            default -> Material.COAL;
        };
        String name = en
            ? switch (tier) {
                case 1 -> "§6[Tier 1 Fuel: Ember Shard]";
                case 2 -> "§b[Tier 2 Fuel: Cobalt Crystal]";
                case 3 -> "§c[Tier 3 Fuel: Crimson Core]";
                case 4 -> "§d[Tier 4 Fuel: Astral Void Crystal]";
                default -> "§f[Fuel Crystal]";
            }
            : switch (tier) {
                case 1 -> "§6[Топливо 1 ур.: Угольный осколок]";
                case 2 -> "§b[Топливо 2 ур.: Кобальтовый кристалл]";
                case 3 -> "§c[Топливо 3 ур.: Багровое ядро]";
                case 4 -> "§d[Топливо 4 ур.: Астральный кристалл пустоты]";
                default -> "§f[Кристалл топлива]";
            };
        List<Component> lore = en
            ? switch (tier) {
                case 1 -> List.of(Component.text("§7Deposit in Protection Core:"), Component.text("§a+2 Hours Fuel (2x2 chunks / 32x32)"), Component.text("§8Exclusive Private Fuel"));
                case 2 -> List.of(Component.text("§7Deposit in Protection Core:"), Component.text("§a+3 Hours Fuel (5x5 chunks / 80x80)"), Component.text("§8Exclusive Private Fuel"));
                case 3 -> List.of(Component.text("§7Deposit in Protection Core:"), Component.text("§a+4 Hours Fuel (10x10 chunks / 160x160)"), Component.text("§8Exclusive Private Fuel"));
                case 4 -> List.of(Component.text("§7Deposit in Protection Core:"), Component.text("§a+6 Hours Fuel (16x16 chunks / 256x256 - MAX)"), Component.text("§8Exclusive Private Fuel"));
                default -> List.of(Component.text("§7Deposit in Protection Core for fuel"));
            }
            : switch (tier) {
                case 1 -> List.of(Component.text("§7Загрузите в Ядро привата:"), Component.text("§a+2 ч топлива (2×2 чанка / 32×32)"), Component.text("§8Топливо для приватов"));
                case 2 -> List.of(Component.text("§7Загрузите в Ядро привата:"), Component.text("§a+3 ч топлива (5×5 чанков / 80×80)"), Component.text("§8Топливо для приватов"));
                case 3 -> List.of(Component.text("§7Загрузите в Ядро привата:"), Component.text("§a+4 ч топлива (10×10 чанков / 160×160)"), Component.text("§8Топливо для приватов"));
                case 4 -> List.of(Component.text("§7Загрузите в Ядро привата:"), Component.text("§a+6 ч топлива (16×16 чанков / 256×256 — МАКС)"), Component.text("§8Топливо для приватов"));
                default -> List.of(Component.text("§7Загрузите в Ядро привата как топливо"));
            };
        ItemStack item = new ItemStack(mat, 1);
        ItemMeta meta = item.getItemMeta();
        meta.displayName(Component.text(name));
        meta.lore(lore);
        var pdc = meta.getPersistentDataContainer();
        pdc.set(new NamespacedKey(plugin, "fuel_tier"), org.bukkit.persistence.PersistentDataType.INTEGER, tier);
        meta.setEnchantmentGlintOverride(true);
        item.setItemMeta(meta);
        return item;
    }

    public ItemStack createProspectorPickaxeItem(int tier) {
        return createProspectorPickaxeItem(tier, "ru", null);
    }

    public ItemStack createProspectorPickaxeItem(int tier, String lang) {
        return createProspectorPickaxeItem(tier, lang, null);
    }

    public ItemStack createProspectorPickaxeItem(int tier, String lang, UUID ownerUuid) {
        boolean en = Languages.isEnglish(lang);
        Material mat = switch (tier) {
            case 1 -> Material.GOLDEN_PICKAXE;
            case 2 -> Material.IRON_PICKAXE;
            case 3 -> Material.DIAMOND_PICKAXE;
            case 4 -> Material.NETHERITE_PICKAXE;
            default -> Material.IRON_PICKAXE;
        };
        String name = PickaxeRules.pickaxeName(tier, en);
        ItemStack item = new ItemStack(mat, 1);
        ItemMeta meta = item.getItemMeta();
        meta.displayName(Component.text(name));
        meta.lore(en
            ? List.of(
                Component.text("§7Prospector Mining Tool"),
                Component.text("§eCan harvest up to Tier " + tier + " fuel crystals."),
                Component.text("§8Exclusive Mining Dimension Tool")
            )
            : List.of(
                Component.text("§7Инструмент шахтёрской вылазки"),
                Component.text("§eДобывает кристаллы топлива до " + tier + " ур."),
                Component.text("§8Только для шахты (/mine)")
            ));
        var pdc = meta.getPersistentDataContainer();
        pdc.set(new NamespacedKey(plugin, "prospector_tier"), org.bukkit.persistence.PersistentDataType.INTEGER, tier);
        if (ownerUuid != null) {
            pdc.set(new NamespacedKey(plugin, "prospector_owner"), org.bukkit.persistence.PersistentDataType.STRING, ownerUuid.toString());
        }
        meta.setEnchantmentGlintOverride(true);
        item.setItemMeta(meta);
        return item;
    }

    void refreshCustomItemsForPlayer(Player player) {
        if (player == null || !player.isOnline()) return;
        String lang = plugin.languages.getPlayerLang(player);
        var inv = player.getInventory();
        ItemStack[] contents = inv.getContents();
        boolean changed = false;
        NamespacedKey coreKey = new NamespacedKey(plugin, "private_core");
        NamespacedKey coreOwnerKey = new NamespacedKey(plugin, "private_core_owner");
        NamespacedKey fuelKey = new NamespacedKey(plugin, "fuel_tier");
        NamespacedKey pickKey = new NamespacedKey(plugin, "prospector_tier");
        NamespacedKey chargeKey = new NamespacedKey(plugin, "breach_charge");
        NamespacedKey tntKey = new NamespacedKey(plugin, "raid_tnt");

        for (int i = 0; i < contents.length; i++) {
            ItemStack item = contents[i];
            if (item == null || item.isEmpty() || !item.hasItemMeta()) continue;
            ItemMeta meta = item.getItemMeta();
            var pdc = meta.getPersistentDataContainer();
            ItemStack proto = null;
            if (pdc.has(coreKey, org.bukkit.persistence.PersistentDataType.INTEGER)) {
                Integer idx = pdc.get(coreKey, org.bukkit.persistence.PersistentDataType.INTEGER);
                if (idx != null && idx > 0) {
                    String ownerRaw = pdc.get(coreOwnerKey, org.bukkit.persistence.PersistentDataType.STRING);
                    UUID ownerUuid = null;
                    if (ownerRaw != null && !ownerRaw.isBlank()) {
                        try { ownerUuid = UUID.fromString(ownerRaw); } catch (IllegalArgumentException ignored) {}
                    }
                    String ownerName = ownerUuid != null ? plugin.names.getOrDefault(ownerUuid, player.getName()) : player.getName();
                    proto = createProtectionCoreItem(idx, ownerUuid, ownerName, lang);
                }
            } else if (pdc.has(fuelKey, org.bukkit.persistence.PersistentDataType.INTEGER)) {
                Integer tier = pdc.get(fuelKey, org.bukkit.persistence.PersistentDataType.INTEGER);
                if (tier != null && tier >= 1 && tier <= 4) {
                    proto = createFuelCrystalItem(tier, lang);
                }
            } else if (pdc.has(pickKey, org.bukkit.persistence.PersistentDataType.INTEGER)) {
                Integer tier = pdc.get(pickKey, org.bukkit.persistence.PersistentDataType.INTEGER);
                if (tier != null && tier >= 1 && tier <= 4) {
                    proto = createProspectorPickaxeItem(tier, lang);
                }
            } else if (pdc.has(chargeKey, org.bukkit.persistence.PersistentDataType.BYTE)) {
                proto = createBreachChargeItem(1, lang);
            } else if (pdc.has(tntKey, org.bukkit.persistence.PersistentDataType.BYTE)) {
                proto = createRaidTntItem(1, lang);
            }
            if (proto != null && proto.hasItemMeta()) {
                ItemMeta protoMeta = proto.getItemMeta();
                meta.displayName(protoMeta.displayName());
                meta.lore(protoMeta.lore());
                item.setItemMeta(meta);
                changed = true;
            }
        }
        if (changed) {
            player.updateInventory();
        }
    }

    public ItemStack createBreachChargeItem(int amount) {
        return createBreachChargeItem(amount, "ru");
    }

    public ItemStack createBreachChargeItem(int amount, String lang) {
        boolean en = Languages.isEnglish(lang);
        ItemStack item = new ItemStack(Material.TNT, amount);
        ItemMeta meta = item.getItemMeta();
        meta.displayName(Component.text(en ? "§c§lBreach Charge" : "§c§lПробивной заряд"));
        meta.lore(en
            ? List.of(
                Component.text("§7Tactical breaching explosive."),
                Component.text("§7Right-click on an enemy private zone to arm."),
                Component.text("§7Detonates after 10s fuse:"),
                Component.text("§7• Blasts an entry breach (3-block radius)"),
                Component.text("§7• Unlocks containers for 5 minutes"),
                Component.text("§a• 100% Auto-Regeneration when breach expires!")
            )
            : List.of(
                Component.text("§7Тактический штурмовой заряд."),
                Component.text("§7ПКМ в чужом привате для установки."),
                Component.text("§7Детонирует через 10 сек.:"),
                Component.text("§7• Пробивает проход (радиус 3 блока)"),
                Component.text("§7• Открывает доступ к сундукам на 5 минут"),
                Component.text("§a• 100% автовосстановление после окончания рейда!")
            ));
        meta.getPersistentDataContainer().set(new NamespacedKey(plugin, "breach_charge"), org.bukkit.persistence.PersistentDataType.BYTE, (byte) 1);
        meta.setEnchantmentGlintOverride(true);
        item.setItemMeta(meta);
        return item;
    }

    public ItemStack createRaidTntItem(int amount) {
        return createRaidTntItem(amount, "ru");
    }

    public ItemStack createRaidTntItem(int amount, String lang) {
        boolean en = Languages.isEnglish(lang);
        ItemStack item = new ItemStack(Material.TNT, amount);
        ItemMeta meta = item.getItemMeta();
        meta.displayName(Component.text(en ? "§c§lRaid TNT" : "§c§lРейдовый динамит"));
        meta.lore(en
            ? List.of(
                Component.text("§7Tactical breaching explosive."),
                Component.text("§7Place inside an active raid zone to blast open inner walls & doors!"),
                Component.text("§a• 100% Auto-Regeneration after raid expires.")
            )
            : List.of(
                Component.text("§7Тактический взрывпакет для рейда."),
                Component.text("§7Ставьте внутри активной зоны прорыва, чтобы взорвать стены и двери!"),
                Component.text("§a• 100% автовосстановление после окончания рейда.")
            ));
        meta.getPersistentDataContainer().set(new NamespacedKey(plugin, "raid_tnt"), org.bukkit.persistence.PersistentDataType.BYTE, (byte) 1);
        meta.setEnchantmentGlintOverride(true);
        item.setItemMeta(meta);
        return item;
    }

    public boolean isRaidTnt(ItemStack item) {
        if (item == null || !item.hasItemMeta()) return false;
        return item.getItemMeta().getPersistentDataContainer().has(new NamespacedKey(plugin, "raid_tnt"), org.bukkit.persistence.PersistentDataType.BYTE);
    }

    int getFuelCrystalTier(ItemStack item) {
        if (item == null || !item.hasItemMeta()) return 0;
        var pdc = item.getItemMeta().getPersistentDataContainer();
        var key = new NamespacedKey(plugin, "fuel_tier");
        if (pdc.has(key, org.bukkit.persistence.PersistentDataType.INTEGER)) {
            Integer val = pdc.get(key, org.bukkit.persistence.PersistentDataType.INTEGER);
            return val != null ? val : 0;
        }
        return 0;
    }
}
