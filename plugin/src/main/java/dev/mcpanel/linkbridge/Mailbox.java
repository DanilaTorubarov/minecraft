package dev.mcpanel.linkbridge;

import java.util.ArrayList;
import java.util.List;
import java.util.Locale;
import java.util.Map;
import java.util.UUID;
import java.util.concurrent.ConcurrentHashMap;
import net.kyori.adventure.text.Component;
import net.kyori.adventure.text.event.ClickEvent;
import net.kyori.adventure.text.event.HoverEvent;
import net.kyori.adventure.text.format.NamedTextColor;
import net.kyori.adventure.text.format.TextDecoration;
import org.bukkit.Sound;
import org.bukkit.Material;
import org.bukkit.NamespacedKey;
import org.bukkit.enchantments.Enchantment;
import org.bukkit.entity.Player;
import org.bukkit.event.EventHandler;
import org.bukkit.event.EventPriority;
import org.bukkit.event.Listener;
import org.bukkit.event.inventory.InventoryClickEvent;
import org.bukkit.inventory.Inventory;
import org.bukkit.inventory.ItemStack;
import org.bukkit.inventory.meta.EnchantmentStorageMeta;
import org.bukkit.inventory.meta.ItemMeta;

/** /mail: parcels and letters. */
final class Mailbox implements Listener {

    private final LinkBridgePlugin plugin;

    private final Map<UUID, Integer> lastKnownPendingMailCount = new ConcurrentHashMap<>();
    private static final String MAIL_GUI_TITLE = "§bПочта — Посылки";

    Mailbox(LinkBridgePlugin plugin) {
        this.plugin = plugin;
    }


    private void sendMailNotification(Player player, int count) {
        Component msg = Component.text(plugin.languages.tr(player,
            "§b[Почта] §fУ вас есть непрочитанные посылки (" + count + "). ",
            "§b[Mail] §fYou have " + count + " pending parcel(s). "))
            .append(Component.text(plugin.languages.tr(player, "[Открыть почту]", "[Open Mail]"), NamedTextColor.GREEN, TextDecoration.BOLD)
                .clickEvent(ClickEvent.runCommand("/mail"))
                .hoverEvent(HoverEvent.showText(Component.text(plugin.languages.tr(player, "Нажмите, чтобы открыть /mail", "Click to open /mail")))));
        player.sendMessage(msg);
        player.playSound(player.getLocation(), Sound.ENTITY_EXPERIENCE_ORB_PICKUP, 1.0f, 1.2f);
    }

    void pollMailNotifications() {
        if (!plugin.isEnabled()) return;
        for (Player p : plugin.getServer().getOnlinePlayers()) {
            if (!plugin.isAuthenticated(p)) continue;
            UUID uuid = p.getUniqueId();
            var resp = plugin.post(plugin.internalBase + "/mail/pending", "{\"uuid\":\"" + uuid + "\"}", plugin.requestTimeout);
            if (resp != null && resp.statusCode() == 200) {
                try {
                    var root = com.google.gson.JsonParser.parseString(resp.body());
                    int count;
                    if (root.isJsonArray()) {
                        count = root.getAsJsonArray().size();
                    } else {
                        var obj = root.getAsJsonObject();
                        count = obj.has("count") && !obj.get("count").isJsonNull()
                            ? obj.get("count").getAsInt()
                            : (obj.has("parcels") && obj.get("parcels").isJsonArray() ? obj.getAsJsonArray("parcels").size() : 0);
                    }
                    Integer prev = lastKnownPendingMailCount.put(uuid, count);
                    if (count > 0 && (prev == null || count > prev)) {
                        plugin.getServer().getScheduler().runTask(plugin, () -> {
                            if (p.isOnline()) sendMailNotification(p, count);
                        });
                    }
                } catch (Exception ignored) {}
            }
        }
    }

