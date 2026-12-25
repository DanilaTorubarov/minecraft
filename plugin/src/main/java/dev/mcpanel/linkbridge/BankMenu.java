package dev.mcpanel.linkbridge;

import java.net.http.HttpResponse;
import java.util.ArrayList;
import java.util.List;
import java.util.Locale;
import java.util.UUID;
import net.kyori.adventure.text.Component;
import org.bukkit.Sound;
import org.bukkit.Material;
import org.bukkit.entity.Player;
import org.bukkit.event.EventHandler;
import org.bukkit.event.Listener;
import org.bukkit.event.inventory.InventoryClickEvent;
import org.bukkit.inventory.Inventory;
import org.bukkit.inventory.InventoryHolder;
import org.bukkit.inventory.ItemStack;
import org.bukkit.inventory.meta.ItemMeta;

/** /balance and /bank. */
final class BankMenu implements Listener {

    private final LinkBridgePlugin plugin;


    BankMenu(LinkBridgePlugin plugin) {
        this.plugin = plugin;
    }


    void showBalance(Player player) {
        UUID uuid = player.getUniqueId();
        if (!plugin.accounts.allowAttempt(uuid)) {
            player.sendMessage(plugin.languages.tr(player,
                "§e[Монеты] Подождите пару секунд и повторите.",
                "[Coins] Wait a few seconds and try again."));
            return;
        }
        boolean en = plugin.languages.isEnglish(player);
        plugin.getServer().getScheduler().runTaskAsynchronously(plugin, () -> {
            String message = en
                ? "[Coins] Balance unavailable. Try again shortly."
                : "§c[Монеты] Баланс временно недоступен. Попробуйте чуть позже.";
            // Flush this player's earnings before reading the shared balance. If
            // synchronisation fails, never show a plausible but stale number.
            synchronized (plugin.flushLock) {
                if (plugin.statistics.flush(uuid, plugin.requestTimeout) && plugin.economy.flushEconomy(plugin.requestTimeout)) {
                    HttpResponse<String> response = plugin.post(plugin.balanceUrl,
                        "{\"uuid\":\"" + uuid + "\"}", plugin.requestTimeout);
                    if (response != null && response.statusCode() == 200) {
                        try {
                            long coins = Long.parseLong(response.body().trim());
                            if (coins >= 0) {
                                message = en
                                    ? "[Coins] Balance: " + coins + " coins."
                                    : "§b[Монеты] Баланс в кармане: §f" + ScoreboardRules.formatCoins(coins) + " монет§b.";
                            }
                        } catch (NumberFormatException ignored) { }
                    }
                }
            }
            String reply = message;
            try {
                if (plugin.isEnabled()) plugin.getServer().getScheduler().runTask(plugin, () -> {
                    if (player.isOnline() && plugin.isAuthenticated(player)) player.sendMessage(reply);
                });
            } catch (Exception ignored) { }
        });
    }

    @EventHandler
    public void onBankGuiClick(InventoryClickEvent event) {
        if (!(event.getWhoClicked() instanceof Player player)) return;
        org.bukkit.inventory.InventoryHolder holder = event.getInventory().getHolder();
        if (!(holder instanceof BankGuiHolder bankHolder)) return;

        event.setCancelled(true);
        if (event.getClickedInventory() != event.getInventory()) return;

        int slot = event.getSlot();
        boolean en = Languages.isEnglish(plugin.languages.getPlayerLang(player));
        if (!bankHolder.isLinked()) {
            player.sendMessage(en
                ? "§c[Bank] Your Minecraft account is not linked to the web! Use /website link <code> first."
                : "§c[Банк] Ваш аккаунт не привязан к сайту! Сначала введите /website link <код>.");
            player.playSound(player.getLocation(), Sound.ENTITY_VILLAGER_NO, 1.0f, 1.0f);
            player.closeInventory();
            return;
        }

        if (slot == 10) {
            performBankAction(player, "deposit", 100);
        } else if (slot == 11) {
            performBankAction(player, "deposit", 1000);
        } else if (slot == 12) {
            if (bankHolder.getPocketCoins() > 0) {
                performBankAction(player, "deposit", bankHolder.getPocketCoins());
            } else {
                plugin.hud.notice(player, en ? "§c[Bank] You have no pocket coins to deposit." : "§c[Банк] В кармане нет монет для внесения.");
                player.playSound(player.getLocation(), Sound.ENTITY_VILLAGER_NO, 1.0f, 1.0f);
            }
        } else if (slot == 14) {
            performBankAction(player, "withdraw", 100);
        } else if (slot == 15) {
            performBankAction(player, "withdraw", 1000);
        } else if (slot == 16) {
            if (bankHolder.getBankCoins() > 0) {
                performBankAction(player, "withdraw", bankHolder.getBankCoins());
            } else {
                plugin.hud.notice(player, en ? "§c[Bank] You have no web bank coins to withdraw." : "§c[Банк] На счёте в веб-банке нет монет для снятия.");
                player.playSound(player.getLocation(), Sound.ENTITY_VILLAGER_NO, 1.0f, 1.0f);
            }
        }
    }

