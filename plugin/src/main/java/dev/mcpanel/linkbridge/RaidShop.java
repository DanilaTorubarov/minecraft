package dev.mcpanel.linkbridge;

import java.util.ArrayList;
import java.util.List;
import java.util.Locale;
import java.util.UUID;
import net.kyori.adventure.text.Component;
import org.bukkit.Sound;
import org.bukkit.Material;
import org.bukkit.entity.Player;
import org.bukkit.inventory.Inventory;
import org.bukkit.inventory.ItemStack;
import org.bukkit.inventory.meta.ItemMeta;

/** /raid shop. */
final class RaidShop {

    private final LinkBridgePlugin plugin;


    RaidShop(LinkBridgePlugin plugin) {
        this.plugin = plugin;
    }


    private void openRaidShopGui(Player player) {
        openRaidShopGui(player, false);
    }

    void openRaidShopGui(Player player, boolean silent) {
        UUID uuid = player.getUniqueId();
        String lang = plugin.languages.getPlayerLang(player);
        boolean en = Languages.isEnglish(lang);
        if (!silent) {
            plugin.hud.notice(player, en ? "§e[Raid] Opening Siege & Armory Depot..." : "§e[Рейд] Открытие оружейной...");
        }
        plugin.getServer().getScheduler().runTaskAsynchronously(plugin, () -> {
            long coins = 0L;
            var balResp = plugin.post(plugin.internalBase + "/balance", "{\"uuid\":\"" + uuid + "\"}", plugin.requestTimeout);
            if (balResp != null && balResp.statusCode() == 200) {
                coins = Accounts.parseBalanceCoins(balResp.body());
            }
            long finalCoins = coins;

            plugin.getServer().getScheduler().runTask(plugin, () -> {
                if (!player.isOnline()) return;

                RaidShopHolder holder = new RaidShopHolder(finalCoins);
                Inventory inv = org.bukkit.Bukkit.createInventory(holder, 27,
                    Component.text(en ? "§8Siege & Raiding Armory" : "§8Оружейная и рейды"));
                holder.setInventory(inv);

                ItemStack pane = new ItemStack(Material.GRAY_STAINED_GLASS_PANE);
                ItemMeta pm = pane.getItemMeta();
                if (pm != null) {
                    pm.displayName(Component.text(" "));
                    pane.setItemMeta(pm);
                }
                for (int i = 0; i < 27; i++) {
                    inv.setItem(i, pane.clone());
                }

                // Balance info header at slot 4
                ItemStack bal = new ItemStack(Material.GOLD_INGOT);
                ItemMeta bm = bal.getItemMeta();
                if (bm != null) {
                    bm.displayName(Component.text(en ? "§6§lYour Coin Balance" : "§6§lВаш баланс монет"));
                    bm.lore(en ? List.of(
                        Component.text(String.format(Locale.ROOT, "§7Available: §6%,d coins", finalCoins)),
                        Component.text("§7Required reserve: §e" + ServerRules.reserve(true) + " coins"),
                        Component.text("§7Blasted breaches auto-restore when raid expires!")
                    ) : List.of(
                        Component.text(String.format(Locale.ROOT, "§7В кармане: §6%,d монет", finalCoins)),
                        Component.text("§7Несгораемый резерв: §e" + ServerRules.reserve(false) + " монет"),
                        Component.text("§7Взорванные блоки восстанавливаются после рейда!")
                    ));
                    bal.setItemMeta(bm);
                }
                inv.setItem(4, bal);

                // Slot 11: Breach Charge (10,000c)
                ItemStack charge = plugin.customItems.createBreachChargeItem(1, lang);
                ItemMeta cm = charge.getItemMeta();
                if (cm != null) {
                    List<Component> lore = new ArrayList<>();
                    if (cm.hasLore() && cm.lore() != null) {
                        lore.addAll(cm.lore());
                    }
                    lore.add(Component.text("§8-----------------------------"));
                    lore.add(Component.text(String.format(Locale.ROOT, en ? "§7Price: §6%,d coins" : "§7Цена: §6%,d монет", RaidRules.chargePrice())));
                    lore.add(Component.text(en ? "§7Unlocks enemy chests for 5 minutes." : "§7Открывает вражеские сундуки на 5 минут."));
                    lore.add(Component.text(""));
                    if (finalCoins >= RaidRules.chargePrice() + ServerRules.current().serviceReserve()) {
                        lore.add(Component.text(en ? "§a§l▶ Click to Purchase!" : "§a§l▶ Нажмите, чтобы купить!"));
                    } else {
                        lore.add(Component.text(en ? "§cInsufficient coins (" + ServerRules.reserve(true) + "c reserve required)" : "§cНедостаточно монет (нужен резерв " + ServerRules.reserve(false) + "м)"));
                    }
                    cm.lore(lore);
                    charge.setItemMeta(cm);
                }
                inv.setItem(11, charge);

                // Slot 13: 1x Raid TNT (4,000c)
                ItemStack tnt1 = plugin.customItems.createRaidTntItem(1, lang);
                ItemMeta t1m = tnt1.getItemMeta();
                if (t1m != null) {
                    List<Component> lore = new ArrayList<>();
                    if (t1m.hasLore() && t1m.lore() != null) {
                        lore.addAll(t1m.lore());
                    }
                    lore.add(Component.text("§8-----------------------------"));
                    lore.add(Component.text(String.format(Locale.ROOT, en ? "§7Price: §6%,d coins §7(1 TNT)" : "§7Цена: §6%,d монет §7(1 шт.)", RaidRules.tntPrice())));
                    lore.add(Component.text(en ? "§7Breaches enemy perimeter walls & doors." : "§7Пробивает стены и двери вражеского привата."));
                    lore.add(Component.text(""));
                    if (finalCoins >= RaidRules.tntPrice() + ServerRules.current().serviceReserve()) {
                        lore.add(Component.text(en ? "§a§l▶ Click to Purchase 1x TNT" : "§a§l▶ Нажмите, чтобы купить 1 шт."));
                    } else {
                        lore.add(Component.text(en ? "§cInsufficient coins (" + ServerRules.reserve(true) + "c reserve required)" : "§cНедостаточно монет (нужен резерв " + ServerRules.reserve(false) + "м)"));
                    }
                    t1m.lore(lore);
                    tnt1.setItemMeta(t1m);
                }
                inv.setItem(13, tnt1);

                // Slot 15: 5x Raid TNT (75,000c)
                ItemStack tnt5 = plugin.customItems.createRaidTntItem(5, lang);
                ItemMeta t5m = tnt5.getItemMeta();
                if (t5m != null) {
                    List<Component> lore = new ArrayList<>();
                    if (t5m.hasLore() && t5m.lore() != null) {
                        lore.addAll(t5m.lore());
                    }
                    lore.add(Component.text("§8-----------------------------"));
                    lore.add(Component.text(String.format(Locale.ROOT, en ? "§7Price: §6%,d coins §7(5 TNT bundle)" : "§7Цена: §6%,d монет §7(набор 5 шт.)", RaidRules.tntPrice() * 5)));
                    lore.add(Component.text(en ? "§7Siege bundle to tear through fortified bases." : "§7Осадный набор для прорыва укреплённых баз."));
                    lore.add(Component.text(""));
                    if (finalCoins >= (RaidRules.tntPrice() * 5) + ServerRules.current().serviceReserve()) {
                        lore.add(Component.text(en ? "§a§l▶ Click to Purchase 5x TNT" : "§a§l▶ Нажмите, чтобы купить 5 шт."));
                    } else {
                        lore.add(Component.text(en ? "§cInsufficient coins (" + ServerRules.reserve(true) + "c reserve required)" : "§cНедостаточно монет (нужен резерв " + ServerRules.reserve(false) + "м)"));
                    }
                    t5m.lore(lore);
                    tnt5.setItemMeta(t5m);
                }
                inv.setItem(15, tnt5);

                player.openInventory(inv);
                player.playSound(player.getLocation(), Sound.ENTITY_TNT_PRIMED, 0.8f, 1.4f);
            });
        });
    }