    void mailCommand(Player player) {
        UUID uuid = player.getUniqueId();
        plugin.hud.notice(player, plugin.languages.tr(player, "§7[Почта] Загрузка посылок...", "§7[Mail] Loading parcels..."));
        plugin.getServer().getScheduler().runTaskAsynchronously(plugin, () -> {
            var resp = plugin.post(plugin.internalBase + "/mail/pending", "{\"uuid\":\"" + uuid + "\"}", plugin.requestTimeout);
            plugin.getServer().getScheduler().runTask(plugin, () -> {
                if (!player.isOnline()) return;
                if (resp == null || resp.statusCode() != 200) {
                    plugin.hud.notice(player, plugin.languages.tr(player, "§c[Почта] Не удалось загрузить посылки.", "§c[Mail] Failed to load parcels."));
                    return;
                }
                try {
                    var root = com.google.gson.JsonParser.parseString(resp.body());
                    com.google.gson.JsonArray arr;
                    if (root.isJsonArray()) {
                        arr = root.getAsJsonArray();
                    } else if (root.isJsonObject() && root.getAsJsonObject().has("parcels") && root.getAsJsonObject().get("parcels").isJsonArray()) {
                        arr = root.getAsJsonObject().getAsJsonArray("parcels");
                    } else {
                        arr = new com.google.gson.JsonArray();
                    }
                    lastKnownPendingMailCount.put(uuid, arr.size());
                    if (arr.isEmpty()) {
                        plugin.hud.notice(player, plugin.languages.tr(player, "§e[Почта] У вас нет ожидающих посылок.", "§e[Mail] You have no pending parcels."));
                        return;
                    }
                    var inv = plugin.getServer().createInventory(null, 54, Component.text(MAIL_GUI_TITLE));
                    NamespacedKey parcelKey = new NamespacedKey(plugin, "mail_parcel_id");
                    int slot = 0;
                    for (var elem : arr) {
                        if (slot >= 45) break;
                        var obj = elem.getAsJsonObject();
                        String id = obj.get("id").getAsString();
                        String sender = obj.has("sender_username") && !obj.get("sender_username").isJsonNull()
                            ? obj.get("sender_username").getAsString() : "Server";
                        String message = obj.has("message") && !obj.get("message").isJsonNull()
                            ? obj.get("message").getAsString() : "";
                        int qty = obj.has("quantity") && !obj.get("quantity").isJsonNull() ? obj.get("quantity").getAsInt() : 1;

                        ItemStack icon = new ItemStack(Material.CHEST);
                        var meta = icon.getItemMeta();
                        meta.displayName(Component.text("§eПосылка от " + sender));
                        List<Component> lore = new ArrayList<>();
                        lore.add(Component.text("§7Количество: §f" + qty));
                        if (!message.isBlank()) {
                            lore.add(Component.text("§7Сообщение: §f" + message));
                        }
                        lore.add(Component.text("§aНажмите, чтобы забрать"));
                        meta.lore(lore);
                        meta.getPersistentDataContainer().set(parcelKey, org.bukkit.persistence.PersistentDataType.STRING, id);
                        icon.setItemMeta(meta);
                        inv.setItem(slot++, icon);
                    }
                    ItemStack claimAll = new ItemStack(Material.EMERALD_BLOCK);
                    var allMeta = claimAll.getItemMeta();
                    allMeta.displayName(Component.text("§a§lЗабрать все посылки"));
                    allMeta.getPersistentDataContainer().set(parcelKey, org.bukkit.persistence.PersistentDataType.STRING, "__ALL__");
                    claimAll.setItemMeta(allMeta);
                    inv.setItem(49, claimAll);
                    player.openInventory(inv);
                } catch (Exception e) {
                    plugin.hud.notice(player, plugin.languages.tr(player, "§c[Почта] Ошибка при открытии почты.", "§c[Mail] Error opening mailbox."));
                }
            });
        });
    }

    @EventHandler(priority = EventPriority.HIGH)
    public void onMailGuiClick(InventoryClickEvent event) {
        if (!(event.getWhoClicked() instanceof Player player)) return;
        if (!event.getView().title().equals(Component.text(MAIL_GUI_TITLE))) return;
        event.setCancelled(true);
        ItemStack clicked = event.getCurrentItem();
        if (clicked == null || clicked.getType().isAir() || !clicked.hasItemMeta()) return;
        NamespacedKey parcelKey = new NamespacedKey(plugin, "mail_parcel_id");
        String parcelId = clicked.getItemMeta().getPersistentDataContainer().get(parcelKey, org.bukkit.persistence.PersistentDataType.STRING);
        if (parcelId == null || parcelId.isBlank()) return;

        player.closeInventory();
        claimMail(player, "__ALL__".equals(parcelId) ? null : parcelId);
    }

