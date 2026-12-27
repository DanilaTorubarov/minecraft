package dev.mcpanel.linkbridge;

import java.net.http.HttpResponse;
import java.util.ArrayList;
import java.util.List;
import java.util.Locale;
import java.util.UUID;
import net.kyori.adventure.text.Component;
import net.kyori.adventure.text.event.ClickEvent;
import net.kyori.adventure.text.format.NamedTextColor;
import net.kyori.adventure.text.format.TextDecoration;
import org.bukkit.Sound;
import org.bukkit.Material;
import org.bukkit.NamespacedKey;
import org.bukkit.entity.Player;
import org.bukkit.event.EventHandler;
import org.bukkit.event.Listener;
import org.bukkit.event.inventory.InventoryClickEvent;
import org.bukkit.event.inventory.InventoryDragEvent;
import org.bukkit.inventory.Inventory;
import org.bukkit.inventory.ItemStack;
import org.bukkit.inventory.meta.ItemMeta;

/** /market and /sell. */
final class MarketMenu implements Listener {

    private final LinkBridgePlugin plugin;


    MarketMenu(LinkBridgePlugin plugin) {
        this.plugin = plugin;
    }


    void sellCommand(Player player, String[] args) {
        if (plugin.serviceToken.isBlank() || plugin.serviceToken.contains("${")) {
            player.sendMessage(plugin.languages.tr(player,
                "§c[Маркет] Маркетплейс не настроен на этом сервере.",
                "[Market] Marketplace is not configured on this server."));
            return;
        }
        if (args.length < 1 || args.length > 2) {
            player.sendMessage(plugin.languages.tr(player,
                "§e[Маркет] Использование: /sell <цена за шт.> [цена за весь стак]",
                "[Market] Usage: /sell <price> [price for stack]"));
            player.sendMessage(plugin.languages.tr(player,
                "§7Выставляет предмет или стак из основной руки на Маркетплейс.",
                "[Market] Lists the item or stack in your main hand on the marketplace."));
            return;
        }
        long unitPrice;
        try {
            unitPrice = SellRules.parseUnitPrice(args[0]);
        } catch (Exception e) {
            player.sendMessage(plugin.languages.tr(player,
                "§c[Маркет] Цена должна быть целым числом от 1 до 1 000 000 000.",
                "[Market] Price must be a positive integer between 1 and 1,000,000,000."));
            return;
        }
        ItemStack item = player.getInventory().getItemInMainHand();
        if (item.isEmpty() || item.getType() == Material.AIR) {
            plugin.hud.notice(player, plugin.languages.tr(player,
                "§c[Маркет] Возьмите предмет или стак на продажу в основную руку.",
                "[Market] Hold the item or stack you want to sell in your main hand."));
            return;
        }
        if (plugin.customItems.isProtectionCoreItem(item)) {
            plugin.hud.notice(player, plugin.languages.tr(player,
                "§c[Маркет] Ядро привата привязано к владельцу и не продаётся на маркете.",
                "§c[Market] Protection Cores belong to their owner and cannot be sold."));
            return;
        }
        int quantity = item.getAmount();
        if (quantity < 1 || quantity > 230) {
            plugin.hud.notice(player, plugin.languages.tr(player,
                "§c[Маркет] Недопустимое количество предметов.",
                "[Market] Invalid item quantity."));
            return;
        }
        long lotPrice;
        try {
            lotPrice = SellRules.parseLotPrice(args.length == 2 ? args[1] : null, unitPrice, quantity);
        } catch (ArithmeticException e) {
            plugin.hud.notice(player, plugin.languages.tr(player,
                "§c[Маркет] Лот дороже 1 000 000 000 монет. Укажите цену за стак.",
                "[Market] The lot is over 1,000,000,000 coins. Set a stack price."));
            return;
        } catch (Exception e) {
            player.sendMessage(plugin.languages.tr(player,
                "§c[Маркет] Цена за стак должна быть целым числом от 1 до 1 000 000 000.",
                "[Market] Price for stack must be a positive integer between 1 and 1,000,000,000."));
            return;
        }
        int slot = player.getInventory().getHeldItemSlot();
        String fingerprint;
        try {
            fingerprint = InventoryNbt.fingerprint(item.serializeAsBytes());
        } catch (Exception error) {
            plugin.hud.notice(player, plugin.languages.tr(player,
                "§c[Маркет] Не удалось прочитать этот предмет. Лот не создан.",
                "[Market] Cannot read this item. No listing was created."));
            return;
        }
        String itemJson = plugin.inventories.slotJson(item);
        plugin.itemArt.queueIconKey(item);
        String customDisplayName = (item.getItemMeta() != null && item.getItemMeta().hasDisplayName())
            ? item.getItemMeta().getDisplayName()
            : null;
        String displayName = SellRules.formatItemName(customDisplayName, item.getType().name());
        UUID uuid = player.getUniqueId();

        var payload = new com.google.gson.JsonObject();
        payload.addProperty("uuid", uuid.toString());
        payload.addProperty("slot", slot);
        payload.addProperty("fingerprint", fingerprint);
        payload.addProperty("quantity", quantity);
        payload.addProperty("unit_price", unitPrice);
        payload.addProperty("lot_price", lotPrice);
        payload.add("item", com.google.gson.JsonParser.parseString(itemJson));

        plugin.getServer().getScheduler().runTaskAsynchronously(plugin, () -> {
            HttpResponse<String> response = plugin.post(plugin.marketplaceUrl + "/sell", payload.toString(), plugin.requestTimeout);
            if (response == null) {
                marketMessage(uuid, "Нет связи с Маркетплейсом. Попробуйте чуть позже.", "Could not reach the marketplace. Try again in a moment.");
                return;
            }
            int code = response.statusCode();
            if (code == 404) {
                marketMessage(uuid, "Сначала привяжите аккаунт к сайту: /website link <код>.", "You must link your account to the website first. Use /website link <code>.");
                return;
            }
            if (code == 409) {
                marketMessage(uuid, "Сейчас выполняется другая операция с инвентарём. Повторите через секунду.", "Another inventory or marketplace transfer is pending. Try again in a moment.");
                return;
            }
            if (code == 429) {
                marketMessage(uuid, "Достигнут лимит в 100 активных лотов.", "You have reached the limit of 100 active listings.");
                return;
            }
            if (code != 201 && code != 200 && code != 202) {
                marketMessage(uuid, "Маркетплейс отклонил выставление лота (" + code + ").", "The marketplace rejected that listing request (" + code + ").");
                return;
            }
            String taskId = null;
            try {
                var bodyObj = com.google.gson.JsonParser.parseString(response.body()).getAsJsonObject();
                if (bodyObj.has("task_id")) taskId = bodyObj.get("task_id").getAsString();
            } catch (Exception ignored) {}

            plugin.deliveries.syncMarketplace();

            final String expectedTaskId = taskId;
            plugin.getServer().getScheduler().runTask(plugin, () -> {
                Player p = plugin.getServer().getPlayer(uuid);
                if (p == null || !p.isOnline() || !plugin.isAuthenticated(p)) return;
                var key = new NamespacedKey(plugin, "marketplace");
                String receipt = p.getPersistentDataContainer().getOrDefault(key, org.bukkit.persistence.PersistentDataType.STRING, "");
                boolean conflict = false;
                if (!receipt.isEmpty()) {
                    try {
                        var obj = com.google.gson.JsonParser.parseString(receipt).getAsJsonObject();
                        if (expectedTaskId == null || expectedTaskId.equals(obj.get("id").getAsString())) {
                            String status = obj.get("status").getAsString();
                            conflict = "conflict".equals(status);
                        }
                    } catch (Exception ignored) {}
                }
                if (conflict) {
                    plugin.hud.notice(p, plugin.languages.tr(p,
                        "§c[Маркет] Выставление отменено: предмет в слоте изменился.",
                        "[Market] Listing cancelled: item in slot changed."));
                } else {
                    String msg = plugin.languages.isEnglish(p)
                        ? (quantity > 1
                            ? String.format(Locale.ROOT, "[Market] Listed %s x%d for %,d coins each (lot: %,d coins).", displayName, quantity, unitPrice, lotPrice)
                            : String.format(Locale.ROOT, "[Market] Listed %s for %,d coins.", displayName, unitPrice))
                        : (quantity > 1
                            ? String.format(Locale.ROOT, "§a[Маркет] Лот выставлен: %s ×%d по %,d монет (весь стак: %,d монет).", displayName, quantity, unitPrice, lotPrice)
                            : String.format(Locale.ROOT, "§a[Маркет] Лот выставлен: %s за %,d монет.", displayName, unitPrice));
                    p.sendMessage(msg);
                }
            });
        });
    }

