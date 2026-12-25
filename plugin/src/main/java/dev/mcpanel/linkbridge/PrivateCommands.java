package dev.mcpanel.linkbridge;

import java.util.ArrayList;
import java.util.HashMap;
import java.util.List;
import java.util.Locale;
import java.util.Map;
import java.util.UUID;
import net.kyori.adventure.text.Component;
import org.bukkit.Color;
import org.bukkit.Sound;
import org.bukkit.Location;
import org.bukkit.Material;
import org.bukkit.Particle;
import org.bukkit.World;
import org.bukkit.block.Block;
import org.bukkit.entity.Player;
import org.bukkit.inventory.Inventory;
import org.bukkit.inventory.ItemStack;
import org.bukkit.inventory.meta.ItemMeta;
import org.bukkit.scheduler.BukkitRunnable;

/** /ps and its menus. */
final class PrivateCommands {

    private final LinkBridgePlugin plugin;


    PrivateCommands(LinkBridgePlugin plugin) {
        this.plugin = plugin;
    }


    private void reclaimPrivateBlocks(Player player) {
        UUID uuid = player.getUniqueId();
        boolean en = plugin.languages.isEnglish(player);
        plugin.hud.notice(player, en
            ? "[Private] Checking your purchased private blocks..."
            : "§b[Приват] §7Проверяем купленные приватные блоки...");
        plugin.getServer().getScheduler().runTaskAsynchronously(plugin, () -> {
            var response = plugin.get(plugin.internalBase + "/private/list?uuid=" + uuid, plugin.requestTimeout);
            plugin.getServer().getScheduler().runTask(plugin, () -> {
                if (response == null || response.statusCode() != 200) {
                    plugin.hud.notice(player, plugin.languages.tr(player,
                        "§c[Приват] Сервер недоступен. Попробуйте через секунду.",
                        "[Private] Cannot contact server right now. Try again shortly."));
                    return;
                }
                try {
                    var array = com.google.gson.JsonParser.parseString(response.body()).getAsJsonArray();
                    if (array.isEmpty()) {
                        player.sendMessage(plugin.languages.tr(player,
                            "§e[Приват] У вас ещё нет купленных ядер привата! Купить: §f/ps buy§e.",
                            "[Private] You have not purchased any private blocks yet! Use /ps buy."));
                        return;
                    }
                    int reclaimed = 0;
                    for (var elem : array) {
                        var obj = elem.getAsJsonObject();
                        int blockIndex = obj.get("block_index").getAsInt();
                        boolean placed = obj.get("placed").getAsBoolean();
                        String worldName = obj.get("world").getAsString();
                        int x = obj.get("x").getAsInt();
                        int y = obj.get("y").getAsInt();
                        int z = obj.get("z").getAsInt();

                        if (placed) {
                            World w = plugin.getServer().getWorld(worldName);
                            if (w == null || w.getBlockAt(x, y, z).getType() != Material.LODESTONE) {
                                placed = false;
                                PlacedPrivateBlock removed = plugin.placedPrivateBlocks.remove(worldName + ":" + x + ":" + y + ":" + z);
                                List<UUID> preservedMembers = new ArrayList<>();
                                if (obj.has("members") && obj.get("members").isJsonArray()) {
                                    for (var m : obj.get("members").getAsJsonArray()) {
                                        try { preservedMembers.add(UUID.fromString(m.getAsString())); } catch (Exception ignored) {}
                                    }
                                }
                                PlacedPrivateBlock updated = removed != null ? removed : new PlacedPrivateBlock(
                                    obj.get("id").getAsString(), uuid, player.getName(), blockIndex,
                                    worldName, x, y, z, false, obj.get("radius").getAsInt(),
                                    obj.get("fuel_seconds").getAsLong(), obj.get("fuel_tier").getAsInt(),
                                    preservedMembers
                                );
                                if (removed != null) {
                                    PrivateClusterRules.preparePrimaryDismantle(removed, plugin.placedPrivateBlocks.values());
                                }
                                updated.placed = false;
                                updated.clusterCoreCount = 1;
                                updated.isClusterPrimary = true;
                                updated.clusterPrimary = updated;
                                updated.updateComputedRadius();
                                plugin.privateBlocks.recomputePrivateClusters();
                                plugin.privateBlocks.updateOwnedMetaFromBlock(updated);
                                plugin.privateBlocks.syncPrivatePlacementAsync(updated, "dismantle");
                            }
                        }

                        if (!placed) {
                            if (!plugin.privateBlocks.hasCoreItemInInventory(player, blockIndex)) {
                                var leftovers = player.getInventory().addItem(plugin.customItems.createProtectionCoreItem(blockIndex, uuid, player.getName(), plugin.languages.getPlayerLang(player)));
                                if (!leftovers.isEmpty()) {
                                    for (ItemStack leftover : leftovers.values()) {
                                        player.getWorld().dropItemNaturally(player.getLocation(), leftover);
                                    }
                                }
                                reclaimed++;
                                player.sendMessage(plugin.languages.isEnglish(player)
                                    ? String.format(Locale.ROOT, "§a[Private] Recovered your purchased Protection Core #%d for free!", blockIndex)
                                    : String.format(Locale.ROOT, "§a[Приват] Ядро привата №%d бесплатно восстановлено в инвентарь!", blockIndex));
                            } else {
                                plugin.hud.notice(player, plugin.languages.isEnglish(player)
                                    ? String.format(Locale.ROOT, "§e[Private] Protection Core #%d is already in your inventory.", blockIndex)
                                    : String.format(Locale.ROOT, "§e[Приват] Ядро привата №%d уже лежит у вас в инвентаре.", blockIndex));
                            }
                        } else {
                            player.sendMessage(plugin.languages.isEnglish(player)
                                ? String.format(Locale.ROOT, "§7[Private] Protection Core #%d is currently active at %s (%d, %d, %d).", blockIndex, worldName, x, y, z)
                                : String.format(Locale.ROOT, "§7[Приват] Ядро привата №%d сейчас установлено: %s (%d, %d, %d).", blockIndex, worldName, x, y, z));
                        }
                    }
                    if (reclaimed > 0) {
                        player.saveData();
                        player.playSound(player.getLocation(), org.bukkit.Sound.ENTITY_PLAYER_LEVELUP, 1.0f, 1.0f);
                    }
                } catch (Exception e) {
                    plugin.hud.notice(player, plugin.languages.tr(player,
                        "§c[Приват] Ошибка чтения статуса приватных блоков.",
                        "[Private] Error reading your private block status."));
                }
            });
        });
    }