    void checkPendingMail(Player player) {
        if (!plugin.isEnabled() || player == null || !player.isOnline()) return;
        String uuid = player.getUniqueId().toString();
        plugin.getServer().getScheduler().runTaskLaterAsynchronously(plugin, () -> {
            if (!player.isOnline() || !plugin.isAuthenticated(player)) return;
            try {
                var body = new com.google.gson.JsonObject();
                body.addProperty("uuid", uuid);
                var resp = plugin.post(plugin.internalBase + "/mail/pending", body.toString(), plugin.requestTimeout);
                if (resp != null && resp.statusCode() == 200) {
                    var json = com.google.gson.JsonParser.parseString(resp.body()).getAsJsonObject();
                    if (json.has("has_pending") && json.get("has_pending").getAsBoolean()) {
                        var senders = json.getAsJsonArray("senders");
                        String sender = senders.size() > 0 ? senders.get(0).getAsString() : "someone";
                        plugin.getServer().getScheduler().runTask(plugin, () -> {
                            if (!player.isOnline() || !plugin.isAuthenticated(player)) return;
                            player.sendMessage(String.format(Locale.ROOT,
                                plugin.languages.tr(player,
                                    "§6§l[Почта] §eВам пришла посылка от §b%s§e! Напишите §a/mail claim§e.",
                                    "§6§l[Mail] §eYou received a delivery from §b%s§e! Type §a/mail claim§e."),
                                sender));
                            player.playSound(player.getLocation(), Sound.ENTITY_EXPERIENCE_ORB_PICKUP, 1.0f, 1.0f);
                        });
                    }
                }
            } catch (Exception e) {
                plugin.getLogger().warning("Failed to check pending mail on login: " + e.getMessage());
            }
        }, 30L);
    }

    private void openMailboxGui(Player player) {
        UUID uuid = player.getUniqueId();
        String uuidStr = uuid.toString();
        boolean en = Languages.isEnglish(plugin.languages.getPlayerLang(player));
        plugin.hud.notice(player, en ? "§e[Mail] Opening your postal inbox..." : "§e[Почта] Открытие почтового ящика...");
        plugin.getServer().getScheduler().runTaskAsynchronously(plugin, () -> {
            try {
                var body = new com.google.gson.JsonObject();
                body.addProperty("uuid", uuidStr);
                var resp = plugin.post(plugin.internalBase + "/mail/pending", body.toString(), plugin.requestTimeout);
                com.google.gson.JsonArray senders = new com.google.gson.JsonArray();
                int count = 0;
                if (resp != null && resp.statusCode() == 200) {
                    var json = com.google.gson.JsonParser.parseString(resp.body()).getAsJsonObject();
                    count = json.get("count").getAsInt();
                    if (json.has("senders") && json.get("senders").isJsonArray()) {
                        senders = json.getAsJsonArray("senders");
                    }
                }
                int finalCount = count;
                com.google.gson.JsonArray finalSenders = senders;

                plugin.getServer().getScheduler().runTask(plugin, () -> {
                    if (!player.isOnline()) return;
                    boolean enNow = Languages.isEnglish(plugin.languages.getPlayerLang(player));

                    MailboxHolder holder = new MailboxHolder(finalSenders);
                    Inventory inv = org.bukkit.Bukkit.createInventory(holder, 27,
                        Component.text(enNow ? "§8Postal Mailbox & Deliveries" : "§8Почтовый ящик и посылки"));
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

                    // Slot 4: Mail status overview
                    ItemStack letter = new ItemStack(finalCount > 0 ? Material.WRITTEN_BOOK : Material.BOOK);
                    ItemMeta lm = letter.getItemMeta();
                    if (lm != null) {
                        lm.displayName(Component.text(finalCount > 0
                            ? (enNow ? "§6§l📬 Incoming Deliveries (" + finalCount + ")" : "§6§l📬 Входящие посылки (" + finalCount + ")")
                            : (enNow ? "§7📭 Mailbox is Empty" : "§7📭 Почтовый ящик пуст")));
                        List<Component> lore = new ArrayList<>();
                        lore.add(Component.text((enNow ? "§7Player: §f" : "§7Игрок: §f") + player.getName()));
                        lore.add(Component.text((enNow ? "§7Pending deliveries: §e" : "§7Ожидает посылок: §e") + finalCount));
                        if (finalCount > 0 && finalSenders.size() > 0) {
                            lore.add(Component.text(enNow ? "§7From:" : "§7Отправители:"));
                            for (int s = 0; s < Math.min(finalSenders.size(), 3); s++) {
                                lore.add(Component.text("  §b• " + finalSenders.get(s).getAsString()));
                            }
                            if (finalSenders.size() > 3) {
                                lore.add(Component.text(enNow ? "  §7...and " + (finalSenders.size() - 3) + " more" : "  §7...и ещё " + (finalSenders.size() - 3)));
                            }
                        } else {
                            lore.add(Component.text(enNow ? "§8No parcels waiting right now." : "§8Сейчас нет ожидающих посылок."));
                        }
                        lm.lore(lore);
                        letter.setItemMeta(lm);
                    }
                    inv.setItem(4, letter);

                    // Slot 13: Main action button (Claim All or Refresh)
                    if (finalCount > 0) {
                        ItemStack claimBox = new ItemStack(Material.CHEST);
                        ItemMeta cbm = claimBox.getItemMeta();
                        if (cbm != null) {
                            cbm.displayName(Component.text(enNow ? "§a§l▶ Claim All Deliveries (" + finalCount + ")" : "§a§l▶ Забрать все посылки (" + finalCount + ")"));
                            cbm.lore(enNow ? List.of(
                                Component.text("§7Click to collect all pending parcels,"),
                                Component.text("§7items, and coins into your inventory."),
                                Component.text(""),
                                Component.text("§a§l[Click to Claim All]")
                            ) : List.of(
                                Component.text("§7Нажмите, чтобы забрать все посылки,"),
                                Component.text("§7предметы и монеты себе."),
                                Component.text(""),
                                Component.text("§a§l[Нажмите, чтобы забрать всё]")
                            ));
                            claimBox.setItemMeta(cbm);
                        }
                        inv.setItem(13, claimBox);
                    } else {
                        ItemStack emptyBox = new ItemStack(Material.BARRIER);
                        ItemMeta ebm = emptyBox.getItemMeta();
                        if (ebm != null) {
                            ebm.displayName(Component.text(enNow ? "§cNo Deliveries to Claim" : "§cПосылок пока нет"));
                            ebm.lore(enNow ? List.of(
                                Component.text("§7You can receive parcels and gifts"),
                                Component.text("§7sent from the website or other players."),
                                Component.text(""),
                                Component.text("§e[Click to Refresh]")
                            ) : List.of(
                                Component.text("§7Сюда приходят посылки и подарки"),
                                Component.text("§7с сайта или от других игроков."),
                                Component.text(""),
                                Component.text("§e[Нажмите для обновления]")
                            ));
                            emptyBox.setItemMeta(ebm);
                        }
                        inv.setItem(13, emptyBox);
                    }

                    player.openInventory(inv);
                    player.playSound(player.getLocation(), Sound.ITEM_ARMOR_EQUIP_GENERIC, 0.8f, 1.2f);
                });
            } catch (Exception e) {
                plugin.getLogger().warning("[Mail] Failed to load mailbox GUI: " + e.getMessage());
            }
        });
    }