    private void marketMessage(UUID uuid, String text) {
        marketMessage(uuid, text, text);
    }

    private void marketMessage(UUID uuid, String ru, String en) {
        try {
            plugin.getServer().getScheduler().runTask(plugin, () -> {
                Player p = plugin.getServer().getPlayer(uuid);
                if (p != null && p.isOnline() && plugin.isAuthenticated(p)) {
                    p.sendMessage(plugin.languages.tr(p, "§b[Маркет] §7" + ru, "[Market] " + en));
                }
            });
        } catch (Exception ignored) {}
    }

    void marketCommand(Player player, String[] args) {
        if (plugin.serviceToken.isBlank() || plugin.serviceToken.contains("${")) {
            player.sendMessage(plugin.languages.tr(player,
                "§c[Маркет] Маркетплейс не настроен на этом сервере.",
                "[Market] Marketplace is not configured on this server."));
            return;
        }
        if (args.length == 0) {
            openMarket(player, 1, "");
            return;
        }
        if (args[0].equalsIgnoreCase("sell")) {
            sellCommand(player, java.util.Arrays.copyOfRange(args, 1, args.length));
            return;
        }
        if (args[0].equalsIgnoreCase("search") || args[0].equalsIgnoreCase("find")) {
            if (args.length < 2) {
                player.sendMessage(plugin.languages.tr(player,
                    "§e[Маркет] Использование: /market search <предмет или ник>",
                    "[Market] Usage: /market search <item or player name>"));
                return;
            }
            String query = String.join(" ", java.util.Arrays.copyOfRange(args, 1, args.length)).trim();
            openMarket(player, 1, query);
            return;
        }
        if (args[0].equalsIgnoreCase("page") || args[0].equalsIgnoreCase("p")) {
            if (args.length < 2) {
                player.sendMessage(plugin.languages.tr(player,
                    "§e[Маркет] Использование: /market page <номер>",
                    "[Market] Usage: /market page <number>"));
                return;
            }
            int page = MarketRules.parsePage(args[1]);
            openMarket(player, page, "");
            return;
        }
        if (args[0].equalsIgnoreCase("cancel") && args.length >= 2) {
            cancelCommand(player, args[1].trim());
            return;
        }
        try {
            int page = Integer.parseInt(args[0].trim());
            openMarket(player, Math.max(1, page), "");
            return;
        } catch (NumberFormatException ignored) {}
        String query = String.join(" ", args).trim();
        openMarket(player, 1, query);
    }