    void handleRaidShopClick(Player player, RaidShopHolder holder, int slot) {
        boolean en = Languages.isEnglish(plugin.languages.getPlayerLang(player));
        if (slot == 11) {
            if (holder.getCoinBalance() < RaidRules.chargePrice() + ServerRules.current().serviceReserve()) {
                player.playSound(player.getLocation(), Sound.ENTITY_VILLAGER_NO, 1.0f, 0.8f);
                plugin.hud.notice(player, String.format(Locale.ROOT,
                    en ? "§c[Raid] You need %,d coins (including " + ServerRules.reserve(true) + "c reserve) to purchase a Breach Charge!"
                       : "§c[Рейд] Нужно %,d монет (с учётом резерва " + ServerRules.reserve(false) + "м) для покупки Пробивного заряда!",
                    RaidRules.chargePrice() + ServerRules.current().serviceReserve()));
                return;
            }
            raidCommand(player, new String[]{"buy"});
            return;
        }

        if (slot == 13) {
            long price = RaidRules.tntPrice();
            if (holder.getCoinBalance() < price + ServerRules.current().serviceReserve()) {
                player.playSound(player.getLocation(), Sound.ENTITY_VILLAGER_NO, 1.0f, 0.8f);
                plugin.hud.notice(player, String.format(Locale.ROOT,
                    en ? "§c[Raid] You need %,d coins (including " + ServerRules.reserve(true) + "c reserve) to purchase Raid TNT!"
                       : "§c[Рейд] Нужно %,d монет (с учётом резерва " + ServerRules.reserve(false) + "м) для покупки Рейдового динамита!",
                    price + ServerRules.current().serviceReserve()));
                return;
            }
            raidCommand(player, new String[]{"tnt", "1"});
            return;
        }

        if (slot == 15) {
            long price = RaidRules.tntPrice() * 5;
            if (holder.getCoinBalance() < price + ServerRules.current().serviceReserve()) {
                player.playSound(player.getLocation(), Sound.ENTITY_VILLAGER_NO, 1.0f, 0.8f);
                plugin.hud.notice(player, String.format(Locale.ROOT,
                    en ? "§c[Raid] You need %,d coins (including " + ServerRules.reserve(true) + "c reserve) to purchase 5x Raid TNT bundle!"
                       : "§c[Рейд] Нужно %,d монет (с учётом резерва " + ServerRules.reserve(false) + "м) для покупки набора из 5 Рейдовых динамитов!",
                    price + ServerRules.current().serviceReserve()));
                return;
            }
            raidCommand(player, new String[]{"tnt", "5"});
            return;
        }
    }