    void handleBankCommand(Player player, String[] args) {
        boolean en = Languages.isEnglish(plugin.languages.getPlayerLang(player));
        if (args.length == 0 || (args.length == 1 && (args[0].equalsIgnoreCase("gui") || args[0].equalsIgnoreCase("menu")))) {
            openBankGui(player);
            return;
        }
        if (args[0].equalsIgnoreCase("bal") || args[0].equalsIgnoreCase("balance") || args[0].equalsIgnoreCase("info")) {
            showBankBalance(player);
            return;
        }
        if (args[0].equalsIgnoreCase("deposit")) {
            if (args.length < 2) {
                player.sendMessage(en ? "§e[Bank] Usage: /bank deposit <amount|all>" : "§e[Банк] Использование: /bank deposit <сумма|all>");
                return;
            }
            if (args[1].equalsIgnoreCase("all")) {
                openBankGui(player);
                return;
            }
            try {
                long amount = Long.parseLong(args[1].trim());
                if (amount <= 0) throw new NumberFormatException();
                performBankAction(player, "deposit", amount);
            } catch (NumberFormatException e) {
                plugin.hud.notice(player, en ? "§c[Bank] Please provide a valid positive amount." : "§c[Банк] Введите положительное число.");
            }
            return;
        }
        if (args[0].equalsIgnoreCase("withdraw")) {
            if (args.length < 2) {
                player.sendMessage(en ? "§e[Bank] Usage: /bank withdraw <amount|all>" : "§e[Банк] Использование: /bank withdraw <сумма|all>");
                return;
            }
            if (args[1].equalsIgnoreCase("all")) {
                openBankGui(player);
                return;
            }
            try {
                long amount = Long.parseLong(args[1].trim());
                if (amount <= 0) throw new NumberFormatException();
                performBankAction(player, "withdraw", amount);
            } catch (NumberFormatException e) {
                plugin.hud.notice(player, en ? "§c[Bank] Please provide a valid positive amount." : "§c[Банк] Введите положительное число.");
            }
            return;
        }
        player.sendMessage(en ? "§e[Bank] Usage: /bank (opens GUI) or /bank [deposit <amount>|withdraw <amount>|bal]" : "§e[Банк] Использование: /bank (меню) или /bank [deposit <сумма>|withdraw <сумма>|bal]");
    }

    private void showBankBalance(Player player) {
        UUID uuid = player.getUniqueId();
        plugin.getServer().getScheduler().runTaskAsynchronously(plugin, () -> {
            try {
                var body = new com.google.gson.JsonObject();
                body.addProperty("uuid", uuid.toString());
                var resp = plugin.post(plugin.bankStatusUrl, body.toString(), plugin.requestTimeout);
                if (resp != null && resp.statusCode() == 200) {
                    var obj = com.google.gson.JsonParser.parseString(resp.body()).getAsJsonObject();
                    boolean linked = obj.has("linked") && obj.get("linked").getAsBoolean();
                    long pocket = obj.has("pocket_coins") ? obj.get("pocket_coins").getAsLong() : 0;
                    long bank = obj.has("bank_coins") ? obj.get("bank_coins").getAsLong() : 0;
                    String username = obj.has("username") && !obj.get("username").isJsonNull() ? obj.get("username").getAsString() : "";

                    plugin.getServer().getScheduler().runTask(plugin, () -> {
                        if (!player.isOnline()) return;
                        boolean enNow = Languages.isEnglish(plugin.languages.getPlayerLang(player));
                        if (enNow) {
                            player.sendMessage("§6§l═══════════════════[ §eWeb Bank §6§l]═══════════════════");
                            player.sendMessage("§7 Pocket Coins: §a" + pocket + " §7(in-game trading & shops)");
                            player.sendMessage("§7 Web Bank: §b" + bank + " §7(web minigames & staking)");
                            if (linked) {
                                player.sendMessage("§7 Web Account: §f" + username + " §a(Linked)");
                            } else {
                                player.sendMessage("§7 Web Account: §cNot Linked §7(Link via /website link <code>)");
                            }
                            player.sendMessage("§6§l═════════════════════════════════════════════════");
                        } else {
                            player.sendMessage("§6§l═══════════════════[ §eВеб-банк §6§l]═══════════════════");
                            player.sendMessage("§7 В кармане: §a" + pocket + " §7(торговля и магазины в игре)");
                            player.sendMessage("§7 Веб-банк: §b" + bank + " §7(мини-игры и ставки на сайте)");
                            if (linked) {
                                player.sendMessage("§7 Веб-аккаунт: §f" + username + " §a(Привязан)");
                            } else {
                                player.sendMessage("§7 Веб-аккаунт: §cНе привязан §7(Привязка: /website link <код>)");
                            }
                            player.sendMessage("§6§l═════════════════════════════════════════════════");
                        }
                    });
                } else {
                    plugin.getServer().getScheduler().runTask(plugin, () -> {
                        if (player.isOnline()) plugin.hud.notice(player, plugin.languages.tr(player, "§c[Банк] Статус банка сейчас недоступен.", "§c[Bank] Bank status is currently unavailable."));
                    });
                }
            } catch (Exception e) {
                plugin.getLogger().warning("Failed to show bank balance: " + e.getMessage());
            }
        });
    }