    private void openMarket(Player player, int page, String query) {
        UUID uuid = player.getUniqueId();
        plugin.hud.notice(player, plugin.languages.tr(player,
            "§b[Маркет] §7Загрузка Маркетплейса...",
            "[Market] Loading marketplace..."));
        plugin.getServer().getScheduler().runTaskAsynchronously(plugin, () -> {
            var body = new com.google.gson.JsonObject();
            body.addProperty("buyer_uuid", uuid.toString());
            body.addProperty("page", page);
            body.addProperty("page_size", 45);
            body.addProperty("query", query == null ? "" : query);

            HttpResponse<String> response = plugin.post(plugin.marketplaceListingsUrl, body.toString(), plugin.requestTimeout);
            if (response == null || response.statusCode() != 200) {
                plugin.getServer().getScheduler().runTask(plugin, () -> {
                    if (player.isOnline() && plugin.isAuthenticated(player)) {
                        plugin.hud.notice(player, plugin.languages.tr(player,
                            "§c[Маркет] Не удалось загрузить лоты. Попробуйте чуть позже.",
                            "[Market] Could not load marketplace listings. Try again shortly."));
                    }
                });
                return;
            }

            try {
                var json = com.google.gson.JsonParser.parseString(response.body()).getAsJsonObject();
                int curPage = json.has("page") ? json.get("page").getAsInt() : page;
                int totalPages = json.has("total_pages") ? json.get("total_pages").getAsInt() : 1;
                long buyerCoins = json.has("buyer_coins") ? json.get("buyer_coins").getAsLong() : 0L;
                var listingsArr = json.has("listings") ? json.get("listings").getAsJsonArray() : new com.google.gson.JsonArray();

                List<MarketListingEntry> entries = new ArrayList<>();
                for (var elem : listingsArr) {
                    var obj = elem.getAsJsonObject();
                    String id = obj.get("id").getAsString();
                    String seller = obj.get("seller").getAsString();
                    String sellerUuid = obj.get("seller_uuid").getAsString();
                    boolean isMine = obj.has("is_mine") && obj.get("is_mine").getAsBoolean();
                    int remaining = obj.get("remaining").getAsInt();
                    Long unitPrice = obj.has("unit_price") && !obj.get("unit_price").isJsonNull() ? obj.get("unit_price").getAsLong() : null;
                    Long lotPrice = obj.has("lot_price") && !obj.get("lot_price").isJsonNull() ? obj.get("lot_price").getAsLong() : null;
                    String itemBytes = obj.has("item_bytes") && !obj.get("item_bytes").isJsonNull() ? obj.get("item_bytes").getAsString() : null;

                    var itemObj = obj.has("item") && obj.get("item").isJsonObject() ? obj.get("item").getAsJsonObject() : null;
                    String itemKey = itemObj != null && itemObj.has("key") ? itemObj.get("key").getAsString() : "minecraft:chest";
                    String displayName = itemObj != null && itemObj.has("display_name") && !itemObj.get("display_name").isJsonNull()
                        ? itemObj.get("display_name").getAsString()
                        : null;

                    ItemStack raw = null;
                    if (itemBytes != null && !itemBytes.isEmpty()) {
                        try {
                            raw = ItemStack.deserializeBytes(java.util.Base64.getDecoder().decode(itemBytes));
                        } catch (Exception ignored) {}
                    }
                    if (raw == null || raw.isEmpty()) {
                        String matName = itemKey.startsWith("minecraft:") ? itemKey.substring("minecraft:".length()).toUpperCase(Locale.ROOT) : itemKey.toUpperCase(Locale.ROOT);
                        Material mat = Material.matchMaterial(matName);
                        if (mat == null) mat = Material.CHEST;
                        raw = new ItemStack(mat);
                    }
                    if (displayName == null) {
                        displayName = SellRules.formatItemName(null, raw.getType().name());
                    }

                    entries.add(new MarketListingEntry(id, seller, sellerUuid, isMine, remaining, unitPrice, lotPrice, displayName, raw));
                }

                plugin.getServer().getScheduler().runTask(plugin, () -> {
                    if (!player.isOnline() || !plugin.isAuthenticated(player)) return;
                    boolean en = plugin.languages.isEnglish(player);

                    MarketHolder holder = new MarketHolder(curPage, totalPages, query, buyerCoins);
                    String title = MarketRules.formatInventoryTitle(curPage, totalPages, query, en);
                    Inventory inv = org.bukkit.Bukkit.createInventory(holder, 54, net.kyori.adventure.text.Component.text(title));
                    holder.setInventory(inv);

                    // Slots 0..44: listings
                    for (int i = 0; i < entries.size() && i < 45; i++) {
                        MarketListingEntry entry = entries.get(i);
                        ItemStack display = entry.rawItem().clone();
                        display.setAmount(Math.min(entry.remaining(), display.getMaxStackSize()));

                        ItemMeta meta = display.getItemMeta();
                        if (meta != null) {
                            List<net.kyori.adventure.text.Component> lore = new ArrayList<>();
                            if (meta.hasLore() && meta.lore() != null) {
                                lore.addAll(meta.lore());
                            }
                            lore.add(net.kyori.adventure.text.Component.text("§8----------------------------"));
                            lore.add(net.kyori.adventure.text.Component.text((en ? "§7Seller: §f" : "§7Продавец: §f") + entry.seller()));
                            lore.add(net.kyori.adventure.text.Component.text((en ? "§7Available: §e" : "§7В наличии: §e") + entry.remaining()));
                            if (entry.unitPrice() != null) {
                                lore.add(net.kyori.adventure.text.Component.text(en
                                    ? String.format(Locale.ROOT, "§7Unit Price: §6%,d coins", entry.unitPrice())
                                    : String.format(Locale.ROOT, "§7Цена за шт.: §6%,d монет", entry.unitPrice())));
                            }
                            if (entry.lotPrice() != null) {
                                lore.add(net.kyori.adventure.text.Component.text(en
                                    ? String.format(Locale.ROOT, "§7Lot Price: §6%,d coins", entry.lotPrice())
                                    : String.format(Locale.ROOT, "§7За весь лот: §6%,d монет", entry.lotPrice())));
                            }
                            lore.add(net.kyori.adventure.text.Component.text(""));
                            if (entry.isMine()) {
                                lore.add(net.kyori.adventure.text.Component.text(en ? "§b[Your Listing]" : "§b[Ваш лот]"));
                                lore.add(net.kyori.adventure.text.Component.text(en ? "§cShift-Click to Cancel" : "§cShift-Клик: снять с продажи"));
                            } else {
                                lore.add(net.kyori.adventure.text.Component.text(en ? "§a§lClick to Purchase" : "§a§lНажмите для покупки"));
                                if (entry.unitPrice() != null && entry.lotPrice() != null && entry.remaining() > 1) {
                                    lore.add(net.kyori.adventure.text.Component.text(en
                                        ? "§eLeft-Click: §fBuy 1 §7| §eRight-Click: §fBuy All"
                                        : "§eЛКМ: §fкупить 1 §7| §eПКМ: §fвыкупить всё"));
                                } else if (entry.lotPrice() != null && entry.remaining() > 1) {
                                    lore.add(net.kyori.adventure.text.Component.text(en
                                        ? "§eClick: §fBuy Whole Lot"
                                        : "§eКлик: §fвыкупить весь лот"));
                                } else {
                                    lore.add(net.kyori.adventure.text.Component.text(en ? "§eClick: §fBuy" : "§eКлик: §fкупить"));
                                }
                            }
                            lore.add(net.kyori.adventure.text.Component.text("§8----------------------------"));
                            meta.lore(lore);
                            display.setItemMeta(meta);
                        }

                        inv.setItem(i, display);
                        holder.putListing(i, entry);
                    }

                    // Bottom navigation row: slots 45..53
                    ItemStack pane = new ItemStack(Material.GRAY_STAINED_GLASS_PANE);
                    ItemMeta paneMeta = pane.getItemMeta();
                    if (paneMeta != null) {
                        paneMeta.displayName(net.kyori.adventure.text.Component.text(" "));
                        pane.setItemMeta(paneMeta);
                    }
                    for (int slot = 45; slot < 54; slot++) {
                        inv.setItem(slot, pane);
                    }

                    // Slot 45: Previous page
                    if (curPage > 1) {
                        ItemStack prev = new ItemStack(Material.ARROW);
                        ItemMeta prevMeta = prev.getItemMeta();
                        if (prevMeta != null) {
                            prevMeta.displayName(net.kyori.adventure.text.Component.text(en ? "§a◄ Previous Page" : "§a◄ Назад"));
                            prevMeta.lore(List.of(net.kyori.adventure.text.Component.text((en ? "§7Go to page " : "§7Открыть страницу ") + (curPage - 1))));
                            prev.setItemMeta(prevMeta);
                        }
                        inv.setItem(45, prev);
                    }

                    // Slot 48: Coins balance
                    ItemStack bal = new ItemStack(Material.SUNFLOWER);
                    ItemMeta balMeta = bal.getItemMeta();
                    if (balMeta != null) {
                        balMeta.displayName(net.kyori.adventure.text.Component.text(en ? "§6Your Balance" : "§6Ваш баланс"));
                        balMeta.lore(List.of(net.kyori.adventure.text.Component.text(en
                            ? String.format(Locale.ROOT, "§e%,d coins", buyerCoins)
                            : String.format(Locale.ROOT, "§e%,d монет", buyerCoins))));
                        bal.setItemMeta(balMeta);
                    }
                    inv.setItem(48, bal);

                    // Slot 49: Market info & refresh
                    ItemStack info = new ItemStack(Material.COMPASS);
                    ItemMeta infoMeta = info.getItemMeta();
                    if (infoMeta != null) {
                        infoMeta.displayName(net.kyori.adventure.text.Component.text(en ? "§eMarketplace Info" : "§eО Маркетплейсе"));
                        List<net.kyori.adventure.text.Component> infoLore = new ArrayList<>();
                        infoLore.add(net.kyori.adventure.text.Component.text((en ? "§7Page: §f" : "§7Страница: §f") + curPage + "§7/§f" + totalPages));
                        if (query != null && !query.isBlank()) {
                            infoLore.add(net.kyori.adventure.text.Component.text((en ? "§7Filter: §e\"" : "§7Поиск: §e«") + query + (en ? "\"" : "»")));
                            infoLore.add(net.kyori.adventure.text.Component.text(en ? "§cClick to clear search filter" : "§cНажмите, чтобы сбросить фильтр"));
                        } else {
                            infoLore.add(net.kyori.adventure.text.Component.text(en ? "§aClick to refresh listings" : "§aНажмите, чтобы обновить список"));
                        }
                        infoMeta.lore(infoLore);
                        info.setItemMeta(infoMeta);
                    }
                    inv.setItem(49, info);

                    // Slot 50: Sell item button
                    ItemStack sellInfo = new ItemStack(Material.GOLD_INGOT);
                    ItemMeta sellMeta = sellInfo.getItemMeta();
                    if (sellMeta != null) {
                        sellMeta.displayName(net.kyori.adventure.text.Component.text(en ? "§a§lSell Item" : "§a§lПродать предмет"));
                        sellMeta.lore(en
                            ? List.of(
                                net.kyori.adventure.text.Component.text("§7Hold an item in your main hand"),
                                net.kyori.adventure.text.Component.text("§7and click to prepare §e/ah sell <price>§7."),
                                net.kyori.adventure.text.Component.text("§8Also works: /sell <price> [stack price]")
                            )
                            : List.of(
                                net.kyori.adventure.text.Component.text("§7Возьмите предмет в основную руку"),
                                net.kyori.adventure.text.Component.text("§7и нажмите, чтобы ввести §e/ah sell <цена>§7."),
                                net.kyori.adventure.text.Component.text("§8Также работает: /sell <цена> [цена за стак]")
                            ));
                        sellInfo.setItemMeta(sellMeta);
                    }
                    inv.setItem(50, sellInfo);

                    // Slot 53: Next page
                    if (curPage < totalPages) {
                        ItemStack next = new ItemStack(Material.ARROW);
                        ItemMeta nextMeta = next.getItemMeta();
                        if (nextMeta != null) {
                            nextMeta.displayName(net.kyori.adventure.text.Component.text(en ? "§aNext Page ►" : "§aВперёд ►"));
                            nextMeta.lore(List.of(net.kyori.adventure.text.Component.text((en ? "§7Go to page " : "§7Открыть страницу ") + (curPage + 1))));
                            next.setItemMeta(nextMeta);
                        }
                        inv.setItem(53, next);
                    }

                    player.openInventory(inv);
                });
            } catch (Exception e) {
                plugin.getLogger().warning("Error displaying marketplace inventory: " + e.getMessage());
            }
        });
    }