    void raidCommand(Player player, String[] args) {
        String lang = plugin.languages.getPlayerLang(player);
        boolean en = Languages.isEnglish(lang);
        if (args.length == 0 || args[0].equalsIgnoreCase("gui") || args[0].equalsIgnoreCase("menu")) {
            openRaidShopGui(player);
            return;
        }
        if (args[0].equalsIgnoreCase("help")) {
            player.sendMessage(en ? "§6=== Base Raiding & Explosives ===" : "§6=== Рейды баз и взрывчатка ===");
            player.sendMessage(String.format(Locale.ROOT, en ? "§e/raid buy §7— Buy a Breach Charge (%,d coins)" : "§e/raid buy §7— Купить Пробивной заряд (%,d монет)", RaidRules.chargePrice()));
            player.sendMessage(String.format(Locale.ROOT, en ? "§e/raid tnt [amount] §7— Buy TNT for breaching walls (%,d coins each)" : "§e/raid tnt [кол-во] §7— Купить динамит для стен (%,d монет/шт.)", RaidRules.tntPrice()));
            player.sendMessage(en ? "§eHow raiding works:" : "§eКак устроены рейды:");
            player.sendMessage(en ? "§7• Place TNT against enemy bases to blast open doors, trapdoors, and walls!" : "§7• Ставьте рейдовый динамит у чужой базы, чтобы взрывать двери, люки и стены!");
            player.sendMessage(en ? "§7• Arm a Breach Charge to unlock enemy chests for 5 minutes." : "§7• Активируйте Пробивной заряд, чтобы открыть чужие сундуки на 5 минут.");
            player.sendMessage(en ? "§7• Without a raid you cannot open doors or chests. In a raid you can open only chests." : "§7• Без рейда двери и сундуки закрыты. Во время рейда открываются только сундуки.");
            player.sendMessage(en ? "§a• 100% Auto-Regeneration: When 5m breach expires, blasted breach restores automatically!" : "§a• Авто-восстановление: через 5 мин после окончания рейда все блоки восстанавливаются!");
            return;
        }
        if (args[0].equalsIgnoreCase("tnt") || (args[0].equalsIgnoreCase("buy") && args.length >= 2 && args[1].equalsIgnoreCase("tnt"))) {
            int amount = 10;
            if (args[0].equalsIgnoreCase("tnt") && args.length >= 2) {
                try {
                    amount = Integer.parseInt(args[1].trim());
                } catch (Exception e) {
                    player.sendMessage(en ? "[Raid] Usage: /raid tnt <1-64>" : "[Рейд] Использование: /raid tnt <1-64>");
                    return;
                }
            } else if (args[0].equalsIgnoreCase("buy") && args.length >= 3) {
                try {
                    amount = Integer.parseInt(args[2].trim());
                } catch (Exception e) {
                    player.sendMessage(en ? "[Raid] Usage: /raid buy tnt <1-64>" : "[Рейд] Использование: /raid buy tnt <1-64>");
                    return;
                }
            }
            if (amount < 1 || amount > 64) {
                plugin.hud.notice(player, en ? "[Raid] Amount must be between 1 and 64." : "[Рейд] Количество должно быть от 1 до 64.");
                return;
            }
            int finalAmount = amount;
            long expectedPrice = finalAmount * RaidRules.tntPrice();
            plugin.hud.notice(player, String.format(Locale.ROOT, en ? "[Raid] Purchasing %dx TNT for %,d coins..." : "[Рейд] Покупаем %d шт. Рейдового динамита за %,d монет...", finalAmount, expectedPrice));
            plugin.shopPurchases.startPurchase(player, "tnt", finalAmount, null);
            return;
        }
        if (args[0].equalsIgnoreCase("buy")) {
            plugin.hud.notice(player, en ? "[Raid] Purchasing Breach Charge..." : "[Рейд] Покупаем Пробивной заряд...");
            plugin.shopPurchases.startPurchase(player, "breach", 1, null);
            return;
        }
        player.sendMessage(en ? "[Raid] Usage: /raid [buy|tnt|help]" : "[Рейд] Использование: /raid [buy|tnt|help]");
    }
}