    private void openPsMenuGui(Player player) {
        UUID uuid = player.getUniqueId();
        plugin.hud.notice(player, plugin.languages.tr(player,
            "§e[Приват] Открываем меню управления приватами...",
            "§e[Private] Opening protection manager..."));
        plugin.getServer().getScheduler().runTaskAsynchronously(plugin, () -> {
            var listResp = plugin.get(plugin.internalBase + "/private/list?uuid=" + uuid, plugin.requestTimeout);
            long coins = 0L;
            var balResp = plugin.post(plugin.internalBase + "/balance", "{\"uuid\":\"" + uuid + "\"}", plugin.requestTimeout);
            if (balResp != null && balResp.statusCode() == 200) {
                coins = Accounts.parseBalanceCoins(balResp.body());
            }
            long finalCoins = coins;
            com.google.gson.JsonArray array = new com.google.gson.JsonArray();
            if (listResp != null && listResp.statusCode() == 200) {
                try {
                    array = com.google.gson.JsonParser.parseString(listResp.body()).getAsJsonArray();
                } catch (Exception ignored) {}
            }
            com.google.gson.JsonArray finalArray = array;

            plugin.getServer().getScheduler().runTask(plugin, () -> {
                if (!player.isOnline()) return;
                boolean en = plugin.languages.isEnglish(player);

                PsMenuHolder holder = new PsMenuHolder(finalArray, finalCoins);
                Inventory inv = org.bukkit.Bukkit.createInventory(holder, 27, Component.text(en ? "§8Protection Cores & Travel" : "§8Ядра привата и телепорт"));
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

                Map<Integer, com.google.gson.JsonObject> owned = new HashMap<>();
                for (var elem : finalArray) {
                    var obj = elem.getAsJsonObject();
                    owned.put(obj.get("block_index").getAsInt(), obj);
                }

                // Slots for cores 1, 2, 3: 11, 13, 15
                int[] coreSlots = {11, 13, 15};
                for (int idx = 1; idx <= 3; idx++) {
                    int slot = coreSlots[idx - 1];
                    if (owned.containsKey(idx)) {
                        var obj = owned.get(idx);
                        boolean placed = obj.get("placed").getAsBoolean();
                        long fuel = obj.has("effective_fuel_seconds") ? obj.get("effective_fuel_seconds").getAsLong() : obj.get("fuel_seconds").getAsLong();
                        int size = obj.has("effective_size") ? obj.get("effective_size").getAsInt() : obj.get("size").getAsInt();
                        int chunks = PrivateRules.radiusToChunks(PrivateRules.sizeToRadius(size));

                        ItemStack coreItem = new ItemStack(placed ? (fuel > 0 ? Material.BEACON : Material.LODESTONE) : Material.RESPAWN_ANCHOR);
                        ItemMeta meta = coreItem.getItemMeta();
                        if (meta != null) {
                            meta.displayName(Component.text(String.format(Locale.ROOT, en ? "§6§lProtection Core #%d" : "§6§lЯдро привата №%d", idx)));
                            List<Component> lore = new ArrayList<>();
                            if (placed) {
                                String loc = String.format(Locale.ROOT, "%s (%d, %d, %d)",
                                    obj.get("world").getAsString(), obj.get("x").getAsInt(), obj.get("y").getAsInt(), obj.get("z").getAsInt());
                                lore.add(Component.text(en ? "§7Status: §aPlaced & Active" : "§7Статус: §aУстановлено и активно"));
                                lore.add(Component.text((en ? "§7Location: §f" : "§7Координаты: §f") + loc));
                                lore.add(Component.text(String.format(Locale.ROOT, en ? "§7Size: §e%dx%d blocks §7(%dx%d chunks)" : "§7Размер: §e%d×%d блоков §7(%d×%d чанков)", size, size, chunks, chunks)));
                                lore.add(Component.text((en ? "§7Fuel remaining: " : "§7Топливо: ") + (fuel > 0 ? "§a" + ExpeditionRules.formatDuration(fuel) : (en ? "§cDormant (No Fuel)" : "§cНе запитано (нет топлива)"))));
                                lore.add(Component.text(""));
                                if (fuel > 0) {
                                    lore.add(Component.text(en ? "§a§l▶ Click to Fast-Travel §7(" + ServerRules.number(ServerRules.current().travelPrice(), true) + " coins)" : "§a§l▶ Нажмите для телепорта §7(" + ServerRules.number(ServerRules.current().travelPrice(), false) + " монет)"));
                                } else {
                                    lore.add(Component.text(en ? "§cCannot fast-travel: Core needs fuel crystals" : "§cТелепорт недоступен: добавьте топливо в ядро"));
                                }
                            } else {
                                boolean inInv = plugin.privateBlocks.hasCoreItemInInventory(player, idx);
                                lore.add(Component.text(en ? "§7Status: §ePurchased (Not Placed)" : "§7Статус: §eКуплено (не установлено)"));
                                if (inInv) {
                                    lore.add(Component.text(en ? "§a✔ Currently in your inventory (Place down to activate)" : "§a✔ Находится у вас в инвентаре (поставьте на землю)"));
                                } else {
                                    lore.add(Component.text(en ? "§cMissing / Not in inventory" : "§cОтсутствует в инвентаре"));
                                    lore.add(Component.text(""));
                                    lore.add(Component.text(en ? "§e§l▶ Click to Reclaim for Free" : "§e§l▶ Нажмите, чтобы вернуть бесплатно"));
                                }
                            }
                            meta.lore(lore);
                            coreItem.setItemMeta(meta);
                        }
                        inv.setItem(slot, coreItem);
                    } else {
                        // Not purchased yet
                        long price = PrivateRules.nextBlockPrice(idx - 1);
                        long reserve = PrivateRules.requiredReserve(idx);
                        boolean canAfford = finalCoins >= price + reserve;
                        boolean isNextInQueue = (idx == owned.size() + 1);

                        ItemStack lockItem = new ItemStack(isNextInQueue ? Material.NETHER_STAR : Material.BARRIER);
                        ItemMeta meta = lockItem.getItemMeta();
                        if (meta != null) {
                            meta.displayName(Component.text(String.format(Locale.ROOT, en ? "§7Protection Core #%d §8[Locked]" : "§7Ядро привата №%d §8[Закрыто]", idx)));
                            List<Component> lore = new ArrayList<>();
                            lore.add(Component.text(String.format(Locale.ROOT, en ? "§7Purchase Cost: §6%,d coins" : "§7Цена покупки: §6%,d монет", price)));
                            lore.add(Component.text(en ? "§7Territory: 1x1 up to 30x30 chunks (stack up to 3 cores), full height" : "§7Зона: от 1×1 до 30×30 чанков (кластер до 3 ядер), от дна до неба"));
                            lore.add(Component.text(""));
                            if (isNextInQueue) {
                                if (canAfford) {
                                    lore.add(Component.text(en ? "§a§l▶ Click to Purchase!" : "§a§l▶ Нажмите для покупки!"));
                                } else {
                                    lore.add(Component.text(reserve > 0
                                        ? (en ? "§cInsufficient coins (" + ServerRules.reserve(true) + "c reserve required)" : "§cНедостаточно монет (нужен резерв " + ServerRules.reserve(false) + " монет)")
                                        : (en ? "§cInsufficient coins" : "§cНедостаточно монет")));
                                }
                            } else {
                                lore.add(Component.text(en ? "§8Purchase Core #" + (idx - 1) + " first" : "§8Сначала купите Ядро №" + (idx - 1)));
                            }
                            meta.lore(lore);
                            lockItem.setItemMeta(meta);
                        }
                        inv.setItem(slot, lockItem);
                    }
                }

                // Balance info at slot 4
                ItemStack bal = new ItemStack(Material.GOLD_INGOT);
                ItemMeta bm = bal.getItemMeta();
                if (bm != null) {
                    bm.displayName(Component.text(en ? "§6§lYour Coin Balance" : "§6§lВаш баланс"));
                    bm.lore(en
                        ? List.of(
                            Component.text(String.format(Locale.ROOT, "§7Available: §6%,d coins", finalCoins)),
                            Component.text("§7Fast-travel fee: §e" + ServerRules.number(ServerRules.current().travelPrice(), true) + " coins"),
                            Component.text("§7Minimum required reserve: §e" + ServerRules.reserve(true) + " coins")
                        )
                        : List.of(
                            Component.text(String.format(Locale.ROOT, "§7Доступно: §6%,d монет", finalCoins)),
                            Component.text("§7Стоимость телепорта: §e" + ServerRules.number(ServerRules.current().travelPrice(), false) + " монет"),
                            Component.text("§7Неснижаемый резерв: §e" + ServerRules.reserve(false) + " монет")
                        ));
                    bal.setItemMeta(bm);
                }
                inv.setItem(4, bal);

                // Reclaim all button at slot 22
                ItemStack reclaim = new ItemStack(Material.HOPPER);
                ItemMeta rm = reclaim.getItemMeta();
                if (rm != null) {
                    rm.displayName(Component.text(en ? "§e§lReclaim All Missing Cores" : "§e§lВернуть пропавшие ядра"));
                    rm.lore(en
                        ? List.of(
                            Component.text("§7Recover any unplaced cores that were lost"),
                            Component.text("§7or destroyed back into your inventory."),
                            Component.text(""),
                            Component.text("§e▶ Click to Reclaim")
                        )
                        : List.of(
                            Component.text("§7Восстанавливает потерянные или не"),
                            Component.text("§7установленные ядра обратно в инвентарь."),
                            Component.text(""),
                            Component.text("§e▶ Нажмите для возврата")
                        ));
                    reclaim.setItemMeta(rm);
                }
                inv.setItem(22, reclaim);

                player.openInventory(inv);
                player.playSound(player.getLocation(), Sound.BLOCK_CHEST_OPEN, 0.8f, 1.2f);
            });
        });
    }