    private void cancelCommand(Player player, String listingId) {
        plugin.hud.notice(player, plugin.languages.tr(player,
            "§b[Маркет] §7Снимаем лот с продажи...",
            "[Market] Cancelling listing..."));
        plugin.getServer().getScheduler().runTaskAsynchronously(plugin, () -> {
            var body = new com.google.gson.JsonObject();
            body.addProperty("uuid", player.getUniqueId().toString());
            body.addProperty("listing_id", listingId);

            HttpResponse<String> response = plugin.post(plugin.marketplaceCancelUrl, body.toString(), plugin.requestTimeout);
            int code = response == null ? 500 : response.statusCode();

            plugin.getServer().getScheduler().runTask(plugin, () -> {
                if (!player.isOnline() || !plugin.isAuthenticated(player)) return;
                if (code == 200 || code == 202) {
                    player.sendMessage(plugin.languages.tr(player,
                        "§a[Маркет] Лот снят! Предметы вернутся в ваш инвентарь.",
                        "[Market] Listing cancelled! Your items will be returned to your inventory."));
                    plugin.deliveries.syncMarketplace();
                } else if (code == 404) {
                    plugin.hud.notice(player, plugin.languages.tr(player,
                        "§c[Маркет] Лот не найден или принадлежит не вам.",
                        "[Market] Listing not found or not owned by you."));
                } else if (code == 429) {
                    plugin.hud.notice(player, plugin.languages.tr(player,
                        "§e[Маркет] Уже ждут 5 доставок. Освободите место в инвентаре.",
                        "[Market] 5 deliveries are already waiting. Free some inventory space."));
                } else {
                    plugin.hud.notice(player, plugin.languages.tr(player,
                        "§c[Маркет] Не удалось снять лот (" + code + ").",
                        "[Market] Failed to cancel listing (" + code + ")."));
                }
            });
        });
    }