    void handleMailboxClick(Player player, MailboxHolder holder, int slot) {
        if (slot == 13) {
            player.closeInventory();
            if (holder.getPendingList().size() > 0) {
                handleMailCommand(player, new String[]{"claim"});
            } else {
                openMailboxGui(player);
            }
        }
    }

    private ItemStack buildStaffMailItem(com.google.gson.JsonObject it) {
        String key = it.has("key") ? it.get("key").getAsString() : "minecraft:chest";
        Material mat = Material.matchMaterial(key);
        if (mat == null || !mat.isItem() || mat.isAir()) mat = Material.CHEST;
        ItemStack stack = new ItemStack(mat, 1);
        var meta = stack.getItemMeta();
        if (meta != null) {
            if (it.has("display_name") && !it.get("display_name").isJsonNull()) {
                meta.displayName(Component.text(it.get("display_name").getAsString()));
            }
            if (it.has("enchantments") && it.get("enchantments").isJsonObject()) {
                var enchRegistry = io.papermc.paper.registry.RegistryAccess
                    .registryAccess()
                    .getRegistry(io.papermc.paper.registry.RegistryKey.ENCHANTMENT);
                var enchObj = it.getAsJsonObject("enchantments");
                for (var enchEntry : enchObj.entrySet()) {
                    String rawKey = enchEntry.getKey().trim().toLowerCase(Locale.ROOT);
                    if (rawKey.startsWith("minecraft:")) {
                        rawKey = rawKey.substring("minecraft:".length());
                    }
                    NamespacedKey enchKey = NamespacedKey.minecraft(rawKey);
                    Enchantment ench = enchRegistry.get(enchKey);
                    int level = Math.max(1, Math.min(10, enchEntry.getValue().getAsInt()));
                    if (ench != null) {
                        if (meta instanceof EnchantmentStorageMeta storageMeta) {
                            storageMeta.addStoredEnchant(ench, level, true);
                        } else {
                            meta.addEnchant(ench, level, true);
                        }
                    }
                }
            }
            stack.setItemMeta(meta);
        }
        return stack;
    }