    void handlePsMenuClick(Player player, PsMenuHolder holder, int slot) {
        if (slot == 22) {
            player.closeInventory();
            reclaimPrivateBlocks(player);
            return;
        }

        int targetIdx = switch (slot) {
            case 11 -> 1;
            case 13 -> 2;
            case 15 -> 3;
            default -> 0;
        };
        if (targetIdx == 0) return;

        Map<Integer, com.google.gson.JsonObject> owned = new HashMap<>();
        for (var elem : holder.getBlocks()) {
            var obj = elem.getAsJsonObject();
            owned.put(obj.get("block_index").getAsInt(), obj);
        }

        if (owned.containsKey(targetIdx)) {
            var obj = owned.get(targetIdx);
            boolean placed = obj.get("placed").getAsBoolean();
            if (placed) {
                player.closeInventory();
                handlePrivateTeleport(player, targetIdx);
            } else {
                boolean inInv = plugin.privateBlocks.hasCoreItemInInventory(player, targetIdx);
                if (inInv) {
                    player.playSound(player.getLocation(), Sound.ENTITY_VILLAGER_YES, 0.8f, 1.0f);
                    plugin.hud.notice(player, plugin.languages.tr(player,
                        "§e[Приват] Ядро №" + targetIdx + " уже лежит в вашем инвентаре! Поставьте его на землю.",
                        "§e[Private] Protection Core #" + targetIdx + " is already in your inventory! Place it."));
                } else {
                    player.closeInventory();
                    player.getInventory().addItem(plugin.customItems.createProtectionCoreItem(targetIdx, player.getUniqueId(), player.getName(), plugin.languages.getPlayerLang(player)));
                    player.playSound(player.getLocation(), Sound.ENTITY_PLAYER_LEVELUP, 1.0f, 1.0f);
                    player.sendMessage(plugin.languages.isEnglish(player)
                        ? String.format(Locale.ROOT, "§a[Private] Recovered Protection Core #%d for free into your inventory!", targetIdx)
                        : String.format(Locale.ROOT, "§a[Приват] Ядро привата №%d бесплатно возвращено в инвентарь!", targetIdx));
                }
            }
        } else {
            // Check if it's the next purchasable core
            if (targetIdx == owned.size() + 1) {
                player.closeInventory();
                psCommand(player, new String[]{"buy"});
            } else {
                player.playSound(player.getLocation(), Sound.ENTITY_VILLAGER_NO, 1.0f, 0.8f);
                player.sendMessage(plugin.languages.tr(player,
                    "§c[Приват] Сначала купите Ядро №" + (targetIdx - 1) + "!",
                    "§c[Private] You must purchase Core #" + (targetIdx - 1) + " first!"));
            }
        }
    }