    private void buyListingInGame(Player player, MarketListingEntry entry, String pricing, int quantity, long total) {
        UUID uuid = player.getUniqueId();
        player.closeInventory();
        plugin.hud.notice(player, plugin.languages.isEnglish(player)
            ? String.format(Locale.ROOT, "[Market] Purchasing %dx %s for %,d coins...", quantity, entry.displayName(), total)
            : String.format(Locale.ROOT, "§b[Маркет] §7Покупаем %d× %s за %,d монет...", quantity, entry.displayName(), total));

        plugin.getServer().getScheduler().runTaskAsynchronously(plugin, () -> {
            var body = new com.google.gson.JsonObject();
            body.addProperty("buyer_uuid", uuid.toString());
            body.addProperty("listing_id", entry.id());
            body.addProperty("pricing", pricing);
            body.addProperty("quantity", quantity);
            body.addProperty("expected_total", total);
            body.addProperty("expected_remaining", entry.remaining());

            HttpResponse<String> response = plugin.post(plugin.marketplaceBuyUrl, body.toString(), plugin.requestTimeout);
            int code = response == null ? 500 : response.statusCode();

            plugin.getServer().getScheduler().runTask(plugin, () -> {
                if (!player.isOnline() || !plugin.isAuthenticated(player)) return;
                if (code == 200 || code == 202) {
                    player.sendMessage(plugin.languages.isEnglish(player)
                        ? String.format(Locale.ROOT, "[Market] Successfully purchased %dx %s for %,d coins!", quantity, entry.displayName(), total)
                        : String.format(Locale.ROOT, "§a[Маркет] Куплено %d× %s за %,d монет!", quantity, entry.displayName(), total));
                    try {
                        player.playSound(player.getLocation(), org.bukkit.Sound.ENTITY_PLAYER_LEVELUP, 1.0f, 1.0f);
                    } catch (Exception ignored) {}
                    plugin.deliveries.syncMarketplace();
                } else if (code == 404) {
                    plugin.hud.notice(player, plugin.languages.tr(player,
                        "§e[Маркет] Этот лот уже недоступен.",
                        "[Market] That listing is no longer available."));
                } else if (code == 422) {
                    plugin.hud.notice(player, plugin.languages.tr(player,
                        "§c[Маркет] Недостаточно монет для покупки.",
                        "[Market] You do not have enough coins to purchase this item."));
                } else if (code == 429) {
                    plugin.hud.notice(player, plugin.languages.tr(player,
                        "§e[Маркет] У вас уже 5 ожидающих доставок. Освободите место в инвентаре.",
                        "[Market] 5 deliveries are already waiting. Free some inventory space."));
                } else if (code == 409) {
                    plugin.hud.notice(player, plugin.languages.tr(player,
                        "§e[Маркет] Лот уже раскупили или обновили.",
                        "[Market] Marketplace conflict: the item was already sold or updated."));
                } else {
                    plugin.hud.notice(player, plugin.languages.tr(player,
                        "§c[Маркет] Покупка не удалась (" + code + ").",
                        "[Market] Purchase failed (" + code + ")."));
                }
            });
        });
    }