    private void openBankGui(Player player) {
        UUID uuid = player.getUniqueId();
        plugin.getServer().getScheduler().runTaskAsynchronously(plugin, () -> {
            try {
                var body = new com.google.gson.JsonObject();
                body.addProperty("uuid", uuid.toString());
                var resp = plugin.post(plugin.bankStatusUrl, body.toString(), plugin.requestTimeout);
                if (resp != null && resp.statusCode() == 200) {
                    var obj = com.google.gson.JsonParser.parseString(resp.body()).getAsJsonObject();
                    boolean linked = obj.has("linked") && obj.get("linked").getAsBoolean();
                    long pocket = obj.has("pocket_coins") ? obj.get("pocket_coins").getAsLong() : 0;
                    long bank = obj.has("bank_coins") ? obj.get("bank_coins").getAsLong() : 0;
                    String username = obj.has("username") && !obj.get("username").isJsonNull() ? obj.get("username").getAsString() : "";

                    plugin.getServer().getScheduler().runTask(plugin, () -> {
                        if (!player.isOnline()) return;
                        boolean enNow = Languages.isEnglish(plugin.languages.getPlayerLang(player));
                        BankGuiHolder holder = new BankGuiHolder(pocket, bank, linked, username);
                        org.bukkit.inventory.Inventory inv = org.bukkit.Bukkit.createInventory(holder, 27,
                            net.kyori.adventure.text.Component.text(enNow ? "§1§lWeb Bank & Pocket" : "§1§lВеб-банк и карман"));
                        holder.setInventory(inv);

                        ItemStack bg = new ItemStack(Material.GRAY_STAINED_GLASS_PANE);
                        ItemMeta bgMeta = bg.getItemMeta();
                        if (bgMeta != null) {
                            bgMeta.displayName(net.kyori.adventure.text.Component.text(" "));
                            bg.setItemMeta(bgMeta);
                        }
                        for (int i = 0; i < 27; i++) {
                            inv.setItem(i, bg);
                        }

                        // Slot 13: Overview
                        ItemStack overview = new ItemStack(Material.NETHER_STAR);
                        ItemMeta ovm = overview.getItemMeta();
                        if (ovm != null) {
                            ovm.displayName(net.kyori.adventure.text.Component.text(enNow ? "§e§lBank & Pocket Overview" : "§e§lСводка банка и кармана"));
                            List<net.kyori.adventure.text.Component> lore = new ArrayList<>();
                            lore.add(net.kyori.adventure.text.Component.text(enNow
                                ? ("§7Pocket Money: §a" + pocket + " coins §8(in-game)")
                                : ("§7В кармане: §a" + pocket + " монет §8(в игре)")));
                            lore.add(net.kyori.adventure.text.Component.text(enNow
                                ? ("§7Web Bank: §b" + bank + " coins §8(minigames)")
                                : ("§7Веб-банк: §b" + bank + " монет §8(мини-игры)")));
                            lore.add(net.kyori.adventure.text.Component.text(linked
                                ? ((enNow ? "§7Linked Account: §f" : "§7Привязанный аккаунт: §f") + username)
                                : (enNow ? "§cAccount Not Linked (/website link)" : "§cАккаунт не привязан (/website link)")));
                            ovm.lore(lore);
                            overview.setItemMeta(ovm);
                        }
                        inv.setItem(13, overview);

                        // Slot 10: Deposit 100
                        ItemStack dep100 = new ItemStack(Material.GOLD_NUGGET);
                        ItemMeta d100m = dep100.getItemMeta();
                        if (d100m != null) {
                            d100m.displayName(net.kyori.adventure.text.Component.text(enNow ? "§a§lDeposit 100 Coins" : "§a§lВнести 100 монет"));
                            d100m.lore(enNow ? List.of(
                                net.kyori.adventure.text.Component.text("§7Move §f100 coins §7from pocket"),
                                net.kyori.adventure.text.Component.text("§7into your Web Bank account.")
                            ) : List.of(
                                net.kyori.adventure.text.Component.text("§7Перевести §f100 монет §7из кармана"),
                                net.kyori.adventure.text.Component.text("§7на счёт в Веб-банке.")
                            ));
                            dep100.setItemMeta(d100m);
                        }
                        inv.setItem(10, dep100);

                        // Slot 11: Deposit 1,000
                        ItemStack dep1k = new ItemStack(Material.GOLD_INGOT);
                        ItemMeta d1km = dep1k.getItemMeta();
                        if (d1km != null) {
                            d1km.displayName(net.kyori.adventure.text.Component.text(enNow ? "§a§lDeposit 1,000 Coins" : "§a§lВнести 1,000 монет"));
                            d1km.lore(enNow ? List.of(
                                net.kyori.adventure.text.Component.text("§7Move §f1,000 coins §7from pocket"),
                                net.kyori.adventure.text.Component.text("§7into your Web Bank account.")
                            ) : List.of(
                                net.kyori.adventure.text.Component.text("§7Перевести §f1,000 монет §7из кармана"),
                                net.kyori.adventure.text.Component.text("§7на счёт в Веб-банке.")
                            ));
                            dep1k.setItemMeta(d1km);
                        }
                        inv.setItem(11, dep1k);

                        // Slot 12: Deposit All
                        ItemStack depAll = new ItemStack(Material.CHEST);
                        ItemMeta dallm = depAll.getItemMeta();
                        if (dallm != null) {
                            dallm.displayName(net.kyori.adventure.text.Component.text(enNow ? "§2§lDeposit ALL Coins" : "§2§lВнести ВСЕ монеты"));
                            dallm.lore(enNow ? List.of(
                                net.kyori.adventure.text.Component.text("§7Move all §a" + pocket + " coins §7from"),
                                net.kyori.adventure.text.Component.text("§7pocket into your Web Bank account.")
                            ) : List.of(
                                net.kyori.adventure.text.Component.text("§7Перевести все §a" + pocket + " монет §7из"),
                                net.kyori.adventure.text.Component.text("§7кармана в Веб-банк.")
                            ));
                            depAll.setItemMeta(dallm);
                        }
                        inv.setItem(12, depAll);

                        // Slot 14: Withdraw 100
                        ItemStack with100 = new ItemStack(Material.EMERALD);
                        ItemMeta w100m = with100.getItemMeta();
                        if (w100m != null) {
                            w100m.displayName(net.kyori.adventure.text.Component.text(enNow ? "§b§lWithdraw 100 Coins" : "§b§lСнять 100 монет"));
                            w100m.lore(enNow ? List.of(
                                net.kyori.adventure.text.Component.text("§7Move §f100 coins §7from Web Bank"),
                                net.kyori.adventure.text.Component.text("§7into your pocket money.")
                            ) : List.of(
                                net.kyori.adventure.text.Component.text("§7Перевести §f100 монет §7из Веб-банка"),
                                net.kyori.adventure.text.Component.text("§7в карман.")
                            ));
                            with100.setItemMeta(w100m);
                        }
                        inv.setItem(14, with100);

                        // Slot 15: Withdraw 1,000
                        ItemStack with1k = new ItemStack(Material.EMERALD_BLOCK);
                        ItemMeta w1km = with1k.getItemMeta();
                        if (w1km != null) {
                            w1km.displayName(net.kyori.adventure.text.Component.text(enNow ? "§b§lWithdraw 1,000 Coins" : "§b§lСнять 1,000 монет"));
                            w1km.lore(enNow ? List.of(
                                net.kyori.adventure.text.Component.text("§7Move §f1,000 coins §7from Web Bank"),
                                net.kyori.adventure.text.Component.text("§7into your pocket money.")
                            ) : List.of(
                                net.kyori.adventure.text.Component.text("§7Перевести §f1,000 монет §7из Веб-банка"),
                                net.kyori.adventure.text.Component.text("§7в карман.")
                            ));
                            with1k.setItemMeta(w1km);
                        }
                        inv.setItem(15, with1k);

                        // Slot 16: Withdraw All
                        ItemStack withAll = new ItemStack(Material.DISPENSER);
                        ItemMeta wallm = withAll.getItemMeta();
                        if (wallm != null) {
                            wallm.displayName(net.kyori.adventure.text.Component.text(enNow ? "§3§lWithdraw ALL Coins" : "§3§lСнять ВСЕ монеты"));
                            wallm.lore(enNow ? List.of(
                                net.kyori.adventure.text.Component.text("§7Move all §b" + bank + " coins §7from"),
                                net.kyori.adventure.text.Component.text("§7Web Bank into your pocket.")
                            ) : List.of(
                                net.kyori.adventure.text.Component.text("§7Перевести все §b" + bank + " монет §7из"),
                                net.kyori.adventure.text.Component.text("§7Веб-банка в карман.")
                            ));
                            withAll.setItemMeta(wallm);
                        }
                        inv.setItem(16, withAll);

                        player.openInventory(inv);
                        player.playSound(player.getLocation(), Sound.BLOCK_CHEST_OPEN, 0.8f, 1.2f);
                    });
                }
            } catch (Exception e) {
                plugin.getLogger().warning("Failed to open bank GUI: " + e.getMessage());
            }
        });
    }