    void psCommand(Player player, String[] args) {
        if (args.length == 0 || args[0].equalsIgnoreCase("gui") || args[0].equalsIgnoreCase("menu")) {
            openPsMenuGui(player);
            return;
        }
        boolean en = plugin.languages.isEnglish(player);
        if (args[0].equalsIgnoreCase("help")) {
            if (en) {
                player.sendMessage("§6=== Private Block System ===");
                player.sendMessage("§e/ps buy §7— Buy next private block (" + ServerRules.numbers(ServerRules.current().privatePrices(), true) + " coins)");
                player.sendMessage("§e/ps tp [1|2|3] §7— Fast travel to your placed & fueled core (" + ServerRules.number(ServerRules.current().travelPrice(), true) + "c, 3s warmup)");
                player.sendMessage("§e/home [1|2|3] §7— Quick alias for /ps tp");
                player.sendMessage("§e/ps claim §7— Recover any destroyed or lost private blocks for free");
                player.sendMessage("§e/ps list §7— List all your owned private blocks and status");
                player.sendMessage("§e/ps add <player> §7— Add a trusted friend to current private block");
                player.sendMessage("§e/ps remove <player> §7— Remove friend from current private block");
                player.sendMessage("§e/ps info §7— View details of the private block where you stand");
                player.sendMessage("§e/ps raid §7— Base raiding rules and breach charges");
            } else {
                player.sendMessage("§6=== Система приватов ===");
                player.sendMessage("§e/ps buy §7— Купить Ядро привата (" + ServerRules.numbers(ServerRules.current().privatePrices(), false) + " монет)");
                player.sendMessage("§e/ps tp [1|2|3] §7— Телепорт к активному ядру (" + ServerRules.number(ServerRules.current().travelPrice(), false) + " монет, задержка 3 с)");
                player.sendMessage("§e/home [1|2|3] §7— Быстрый телепорт к привату");
                player.sendMessage("§e/ps claim §7— Бесплатно вернуть потерянные ядра");
                player.sendMessage("§e/ps list §7— Список всех ваших приватов и статус топлива");
                player.sendMessage("§e/ps add <игрок> §7— Добавить друга в текущий приват");
                player.sendMessage("§e/ps remove <игрок> §7— Удалить игрока из привата");
                player.sendMessage("§e/ps info §7— Информация о привате под ногами");
                player.sendMessage("§e/ps raid §7— Правила рейдов и пробивных зарядов");
            }
            return;
        }
        if (args[0].equalsIgnoreCase("tp") || args[0].equalsIgnoreCase("teleport") || args[0].equalsIgnoreCase("home")) {
            int targetIndex = 1;
            if (args.length >= 2) {
                try {
                    targetIndex = Integer.parseInt(args[1]);
                } catch (NumberFormatException e) {
                    player.sendMessage(en ? "§c[Private] Usage: /ps tp [1|2|3] or /home [1|2|3]" : "§c[Приват] Использование: /ps tp [1|2|3] или /home [1|2|3]");
                    return;
                }
            }
            if (targetIndex < 1 || targetIndex > 3) {
                plugin.hud.notice(player, en ? "§c[Private] Invalid Protection Core index. Choose 1, 2, or 3." : "§c[Приват] Укажите номер ядра: 1, 2 или 3.");
                return;
            }
            handlePrivateTeleport(player, targetIndex);
            return;
        }
        if (args[0].equalsIgnoreCase("raid")) {
            plugin.raidShop.raidCommand(player, java.util.Arrays.copyOfRange(args, 1, args.length));
            return;
        }
        if (args[0].equalsIgnoreCase("claim") || args[0].equalsIgnoreCase("get") || args[0].equalsIgnoreCase("reclaim")) {
            reclaimPrivateBlocks(player);
            return;
        }
        if (args[0].equalsIgnoreCase("buy")) {
            UUID uuid = player.getUniqueId();
            String username = player.getName();
            plugin.hud.notice(player, en ? "[Private] Checking private block availability..." : "§b[Приват] §7Проверяем доступные слоты привата...");
            plugin.getServer().getScheduler().runTaskAsynchronously(plugin, () -> {
                var listResp = plugin.get(plugin.internalBase + "/private/list?uuid=" + uuid, plugin.requestTimeout);
                plugin.getServer().getScheduler().runTask(plugin, () -> {
                    boolean isEn = plugin.languages.isEnglish(player);
                    if (listResp != null && listResp.statusCode() == 200) {
                        try {
                            var array = com.google.gson.JsonParser.parseString(listResp.body()).getAsJsonArray();
                            for (var elem : array) {
                                var obj = elem.getAsJsonObject();
                                int idx = obj.get("block_index").getAsInt();
                                boolean placed = obj.get("placed").getAsBoolean();
                                if (!placed && !plugin.privateBlocks.hasCoreItemInInventory(player, idx)) {
                                    var leftovers = player.getInventory().addItem(plugin.customItems.createProtectionCoreItem(idx, uuid, username, plugin.languages.getPlayerLang(player)));
                                    for (ItemStack leftover : leftovers.values()) {
                                        player.getWorld().dropItemNaturally(player.getLocation(), leftover);
                                    }
                                    player.saveData();
                                    player.playSound(player.getLocation(), org.bukkit.Sound.ENTITY_PLAYER_LEVELUP, 1.0f, 1.0f);
                                    player.sendMessage(isEn
                                        ? String.format(Locale.ROOT, "§a[Private] You already own Protection Core #%d! Recovered it for free into your inventory.", idx)
                                        : String.format(Locale.ROOT, "§a[Приват] У вас уже куплено Ядро №%d! Бесплатно выдано в инвентарь.", idx));
                                    return;
                                }
                            }
                            if (array.size() >= 3) {
                                player.sendMessage(isEn
                                    ? "§e[Private] You already own the maximum of 3 private blocks! Use /ps list or /ps claim to manage them."
                                    : "§e[Приват] У вас уже максимальные 3 ядра привата! Управление: /ps list или /ps claim.");
                                return;
                            }
                        } catch (Exception ignored) {}
                    }

                    plugin.shopPurchases.startPurchase(player, "private", 0, null);
                });
            });
            return;
        }
        if (args[0].equalsIgnoreCase("list")) {
            UUID uuid = player.getUniqueId();
            plugin.getServer().getScheduler().runTaskAsynchronously(plugin, () -> {
                var response = plugin.get(plugin.internalBase + "/private/list?uuid=" + uuid, plugin.requestTimeout);
                plugin.getServer().getScheduler().runTask(plugin, () -> {
                    boolean nowEn = plugin.languages.isEnglish(player);
                    if (response == null || response.statusCode() != 200) {
                        plugin.hud.notice(player, nowEn ? "[Private] Cannot fetch your private blocks right now." : "§c[Приват] Не удалось загрузить список приватов.");
                        return;
                    }
                    try {
                        var array = com.google.gson.JsonParser.parseString(response.body()).getAsJsonArray();
                        player.sendMessage(nowEn
                            ? "§6=== Your Private Blocks (" + array.size() + "/3 Purchased) ==="
                            : "§6=== Ваши приваты (куплено " + array.size() + "/3) ===");
                        Map<Integer, com.google.gson.JsonObject> owned = new HashMap<>();
                        for (var elem : array) {
                            var obj = elem.getAsJsonObject();
                            owned.put(obj.get("block_index").getAsInt(), obj);
                        }
                        for (int i = 1; i <= 3; i++) {
                            if (owned.containsKey(i)) {
                                var obj = owned.get(i);
                                boolean placed = obj.get("placed").getAsBoolean();
                                long fuel = obj.has("effective_fuel_seconds") ? obj.get("effective_fuel_seconds").getAsLong() : obj.get("fuel_seconds").getAsLong();
                                int size = obj.has("effective_size") ? obj.get("effective_size").getAsInt() : obj.get("size").getAsInt();
                                if (placed) {
                                    String loc = String.format(Locale.ROOT, "%s (%d, %d, %d)",
                                        obj.get("world").getAsString(), obj.get("x").getAsInt(), obj.get("y").getAsInt(), obj.get("z").getAsInt());
                                    player.sendMessage(nowEn
                                        ? String.format(Locale.ROOT, "§e#%d: §aPlaced §7at %s | §bSize: %dx%d | §7Fuel: %s",
                                            i, loc, size, size, fuel > 0 ? "§a" + ExpeditionRules.formatDuration(fuel) : "§cDormant (No Fuel)")
                                        : String.format(Locale.ROOT, "§e№%d: §aУстановлено §7(%s) | §b%d×%d | §7Топливо: %s",
                                            i, loc, size, size, fuel > 0 ? "§a" + ExpeditionRules.formatDuration(fuel) : "§cНе запитано"));
                                    if (fuel > 0) {
                                        player.sendMessage(nowEn
                                            ? String.format(Locale.ROOT, "  §7↳ Type §e/ps tp %d §7or §e/home %d §7to fast-travel (" + ServerRules.number(ServerRules.current().travelPrice(), true) + " coins)", i, i)
                                            : String.format(Locale.ROOT, "  §7↳ Телепорт: §e/ps tp %d §7или §e/home %d §7(" + ServerRules.number(ServerRules.current().travelPrice(), false) + " монет)", i, i));
                                    }
                                } else {
                                    boolean inInv = plugin.privateBlocks.hasCoreItemInInventory(player, i);
                                    if (inInv) {
                                        player.sendMessage(nowEn
                                            ? String.format(Locale.ROOT, "§e#%d: §7In your inventory (Ready to place)", i)
                                            : String.format(Locale.ROOT, "§e№%d: §7В инвентаре (можно ставить)", i));
                                    } else {
                                        player.sendMessage(nowEn
                                            ? String.format(Locale.ROOT, "§e#%d: §cNot Placed / Missing §7(Type §a/ps claim §7to recover for free)", i)
                                            : String.format(Locale.ROOT, "§e№%d: §cОтсутствует §7(введите §a/ps claim §7для бесплатного возврата)", i));
                                    }
                                }
                            } else {
                                long price = PrivateRules.nextBlockPrice(i - 1);
                                player.sendMessage(nowEn
                                    ? String.format(Locale.ROOT, "§8#%d: Not purchased (Buy for %,d coins with /ps buy)", i, price)
                                    : String.format(Locale.ROOT, "§8№%d: Не куплено (купить за %,d монет: /ps buy)", i, price));
                            }
                        }
                    } catch (Exception e) {
                        plugin.hud.notice(player, nowEn ? "[Private] Error parsing block list." : "§c[Приват] Ошибка разбора списка приватов.");
                    }
                });
            });
            return;
        }
        if (args[0].equalsIgnoreCase("info")) {
            PlacedPrivateBlock pb = plugin.privateBlocks.getProtectingBlock(player.getLocation());
            if (pb == null) {
                plugin.hud.notice(player, en
                    ? "[Private] You are not currently standing inside any protected zone."
                    : "§e[Приват] Вы находитесь на дикой территории (вне привата).");
                return;
            }
            int size = PrivateRules.radiusToSize(pb.radius);
            int chunks = PrivateRules.radiusToChunks(pb.radius);
            int cores = pb.clusterCoreCount;
            boolean inMap = FuelRules.isInsideRenderedMap(pb.world, pb.x, pb.z);
            int c1 = PrivateRules.radiusToChunks(FuelRules.fuelRadius(cores, 1, inMap));
            int c2 = PrivateRules.radiusToChunks(FuelRules.fuelRadius(cores, 2, inMap));
            int c3 = PrivateRules.radiusToChunks(FuelRules.fuelRadius(cores, 3, inMap));
            int c4 = PrivateRules.radiusToChunks(FuelRules.fuelRadius(cores, 4, inMap));
            if (en) {
                player.sendMessage("§6=== Protection Zone Info ===");
                player.sendMessage("§7Owner: §f" + pb.ownerName + " §7| Linked Cores: §e" + cores + "/3");
                player.sendMessage(String.format(Locale.ROOT, "§7Size: §e%dx%d blocks §7(%dx%d chunks, Full World Height)", size, size, chunks, chunks));
                player.sendMessage("§7Fuel Queue (Shared):");
                player.sendMessage("  §d• Tier 4 (" + c4 + "x" + c4 + "): §f" + ExpeditionRules.formatDuration(pb.tier4Seconds) + (pb.tier4Seconds > 0 ? " §a[ACTIVE]" : ""));
                player.sendMessage("  §c• Tier 3 (" + c3 + "x" + c3 + "): §f" + ExpeditionRules.formatDuration(pb.tier3Seconds) + (pb.tier4Seconds == 0 && pb.tier3Seconds > 0 ? " §a[ACTIVE]" : ""));
                player.sendMessage("  §b• Tier 2 (" + c2 + "x" + c2 + "): §f" + ExpeditionRules.formatDuration(pb.tier2Seconds) + (pb.tier4Seconds == 0 && pb.tier3Seconds == 0 && pb.tier2Seconds > 0 ? " §a[ACTIVE]" : ""));
                player.sendMessage("  §6• Tier 1 (" + c1 + "x" + c1 + "): §f" + ExpeditionRules.formatDuration(pb.tier1Seconds) + (pb.tier4Seconds == 0 && pb.tier3Seconds == 0 && pb.tier2Seconds == 0 && pb.tier1Seconds > 0 ? " §a[ACTIVE]" : ""));
                player.sendMessage("§7Total Fuel: " + (pb.fuelSeconds > 0 ? "§a" + ExpeditionRules.formatDuration(pb.fuelSeconds) : "§c00:00 (Inactive)"));
                player.sendMessage("§7Members: §f" + (pb.members.isEmpty() ? "None" : pb.members.size() + " players"));
            } else {
                player.sendMessage("§6=== Информация о привате ===");
                player.sendMessage("§7Владелец: §f" + pb.ownerName + " §7| Ядер в кластере: §e" + cores + "/3");
                player.sendMessage(String.format(Locale.ROOT, "§7Размер: §e%d×%d блоков §7(%d×%d чанков, на всю высоту)", size, size, chunks, chunks));
                player.sendMessage("§7Очередь топлива (общая):");
                player.sendMessage("  §d• 4 ур. (" + c4 + "×" + c4 + "): §f" + ExpeditionRules.formatDuration(pb.tier4Seconds) + (pb.tier4Seconds > 0 ? " §a[АКТИВНО]" : ""));
                player.sendMessage("  §c• 3 ур. (" + c3 + "×" + c3 + "): §f" + ExpeditionRules.formatDuration(pb.tier3Seconds) + (pb.tier4Seconds == 0 && pb.tier3Seconds > 0 ? " §a[АКТИВНО]" : ""));
                player.sendMessage("  §b• 2 ур. (" + c2 + "×" + c2 + "): §f" + ExpeditionRules.formatDuration(pb.tier2Seconds) + (pb.tier4Seconds == 0 && pb.tier3Seconds == 0 && pb.tier2Seconds > 0 ? " §a[АКТИВНО]" : ""));
                player.sendMessage("  §6• 1 ур. (" + c1 + "×" + c1 + "): §f" + ExpeditionRules.formatDuration(pb.tier1Seconds) + (pb.tier4Seconds == 0 && pb.tier3Seconds == 0 && pb.tier2Seconds == 0 && pb.tier1Seconds > 0 ? " §a[АКТИВНО]" : ""));
                player.sendMessage("§7Всего топлива: " + (pb.fuelSeconds > 0 ? "§a" + ExpeditionRules.formatDuration(pb.fuelSeconds) : "§c00:00 (не активно)"));
                player.sendMessage("§7Участники: §f" + (pb.members.isEmpty() ? "нет" : pb.members.size() + " чел."));
            }
            return;
        }
        if (args[0].equalsIgnoreCase("border")) {
            handlePrivateBorder(player, args);
            return;
        }
        if (args[0].equalsIgnoreCase("add")) {
            if (args.length < 2) {
                player.sendMessage(en ? "[Private] Usage: /ps add <player>" : "§e[Приват] Использование: /ps add <игрок>");
                return;
            }
            PlacedPrivateBlock pb = plugin.privateBlocks.getProtectingBlock(player.getLocation());
            if (pb == null || !pb.ownerUuid.equals(player.getUniqueId())) {
                plugin.hud.notice(player, en
                    ? "[Private] You must be standing inside a private zone that YOU own!"
                    : "§c[Приват] Встаньте внутри привата, которым владеете вы!");
                return;
            }
            Player target = plugin.getServer().getPlayer(args[1]);
            if (target == null || !target.isOnline() || !plugin.staffMode.mayKnowOnline(player, target)) {
                plugin.hud.notice(player, en
                    ? "[Private] Player '" + args[1] + "' is not online."
                    : "§c[Приват] Игрок «" + args[1] + "» сейчас не в сети.");
                return;
            }
            if (target.getUniqueId().equals(player.getUniqueId())) {
                plugin.hud.notice(player, en ? "[Private] You are already the owner of this zone!" : "§e[Приват] Вы уже владелец этого привата!");
                return;
            }
            if (!pb.members.contains(target.getUniqueId())) {
                pb.members.add(target.getUniqueId());
                plugin.spawnArea.announceZoneAgain(target.getUniqueId());
                plugin.privateBlocks.updateOwnedMetaFromBlock(pb);
                plugin.privateBlocks.syncPrivateMembersAsync(pb);
                player.sendMessage(en
                    ? "[Private] Added " + target.getName() + " as a trusted member of this zone."
                    : "§a[Приват] Игрок §f" + target.getName() + " §aдобавлен в доверенные этого привата.");
                target.sendMessage(plugin.languages.tr(target,
                    "§a[Приват] Игрок §f" + player.getName() + " §aдобавил вас в свой приват!",
                    "[Private] You were added as a trusted member to " + player.getName() + "'s private zone!"));
            } else {
                plugin.hud.notice(player, en
                    ? "[Private] " + target.getName() + " is already a member of this zone."
                    : "§e[Приват] " + target.getName() + " уже состоит в этом привате.");
            }
            return;
        }
        if (args[0].equalsIgnoreCase("remove")) {
            if (args.length < 2) {
                player.sendMessage(en ? "[Private] Usage: /ps remove <player>" : "§e[Приват] Использование: /ps remove <игрок>");
                return;
            }
            PlacedPrivateBlock pb = plugin.privateBlocks.getProtectingBlock(player.getLocation());
            if (pb == null || !pb.ownerUuid.equals(player.getUniqueId())) {
                plugin.hud.notice(player, en
                    ? "[Private] You must be standing inside a private zone that YOU own!"
                    : "§c[Приват] Встаньте внутри привата, которым владеете вы!");
                return;
            }
            Player target = plugin.getServer().getPlayer(args[1]);
            UUID targetUuid = target != null ? target.getUniqueId() : null;
            if (targetUuid != null && pb.members.remove(targetUuid)) {
                plugin.spawnArea.announceZoneAgain(targetUuid);
                plugin.privateBlocks.updateOwnedMetaFromBlock(pb);
                plugin.privateBlocks.syncPrivateMembersAsync(pb);
                player.sendMessage(en
                    ? "[Private] Removed " + target.getName() + " from this zone."
                    : "§a[Приват] Игрок §f" + target.getName() + " §aудалён из этого привата.");
            } else {
                plugin.hud.notice(player, en
                    ? "[Private] Player not found in this zone's member list."
                    : "§c[Приват] Игрок не найден в списке участников этого привата.");
            }
            return;
        }
        player.sendMessage(en ? "[Private] Unknown subcommand. Use /ps for help." : "§e[Приват] Неизвестная подкоманда. Введите /ps help.");
    }