    void handleMailCommand(Player player, String[] args) {
        if (args.length == 0 || (args.length == 1 && (args[0].equalsIgnoreCase("gui") || args[0].equalsIgnoreCase("menu")))) {
            openMailboxGui(player);
            return;
        }
        boolean claim = (args.length == 1 && args[0].equalsIgnoreCase("claim"));
        boolean list = (args.length == 1 && args[0].equalsIgnoreCase("list"));
        boolean en = Languages.isEnglish(plugin.languages.getPlayerLang(player));

        if (!claim && !list) {
            player.sendMessage(en
                ? "§6§l[Mail] §eUsage: §a/mail (opens visual inbox), §a/mail claim§e, or §a/mail list"
                : "§6§l[Почта] §eИспользование: §a/mail§e (ящик), §a/mail claim§e или §a/mail list");
            return;
        }

        UUID uuid = player.getUniqueId();
        String uuidStr = uuid.toString();

        if (list) {
            plugin.getServer().getScheduler().runTaskAsynchronously(plugin, () -> {
                try {
                    var body = new com.google.gson.JsonObject();
                    body.addProperty("uuid", uuidStr);
                    var resp = plugin.post(plugin.internalBase + "/mail/pending", body.toString(), plugin.requestTimeout);
                    if (resp != null && resp.statusCode() == 200) {
                        var json = com.google.gson.JsonParser.parseString(resp.body()).getAsJsonObject();
                        int count = json.get("count").getAsInt();
                        plugin.getServer().getScheduler().runTask(plugin, () -> {
                            if (!player.isOnline()) return;
                            boolean enNow = Languages.isEnglish(plugin.languages.getPlayerLang(player));
                            if (count > 0) {
                                player.sendMessage(String.format(Locale.ROOT,
                                    enNow ? "§6§l[Mail] §eYou have §b%d§e pending delivery(ies). Type §a/mail claim§e to collect them."
                                          : "§6§l[Почта] §eУ вас §b%d§e ожидающих посылок. Напишите §a/mail claim§e, чтобы забрать.", count));
                            } else {
                                plugin.hud.notice(player, enNow ? "§e[Mail] You have no pending deliveries." : "§e[Почта] У вас нет ожидающих посылок.");
                            }
                        });
                    } else {
                        plugin.getServer().getScheduler().runTask(plugin, () -> {
                            if (player.isOnline()) plugin.hud.notice(player, plugin.languages.tr(player, "§c[Почта] Не удалось проверить посылки. Попробуйте позже.", "§c[Mail] Could not check deliveries. Try again shortly."));
                        });
                    }
                } catch (Exception e) {
                    plugin.getLogger().warning("Mail check failed: " + e.getMessage());
                }
            });
            return;
        }

        plugin.hud.notice(player, en ? "§6§l[Mail] §eChecking for pending deliveries..." : "§6§l[Почта] §eПроверяем входящие посылки...");
        claimMail(player, null);
    }