    private void performBankAction(Player player, String action, long amount) {
        UUID uuid = player.getUniqueId();
        plugin.getServer().getScheduler().runTaskAsynchronously(plugin, () -> {
            try {
                var body = new com.google.gson.JsonObject();
                body.addProperty("uuid", uuid.toString());
                body.addProperty("action", action);
                body.addProperty("amount", amount);
                var resp = plugin.post(plugin.bankActionUrl, body.toString(), plugin.requestTimeout);
                if (resp != null && resp.statusCode() == 200) {
                    var obj = com.google.gson.JsonParser.parseString(resp.body()).getAsJsonObject();
                    boolean success = obj.has("success") && obj.get("success").getAsBoolean();
                    String msg = obj.has("message") ? obj.get("message").getAsString() : "";
                    long pocket = obj.has("pocket_coins") ? obj.get("pocket_coins").getAsLong() : 0;
                    long bank = obj.has("bank_coins") ? obj.get("bank_coins").getAsLong() : 0;

                    plugin.getServer().getScheduler().runTask(plugin, () -> {
                        if (!player.isOnline()) return;
                        boolean enNow = Languages.isEnglish(plugin.languages.getPlayerLang(player));
                        if (success) {
                            player.sendMessage((enNow ? "§a[Bank] " : "§a[Банк] ") + msg);
                            player.sendMessage(String.format(Locale.ROOT,
                                enNow ? "§7 Pocket: §a%d coins §7| Web Bank: §b%d coins" : "§7 Карман: §a%d монет §7| Веб-банк: §b%d монет",
                                pocket, bank));
                            player.playSound(player.getLocation(), Sound.ENTITY_PLAYER_LEVELUP, 1.0f, 1.5f);
                            // Refresh GUI if open
                            if (player.getOpenInventory().getTopInventory().getHolder() instanceof BankGuiHolder) {
                                openBankGui(player);
                            }
                        } else {
                            plugin.hud.notice(player, (enNow ? "§c[Bank] " : "§c[Банк] ") + msg);
                            player.playSound(player.getLocation(), Sound.ENTITY_VILLAGER_NO, 1.0f, 1.0f);
                        }
                    });
                } else {
                    plugin.getServer().getScheduler().runTask(plugin, () -> {
                        if (player.isOnline()) {
                            plugin.hud.notice(player, plugin.languages.tr(player, "§c[Банк] Сервис банка сейчас недоступен. Попробуйте позже.", "§c[Bank] Bank service unavailable. Try again shortly."));
                            player.playSound(player.getLocation(), Sound.ENTITY_VILLAGER_NO, 1.0f, 1.0f);
                        }
                    });
                }
            } catch (Exception e) {
                plugin.getLogger().warning("Failed bank action: " + e.getMessage());
            }
        });
    }
}