    private void handlePrivateBorder(Player player, String[] args) {
        int requestedIndex = -1;
        if (args.length >= 2) {
            try {
                requestedIndex = Integer.parseInt(args[1]);
                if (requestedIndex < 1 || requestedIndex > 3) {
                    plugin.hud.notice(player, plugin.languages.tr(player,
                        "§c[Приват] Номер ядра должен быть 1, 2 или 3.",
                        "§c[Private] Core index must be 1, 2, or 3."));
                    return;
                }
            } catch (NumberFormatException e) {
                player.sendMessage(plugin.languages.tr(player,
                    "§c[Приват] Использование: /ps border [1|2|3]",
                    "§c[Private] Usage: /ps border [1|2|3]"));
                return;
            }
        }

        String worldName = player.getWorld().getName();
        PlacedPrivateBlock pb;
        if (requestedIndex > 0) {
            pb = plugin.privateBlocks.getPlacedBlockByUserAndIndex(player.getUniqueId(), requestedIndex);
        } else {
            pb = plugin.privateBlocks.getProtectingBlock(player.getLocation());
            if (pb != null && !pb.ownerUuid.equals(player.getUniqueId()) && !pb.members.contains(player.getUniqueId())) {
                pb = null;
            }
            if (pb == null) {
                double bestDist = Double.MAX_VALUE;
                for (PlacedPrivateBlock cand : plugin.placedPrivateBlocks.values()) {
                    if (!cand.placed || !cand.ownerUuid.equals(player.getUniqueId()) || !cand.world.equals(worldName)) {
                        continue;
                    }
                    double dx = cand.x - player.getLocation().getX();
                    double dz = cand.z - player.getLocation().getZ();
                    double distSq = dx * dx + dz * dz;
                    if (distSq < bestDist) {
                        bestDist = distSq;
                        pb = cand;
                    }
                }
            }
            if (pb != null && pb.clusterPrimary != null) {
                pb = pb.clusterPrimary;
            }
        }

        if (pb == null || !pb.placed) {
            plugin.hud.notice(player, plugin.languages.tr(player,
                "§c[Приват] В этом мире нет вашего ядра привата. Купить: /ps buy",
                "§c[Private] You have no Protection Core in this world. Buy one: /ps buy"));
            return;
        }
        if (!pb.world.equals(worldName)) {
            plugin.hud.notice(player, plugin.languages.tr(player,
                "§c[Приват] Ядро привата №" + pb.blockIndex + " находится в мире «" + pb.world + "».",
                "§c[Private] Protection Core #" + pb.blockIndex + " is in world '" + pb.world + "'."));
            return;
        }

        int effectiveRadius = Math.max(8, pb.effectiveRadius());
        int minX = PrivateRules.minCoord(pb.x, effectiveRadius);
        int maxX = PrivateRules.maxCoord(pb.x, effectiveRadius);
        int minZ = PrivateRules.minCoord(pb.z, effectiveRadius);
        int maxZ = PrivateRules.maxCoord(pb.z, effectiveRadius);
        int size = PrivateRules.radiusToSize(effectiveRadius);
        int chunks = PrivateRules.radiusToChunks(effectiveRadius);

        plugin.hud.notice(player, String.format(
            Locale.ROOT,
            plugin.languages.tr(
                player,
                "§b[Приват] Показываем границы §fЯдра #%d §b(§f%dx%d блоков / %dx%d чанков§b) на 20 сек.",
                "§b[Private] Showing §fCore #%d §bperimeter (§f%dx%d blocks / %dx%d chunks§b) for 20s."
            ),
            pb.blockIndex, size, size, chunks, chunks
        ));
        player.playSound(player.getLocation(), Sound.BLOCK_AMETHYST_BLOCK_CHIME, 0.7f, 1.3f);

        final World world = player.getWorld();
        final Particle.DustOptions dust = new Particle.DustOptions(Color.fromRGB(0, 229, 255), 1.4f);
        final int[] remainingTicks = {40};
        if (plugin.spawnArea.zoneTouchesSpawn(world, pb.x, pb.z, effectiveRadius)) {
            player.sendMessage(plugin.languages.tr(player,
                "§7[Приват] Спавн в вашу зону не входит: она заканчивается на его границе.",
                "§7[Private] The spawn is not part of your zone: it ends at the spawn border."));
        }
        plugin.getServer().getScheduler().runTaskTimer(plugin, task -> {
            if (!plugin.isEnabled() || !player.isOnline() || !player.getWorld().equals(world) || remainingTicks[0]-- <= 0) {
                task.cancel();
                return;
            }
            Location pLoc = player.getLocation();
            double px = pLoc.getX();
            double py = pLoc.getY() + 1.1;
            double pz = pLoc.getZ();
            int maxDist = 64;

            for (int x = minX; x <= maxX; x += 2) {
                if (Math.abs(x - px) <= maxDist) {
                    if (Math.abs(minZ - pz) <= maxDist && !plugin.spawnArea.isInSpawnZone(world, x, minZ)) {
                        player.spawnParticle(Particle.DUST, x + 0.5, py, minZ + 0.5, 1, 0, 0.25, 0, 0, dust);
                    }
                    if (Math.abs(maxZ - pz) <= maxDist && !plugin.spawnArea.isInSpawnZone(world, x, maxZ)) {
                        player.spawnParticle(Particle.DUST, x + 0.5, py, maxZ + 0.5, 1, 0, 0.25, 0, 0, dust);
                    }
                }
            }
            for (int z = minZ; z <= maxZ; z += 2) {
                if (Math.abs(z - pz) <= maxDist) {
                    if (Math.abs(minX - px) <= maxDist && !plugin.spawnArea.isInSpawnZone(world, minX, z)) {
                        player.spawnParticle(Particle.DUST, minX + 0.5, py, z + 0.5, 1, 0, 0.25, 0, 0, dust);
                    }
                    if (Math.abs(maxX - px) <= maxDist && !plugin.spawnArea.isInSpawnZone(world, maxX, z)) {
                        player.spawnParticle(Particle.DUST, maxX + 0.5, py, z + 0.5, 1, 0, 0.25, 0, 0, dust);
                    }
                }
            }
        }, 0L, 10L);
    }