    /** Claims one parcel, or every pending one when {@code parcelId} is null.
     *
     * Items never travel in this response. The panel queues them as deliveries,
     * which write the item and a receipt into the player's file together, so a
     * lost answer, a disconnect or a full inventory can neither lose nor repeat
     * them. Staff parcels only describe an item; they are built here and handed
     * back, and stay pending until the panel has accepted the built stacks. */
    private void claimMail(Player player, String parcelId) {
        UUID uuid = player.getUniqueId();
        plugin.getServer().getScheduler().runTaskAsynchronously(plugin, () -> {
            var lines = new ArrayList<String[]>();
            int claimed = 0;
            boolean failed = false, items = false;
            try {
                var body = new com.google.gson.JsonObject();
                body.addProperty("uuid", uuid.toString());
                body.addProperty("can_pack", true);
                if (parcelId != null) body.addProperty("parcel_id", parcelId);
                var resp = plugin.post(plugin.internalBase + "/mail/claim", body.toString(), plugin.requestTimeout);
                if (resp == null || resp.statusCode() != 200) {
                    failed = true;
                } else {
                    for (var el : com.google.gson.JsonParser.parseString(resp.body()).getAsJsonArray()) {
                        var parcel = el.getAsJsonObject();
                        String delivery = parcel.get("delivery").getAsString();
                        if (delivery.equals("pack") && !packStaffParcel(uuid, parcel)) {
                            failed = true;
                            continue;
                        }
                        claimed++;
                        items |= !delivery.equals("none");
                        String sender = parcel.get("sender_username").getAsString();
                        long coins = parcel.get("coins").getAsLong();
                        String message = parcel.get("message").getAsString();
                        if (coins > 0) {
                            lines.add(new String[] {
                                "§a§l[Почта] §eПолучено §6" + coins + " монет§e от §b" + sender + "§e!",
                                "§a§l[Mail] §eClaimed §6" + coins + " coins§e from §b" + sender + "§e!"});
                        }
                        if (!message.isBlank()) lines.add(new String[] {"§7«" + message + "»", "§7«" + message + "»"});
                    }
                }
            } catch (Exception e) {
                failed = true;
                plugin.getLogger().warning("Mail claim failed: " + e);
            }
            // Hand the queued items over now instead of on the next timed pass.
            if (items) plugin.deliveries.deliverNow(uuid);

            int count = claimed;
            boolean anyFailed = failed, anyItems = items;
            plugin.getServer().getScheduler().runTask(plugin, () -> {
                if (!player.isOnline()) return;
                for (String[] line : lines) player.sendMessage(plugin.languages.tr(player, line[0], line[1]));
                if (count > 0) {
                    lastKnownPendingMailCount.remove(uuid);
                    player.playSound(player.getLocation(), Sound.ENTITY_PLAYER_LEVELUP, 1.0f, 1.2f);
                    player.sendMessage(plugin.languages.tr(player,
                        "§a§l[Почта] §fПолучено посылок: " + count + ".",
                        "§a§l[Mail] §fClaimed " + count + " parcel(s)."));
                    if (anyItems) player.sendMessage(plugin.languages.tr(player,
                        "§7Если предметов ещё нет, освободите место в инвентаре: они придут сами.",
                        "§7If an item is missing, free some inventory slots and it will arrive on its own."));
                }
                if (anyFailed) {
                    player.sendMessage(plugin.languages.tr(player,
                        "§c[Почта] Не удалось забрать часть посылок. Они сохранены, попробуйте позже.",
                        "§c[Mail] Some parcels could not be claimed. They are safe; try again shortly."));
                } else if (count == 0) {
                    plugin.hud.notice(player, plugin.languages.tr(player, "§e[Почта] У вас нет ожидающих посылок.", "§e[Mail] You have no pending deliveries."));
                }
            });
        });
    }

    /** Builds a staff parcel's items on the server thread and gives them to the
     * panel to queue. Returns false when the parcel is still unclaimed. */
    private boolean packStaffParcel(UUID uuid, com.google.gson.JsonObject parcel) throws Exception {
        var item = parcel.getAsJsonObject("item");
        var specs = item.has("items") && item.get("items").isJsonArray() && !item.getAsJsonArray("items").isEmpty()
            ? item.getAsJsonArray("items") : new com.google.gson.JsonArray();
        if (specs.isEmpty()) specs.add(item);
        var stacks = plugin.getServer().getScheduler().callSyncMethod(plugin, () -> {
            var built = new com.google.gson.JsonArray();
            for (var el : specs) {
                var spec = el.getAsJsonObject();
                ItemStack stack = buildStaffMailItem(spec);
                var out = new com.google.gson.JsonObject();
                out.addProperty("item_bytes", java.util.Base64.getEncoder().encodeToString(stack.serializeAsBytes()));
                out.addProperty("quantity", spec.has("amount") ? spec.get("amount").getAsInt() : parcel.get("quantity").getAsInt());
                out.addProperty("max_stack", Math.clamp(stack.getMaxStackSize(), 1, 99));
                built.add(out);
            }
            return built;
        }).get();
        var body = new com.google.gson.JsonObject();
        body.addProperty("uuid", uuid.toString());
        body.addProperty("parcel_id", parcel.get("id").getAsString());
        body.add("stacks", stacks);
        var resp = plugin.post(plugin.internalBase + "/mail/pack", body.toString(), plugin.requestTimeout);
        if (resp != null && resp.statusCode() == 200) return true;
        plugin.getLogger().warning("Staff parcel " + parcel.get("id").getAsString() + " was not packed: "
            + (resp == null ? "no answer" : "HTTP " + resp.statusCode()));
        return false;
    }
}