    @EventHandler
    public void onMarketInventoryClick(InventoryClickEvent event) {
        if (!(event.getWhoClicked() instanceof Player player)) return;
        if (!(event.getInventory().getHolder() instanceof MarketHolder holder)) return;

        event.setCancelled(true);
        if (event.getClickedInventory() != event.getInventory()) return;

        int slot = event.getSlot();
        if (slot < 0 || slot >= 54) return;

        if (slot == 45 && holder.getPage() > 1) {
            openMarket(player, holder.getPage() - 1, holder.getQuery());
            return;
        }
        if (slot == 53 && holder.getPage() < holder.getTotalPages()) {
            openMarket(player, holder.getPage() + 1, holder.getQuery());
            return;
        }
        if (slot == 49) {
            if (holder.getQuery() != null && !holder.getQuery().isBlank()) {
                openMarket(player, 1, "");
            } else {
                openMarket(player, holder.getPage(), "");
            }
            return;
        }
        if (slot == 50) {
            player.closeInventory();
            try {
                player.playSound(player.getLocation(), Sound.UI_BUTTON_CLICK, 0.8f, 1.1f);
            } catch (Exception ignored) {}
            boolean en = plugin.languages.isEnglish(player);
            ItemStack held = player.getInventory().getItemInMainHand();
            if (held.isEmpty() || held.getType() == Material.AIR) {
                plugin.hud.notice(player, en
                    ? "[Market] Hold the item you want to sell in your main hand first."
                    : "§e[Маркет] Сначала возьмите предмет на продажу в основную руку.");
            }
            player.sendMessage(
                Component.text(en ? "[Market] " : "[Маркет] ", NamedTextColor.AQUA)
                    .append(Component.text(
                        en ? "Click to enter " : "Нажмите, чтобы ввести ",
                        NamedTextColor.GRAY
                    ))
                    .append(
                        Component.text(
                            en ? "/ah sell <price> [stack price]" : "/ah sell <цена> [цена за стак]",
                            NamedTextColor.YELLOW,
                            TextDecoration.UNDERLINED
                        ).clickEvent(ClickEvent.suggestCommand("/ah sell "))
                    )
            );
            return;
        }

        MarketListingEntry entry = holder.getListing(slot);
        if (entry == null) return;

        if (entry.isMine()) {
            if (event.isShiftClick()) {
                player.closeInventory();
                cancelCommand(player, entry.id());
            } else {
                plugin.hud.notice(player, plugin.languages.tr(player,
                    "§e[Маркет] Это ваш лот. Нажмите Shift+ЛКМ, чтобы снять его и вернуть предметы.",
                    "[Market] This is your listing. Shift-click to cancel it and retrieve the items."));
            }
            return;
        }

        boolean buyLot = event.isRightClick() && entry.lotPrice() != null;
        int quantity = MarketRules.computePurchaseQuantity(buyLot, entry.unitPrice(), entry.lotPrice(), entry.remaining());
        long total;
        try {
            total = MarketRules.computePurchaseTotal(buyLot, entry.unitPrice(), entry.lotPrice(), quantity, entry.remaining());
        } catch (Exception e) {
            plugin.hud.notice(player, plugin.languages.tr(player,
                "§c[Маркет] Неверная стоимость покупки.",
                "[Market] Invalid purchase pricing."));
            return;
        }

        String pricing = buyLot ? "lot" : (entry.unitPrice() != null ? "unit" : "lot");
        if (holder.getBuyerCoins() < total) {
            plugin.hud.notice(player, plugin.languages.isEnglish(player)
                ? String.format(Locale.ROOT, "[Market] You need %,d coins but only have %,d.", total, holder.getBuyerCoins())
                : String.format(Locale.ROOT, "§c[Маркет] Нужно %,d монет, а у вас %,d.", total, holder.getBuyerCoins()));
            return;
        }

        buyListingInGame(player, entry, pricing, quantity, total);
    }

    @EventHandler
    public void onMarketInventoryDrag(InventoryDragEvent event) {
        if (event.getInventory().getHolder() instanceof MarketHolder) {
            event.setCancelled(true);
        }
    }
}