    private void handlePrivateTeleport(Player player, int targetIndex) {
        PlacedPrivateBlock pb = plugin.privateBlocks.getPlacedBlockByUserAndIndex(player.getUniqueId(), targetIndex);
        boolean en = plugin.languages.isEnglish(player);
        if (pb == null || !pb.placed) {
            plugin.hud.notice(player, en
                ? String.format(Locale.ROOT, "§c[Private] Core #%d is not placed. Your cores: /ps list", targetIndex)
                : String.format(Locale.ROOT, "§c[Приват] Ядро №%d не установлено. Ваши ядра: /ps list", targetIndex));
            return;
        }
        if (pb.effectiveFuelSeconds() <= 0) {
            plugin.hud.notice(player, en
                ? String.format(Locale.ROOT, "§c[Private] Core #%d is out of fuel! Add crystals to travel to it.", targetIndex)
                : String.format(Locale.ROOT, "§c[Приват] Ядро №%d без топлива! Загрузите кристаллы для телепорта.", targetIndex));
            return;
        }
        World destinationWorld = plugin.getServer().getWorld(pb.world);
        if (destinationWorld == null) {
            plugin.hud.notice(player, en
                ? "§c[Private] Destination world '" + pb.world + "' is currently unavailable."
                : "§c[Приват] Мир «" + pb.world + "» сейчас недоступен.");
            return;
        }

        if (plugin.pvpCombat.isInPvpCombat(player)) {
            plugin.hud.notice(player, en
                ? "§c[Private] You cannot teleport while in PvP combat!"
                : "§c[Приват] Нельзя телепортироваться в режиме PvP!");
            return;
        }
        long lastCombat = plugin.lastCombatMillis.getOrDefault(player.getUniqueId(), 0L);
        long now = System.currentTimeMillis();
        if (now - lastCombat < 10_000L) {
            long waitSec = (10_000L - (now - lastCombat) + 999) / 1000;
            plugin.hud.notice(player, en
                ? "§c[Private] You cannot fast travel while in combat! Wait " + waitSec + "s without taking damage."
                : "§c[Приват] Нельзя телепортироваться в бою! Подождите " + waitSec + " с без урона.");
            return;
        }

        long cdUntil = plugin.teleportCooldowns.getOrDefault(player.getUniqueId(), 0L);
        if (now < cdUntil) {
            long remainSec = (cdUntil - now + 999) / 1000;
            plugin.hud.notice(player, en
                ? "§e[Private] Fast travel is on cooldown. Wait " + remainSec + "s."
                : "§e[Приват] Телепорт перезаряжается. Подождите " + remainSec + " с.");
            return;
        }

        if (plugin.activeTeleportWarmups.containsKey(player.getUniqueId())) {
            plugin.hud.notice(player, en
                ? "§e[Private] You already have an active fast travel in progress!"
                : "§e[Приват] Телепортация уже выполняется!");
            return;
        }

        int landY = pb.y + 1;
        while (landY < destinationWorld.getMaxHeight() - 2 && destinationWorld.getBlockAt(pb.x, landY, pb.z).getType().isSolid()) {
            landY++;
        }
        Location landingLoc = new Location(destinationWorld, pb.x + 0.5, landY, pb.z + 0.5, player.getLocation().getYaw(), player.getLocation().getPitch());

        Location origin = player.getLocation().clone();
        plugin.hud.notice(player, en
            ? String.format(Locale.ROOT, "§e[Private] Teleporting to core #%d in 3s. Do not move! (Cost: " + ServerRules.number(ServerRules.current().travelPrice(), true) + " coins)", targetIndex)
            : String.format(Locale.ROOT, "§e[Приват] Телепорт к ядру №%d через 3 с. Не двигайтесь! (Цена: " + ServerRules.number(ServerRules.current().travelPrice(), false) + " монет)", targetIndex));
        player.playSound(origin, Sound.BLOCK_NOTE_BLOCK_PLING, 1.0f, 1.0f);

        org.bukkit.scheduler.BukkitTask warmupTask = new BukkitRunnable() {
            int ticksElapsed = 0;

            @Override
            public void run() {
                if (!player.isOnline()) {
                    plugin.activeTeleportWarmups.remove(player.getUniqueId());
                    cancel();
                    return;
                }
                ticksElapsed += 5;

                Location current = player.getLocation();
                current.getWorld().spawnParticle(Particle.PORTAL, current.clone().add(0, 0.4, 0), 8, 0.2, 0.3, 0.2, 0.05);

                if (ticksElapsed % 20 == 0 && ticksElapsed < 60) {
                    player.playSound(current, Sound.BLOCK_NOTE_BLOCK_PLING, 0.8f, 1.2f);
                    int left = (60 - ticksElapsed) / 20;
                    plugin.hud.notice(player, en
                        ? "§eTeleporting to core #" + targetIndex + " in " + left + "s. Do not move!"
                        : "§eТелепорт к ядру №" + targetIndex + " через " + left + " с. Не двигайтесь!");
                }

                if (ticksElapsed >= 60) {
                    plugin.activeTeleportWarmups.remove(player.getUniqueId());
                    cancel();
                    plugin.shopPurchases.executeTeleportAsync(player, targetIndex, landingLoc);
                }
            }
        }.runTaskTimer(plugin, 5L, 5L);

        plugin.activeTeleportWarmups.put(player.getUniqueId(), warmupTask);
    }
}
