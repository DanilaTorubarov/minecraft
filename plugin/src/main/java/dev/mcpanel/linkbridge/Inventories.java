package dev.mcpanel.linkbridge;

import java.util.TreeMap;
import java.net.http.HttpResponse;
import java.nio.file.Files;
import java.nio.file.Path;
import java.io.IOException;
import java.util.ArrayList;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Locale;
import java.util.Map;
import java.util.UUID;
import net.kyori.adventure.text.Component;
import org.bukkit.Material;
import org.bukkit.NamespacedKey;
import org.bukkit.block.ShulkerBox;
import org.bukkit.enchantments.Enchantment;
import org.bukkit.entity.Player;
import org.bukkit.inventory.Inventory;
import org.bukkit.inventory.InventoryHolder;
import org.bukkit.inventory.ItemStack;
import org.bukkit.inventory.PlayerInventory;
import org.bukkit.inventory.meta.BlockStateMeta;
import org.bukkit.inventory.meta.BundleMeta;
import org.bukkit.inventory.meta.Damageable;
import org.bukkit.inventory.meta.EnchantmentStorageMeta;
import org.bukkit.inventory.meta.ItemMeta;

/** Inventory snapshots, /inspect and deletions asked for on the website. */
final class Inventories {

    private final LinkBridgePlugin plugin;

    private final java.util.concurrent.atomic.AtomicBoolean inventoryFlushRunning = new java.util.concurrent.atomic.AtomicBoolean();

    Inventories(LinkBridgePlugin plugin) {
        this.plugin = plugin;
    }


    /**
     * Samples the live inventories of authenticated players on the server
     * thread (Bukkit inventories may only be read there) and queues anything
     * new for the asynchronous sender.
     *
     * <p>A snapshot is current state, not a delta: the panel keeps only the
     * newest one. A changed inventory is queued at once, and the same snapshot
     * is re-sent once a while even without changes, so the panel's "last seen"
     * stays honest and a lost send repairs itself.
     */
    void snapshotInventories() {
        long now = System.currentTimeMillis();
        for (Player player : plugin.getServer().getOnlinePlayers()) {
            if (!plugin.isAuthenticated(player) || plugin.staffMode.isStaffCharacter(player)) {
                continue;
            }
            UUID uuid = player.getUniqueId();
            try {
                String snapshot = inventorySnapshot(player);
                Long acceptedAt = plugin.inventoryAcceptedAt.get(uuid);
                boolean changed = !snapshot.equals(plugin.inventoryAccepted.get(uuid));
                boolean stale = acceptedAt == null || now - acceptedAt >= plugin.inventoryReportSeconds * 1000L;
                if (changed || stale) {
                    plugin.inventoryPending.put(uuid, snapshot);
                }
                plugin.itemArt.queueIconKeys(player.getInventory());
                for (ItemStack ecItem : player.getEnderChest().getContents()) {
                    plugin.itemArt.queueIconKey(ecItem);
                }
            } catch (Exception error) {
                plugin.getLogger().warning("Could not read an inventory snapshot: " + error.getClass().getSimpleName());
            }
        }
    }

    /** Reads the 41-slot player layout + 27-slot ender chest. */
    String inventorySnapshot(Player player) {
        PlayerInventory inventory = player.getInventory();
        StringBuilder body = new StringBuilder("{\"uuid\":\"").append(player.getUniqueId())
            .append("\",\"username\":\"").append(LinkBridgePlugin.jsonEscape(player.getName()))
            .append("\",\"slots\":[");
        int index = 0;
        for (ItemStack item : inventory.getStorageContents()) {
            if (index++ > 0) body.append(',');
            body.append(slotJson(item));
        }
        for (ItemStack item : inventory.getArmorContents()) {
            if (index++ > 0) body.append(',');
            body.append(slotJson(item));
        }
        if (index++ > 0) body.append(',');
        body.append(slotJson(inventory.getItemInOffHand()));
        body.append("],\"ender_chest\":[");
        ItemStack[] ec = player.getEnderChest().getContents();
        for (int i = 0; i < 27; i++) {
            if (i > 0) body.append(',');
            body.append(slotJson(i < ec.length ? ec[i] : null));
        }
        body.append("]}");
        return body.toString();
    }

    private Path playerDataFile(UUID uuid) {
        return plugin.getServer().getLevelDirectory().resolve("players/data").resolve(uuid + ".dat");
    }

    void inspectCommand(Player viewer, String[] args) {
        if (!viewer.hasPermission("linkbridge.inspect")) {
            viewer.sendMessage(plugin.languages.tr(viewer,
                "§c[Инспекция] У вас нет прав для просмотра чужого инвентаря.",
                "§c[Inspect] You do not have permission to inspect players."));
            return;
        }
        if (args.length < 1 || args.length > 2) {
            viewer.sendMessage(plugin.languages.tr(viewer,
                "§e[Инспекция] Использование: §f/inspect <игрок> [inv|ec]",
                "§e[Inspect] Usage: §f/inspect <player> [inv|ec]"));
            return;
        }
        String targetArg = args[0].trim();
        if (targetArg.isEmpty() || targetArg.length() > 64) {
            viewer.sendMessage(plugin.languages.tr(viewer,
                "§c[Инспекция] Укажите корректный ник или UUID игрока.",
                "§c[Inspect] Specify a valid player name or UUID."));
            return;
        }
        String mode = "inv";
        if (args.length == 2) {
            String rawMode = args[1].trim().toLowerCase(Locale.ROOT);
            if (rawMode.equals("ec") || rawMode.equals("ender") || rawMode.equals("enderchest")) {
                mode = "ec";
            } else if (rawMode.equals("inv") || rawMode.equals("inventory")) {
                mode = "inv";
            } else {
                viewer.sendMessage(plugin.languages.tr(viewer,
                    "§e[Инспекция] Использование: §f/inspect <игрок> [inv|ec]",
                    "§e[Inspect] Usage: §f/inspect <player> [inv|ec]"));
                return;
            }
        }

        Player online = plugin.getServer().getPlayerExact(targetArg);
        if (online == null) {
            String bare = targetArg.startsWith(".") ? targetArg.substring(1) : targetArg;
            for (Player p : plugin.getServer().getOnlinePlayers()) {
                String pName = p.getName();
                if (pName.equalsIgnoreCase(targetArg) || (pName.startsWith(".") && pName.substring(1).equalsIgnoreCase(bare))) {
                    online = p;
                    break;
                }
            }
        }
        if (online != null && online.isOnline()) {
            openInspectByUuid(viewer, online.getUniqueId(), online.getName(), mode);
            return;
        }

        String finalMode = mode;
        viewer.sendMessage(plugin.languages.tr(viewer,
            "§7[Инспекция] Ищем сохранённые данные игрока " + targetArg + "...",
            "§7[Inspect] Looking up saved data for " + targetArg + "..."));
        plugin.getServer().getScheduler().runTaskAsynchronously(plugin, () -> {
            UUID foundUuid = null;
            String foundName = targetArg;
            try {
                foundUuid = UUID.fromString(targetArg);
            } catch (IllegalArgumentException ignored) {
                var cached = plugin.getServer().getOfflinePlayerIfCached(targetArg);
                if (cached == null && !targetArg.startsWith(".")) {
                    cached = plugin.getServer().getOfflinePlayerIfCached("." + targetArg);
                }
                if (cached == null) {
                    cached = plugin.getServer().getOfflinePlayer(targetArg);
                }
                if (cached != null) {
                    foundUuid = cached.getUniqueId();
                    if (cached.getName() != null && !cached.getName().isBlank()) {
                        foundName = cached.getName();
                    }
                }
            }
            if (foundUuid == null || !Files.exists(playerDataFile(foundUuid))) {
                plugin.getServer().getScheduler().runTask(plugin, () -> {
                    if (viewer.isOnline()) {
                        viewer.sendMessage(plugin.languages.tr(viewer,
                            "§c[Инспекция] Сохранённые данные игрока «" + targetArg + "» не найдены.",
                            "§c[Inspect] No saved player data found for \"" + targetArg + "\"."));
                    }
                });
                return;
            }
            UUID resolvedUuid = foundUuid;
            String resolvedName = foundName;
            plugin.getServer().getScheduler().runTask(plugin, () -> {
                if (viewer.isOnline()) {
                    openInspectByUuid(viewer, resolvedUuid, resolvedName, finalMode);
                }
            });
        });
    }

    void openInspectByUuid(Player viewer, UUID targetUuid, String targetName, String mode) {
        if (!viewer.isOnline()) return;
        Player online = plugin.getServer().getPlayer(targetUuid);
        boolean en = Languages.isEnglish(plugin.languages.getPlayerLang(viewer));
        if (online != null && online.isOnline()) {
            String displayTarget = online.getName();
            String title = en
                ? ("ec".equals(mode) ? "Ender Chest: " + displayTarget : "Inventory: " + displayTarget)
                : ("ec".equals(mode) ? "Эндер-сундук: " + displayTarget : "Инвентарь: " + displayTarget);
            InspectGuiHolder holder = new InspectGuiHolder(targetUuid, displayTarget, mode, false);
            Inventory gui = plugin.getServer().createInventory(holder, "ec".equals(mode) ? 36 : 54, Component.text(title));
            holder.setInventory(gui);
            populateInspectGuiFromOnline(viewer, gui, online, mode);
            viewer.openInventory(gui);
            return;
        }

        plugin.getServer().getScheduler().runTaskAsynchronously(plugin, () -> {
            Path file = playerDataFile(targetUuid);
            if (!Files.exists(file)) {
                plugin.getServer().getScheduler().runTask(plugin, () -> {
                    if (viewer.isOnline()) {
                        viewer.sendMessage(plugin.languages.tr(viewer,
                            "§c[Инспекция] Файл данных игрока не найден на диске.",
                            "§c[Inspect] Player data file not found on disk."));
                    }
                });
                return;
            }
            try {
                InventoryNbt nbt = InventoryNbt.read(Files.readAllBytes(file));
                Map<Integer, Map<String, InventoryNbt.Tag>> rawMap = "ec".equals(mode) ? nbt.enderSlots() : nbt.slots();
                List<Map.Entry<Integer, byte[]>> serialized = new ArrayList<>();
                for (Map.Entry<Integer, Map<String, InventoryNbt.Tag>> entry : rawMap.entrySet()) {
                    try {
                        serialized.add(Map.entry(entry.getKey(), nbt.itemBytes(entry.getValue())));
                    } catch (Exception ignored) {}
                }
                plugin.getServer().getScheduler().runTask(plugin, () -> {
                    if (!viewer.isOnline()) return;
                    boolean enNow = Languages.isEnglish(plugin.languages.getPlayerLang(viewer));
                    String title = enNow
                        ? ("ec".equals(mode) ? "Ender Chest (Offline): " + targetName : "Inventory (Offline): " + targetName)
                        : ("ec".equals(mode) ? "Эндер-сундук (Офлайн): " + targetName : "Инвентарь (Офлайн): " + targetName);
                    InspectGuiHolder holder = new InspectGuiHolder(targetUuid, targetName, mode, true);
                    Inventory gui = plugin.getServer().createInventory(holder, "ec".equals(mode) ? 36 : 54, Component.text(title));
                    holder.setInventory(gui);
                    ItemStack[] decoded = new ItemStack["ec".equals(mode) ? 27 : 41];
                    for (Map.Entry<Integer, byte[]> e : serialized) {
                        int idx = e.getKey();
                        if (idx >= 0 && idx < decoded.length) {
                            try {
                                decoded[idx] = ItemStack.deserializeBytes(e.getValue());
                            } catch (Exception ignored) {}
                        }
                    }
                    populateInspectGuiArrays(viewer, gui, decoded, targetName, mode, true);
                    viewer.openInventory(gui);
                });
            } catch (Exception err) {
                plugin.getServer().getScheduler().runTask(plugin, () -> {
                    if (viewer.isOnline()) {
                        viewer.sendMessage(plugin.languages.tr(viewer,
                            "§c[Инспекция] Не удалось прочитать сохранённый инвентарь игрока.",
                            "§c[Inspect] Failed to read saved player inventory."));
                    }
                });
            }
        });
    }

    void refreshInspectGuis() {
        for (Player viewer : plugin.getServer().getOnlinePlayers()) {
            InventoryHolder topHolder = viewer.getOpenInventory().getTopInventory().getHolder();
            if (!(topHolder instanceof InspectGuiHolder holder)) continue;
            Player target = plugin.getServer().getPlayer(holder.targetUuid);
            if (target != null && target.isOnline()) {
                holder.offline = false;
                populateInspectGuiFromOnline(viewer, holder.getInventory(), target, holder.mode);
            } else if (!holder.offline) {
                holder.offline = true;
                ItemStack info = buildInspectInfoItem(viewer, holder.targetName, holder.mode, true);
                holder.getInventory().setItem("ec".equals(holder.mode) ? 27 : 45, info);
            }
        }
    }

    private void populateInspectGuiFromOnline(Player viewer, Inventory gui, Player target, String mode) {
        if ("ec".equals(mode)) {
            ItemStack[] ec = target.getEnderChest().getContents();
            ItemStack[] arr = new ItemStack[27];
            for (int i = 0; i < 27 && i < ec.length; i++) {
                if (ec[i] != null && !ec[i].getType().isAir()) arr[i] = ec[i].clone();
            }
            populateInspectGuiArrays(viewer, gui, arr, target.getName(), "ec", false);
        } else {
            PlayerInventory pinv = target.getInventory();
            ItemStack[] arr = new ItemStack[41];
            ItemStack[] storage = pinv.getStorageContents();
            for (int i = 0; i < 36 && i < storage.length; i++) {
                if (storage[i] != null && !storage[i].getType().isAir()) arr[i] = storage[i].clone();
            }
            ItemStack[] armor = pinv.getArmorContents();
            for (int i = 0; i < 4 && i < armor.length; i++) {
                if (armor[i] != null && !armor[i].getType().isAir()) arr[36 + i] = armor[i].clone();
            }
            ItemStack offhand = pinv.getItemInOffHand();
            if (!offhand.getType().isAir()) arr[40] = offhand.clone();
            populateInspectGuiArrays(viewer, gui, arr, target.getName(), "inv", false);
        }
    }

    private void populateInspectGuiArrays(Player viewer, Inventory gui, ItemStack[] data, String targetName, String mode, boolean offline) {
        boolean en = Languages.isEnglish(plugin.languages.getPlayerLang(viewer));
        ItemStack filler = new ItemStack(Material.GRAY_STAINED_GLASS_PANE);
        ItemMeta fm = filler.getItemMeta();
        if (fm != null) {
            fm.displayName(Component.text(" "));
            filler.setItemMeta(fm);
        }

        if ("ec".equals(mode)) {
            for (int i = 0; i < 27; i++) {
                ItemStack it = i < data.length ? data[i] : null;
                gui.setItem(i, (it != null && !it.getType().isAir()) ? it.clone() : null);
            }
            for (int i = 27; i < 36; i++) {
                gui.setItem(i, filler.clone());
            }
            gui.setItem(27, buildInspectInfoItem(viewer, targetName, "ec", offline));
            ItemStack toInv = new ItemStack(Material.CHEST);
            ItemMeta im = toInv.getItemMeta();
            if (im != null) {
                im.displayName(Component.text(en ? "§b§lSwitch to Inventory" : "§b§lОткрыть инвентарь"));
                im.lore(List.of(Component.text(en ? "§7Click to view main inventory, armor & hotbar" : "§7Нажмите, чтобы посмотреть инвентарь и броню")));
                toInv.setItemMeta(im);
            }
            gui.setItem(31, toInv);
        } else {
            // Slots 0-26: main storage (Bukkit slots 9-35)
            for (int i = 0; i < 27; i++) {
                int src = i + 9;
                ItemStack it = src < data.length ? data[src] : null;
                gui.setItem(i, (it != null && !it.getType().isAir()) ? it.clone() : null);
            }
            // Slots 27-35: hotbar (Bukkit slots 0-8)
            for (int i = 0; i < 9; i++) {
                ItemStack it = i < data.length ? data[i] : null;
                gui.setItem(27 + i, (it != null && !it.getType().isAir()) ? it.clone() : null);
            }
            // Slots 36-39: helmet, chestplate, leggings, boots (Bukkit 39, 38, 37, 36)
            gui.setItem(36, (data.length > 39 && data[39] != null && !data[39].getType().isAir()) ? data[39].clone() : null);
            gui.setItem(37, (data.length > 38 && data[38] != null && !data[38].getType().isAir()) ? data[38].clone() : null);
            gui.setItem(38, (data.length > 37 && data[37] != null && !data[37].getType().isAir()) ? data[37].clone() : null);
            gui.setItem(39, (data.length > 36 && data[36] != null && !data[36].getType().isAir()) ? data[36].clone() : null);
            // Slot 40: offhand (Bukkit 40)
            gui.setItem(40, (data.length > 40 && data[40] != null && !data[40].getType().isAir()) ? data[40].clone() : null);
            for (int i = 41; i < 54; i++) {
                gui.setItem(i, filler.clone());
            }
            gui.setItem(45, buildInspectInfoItem(viewer, targetName, "inv", offline));
            ItemStack toEc = new ItemStack(Material.ENDER_CHEST);
            ItemMeta ecm = toEc.getItemMeta();
            if (ecm != null) {
                ecm.displayName(Component.text(en ? "§d§lSwitch to Ender Chest" : "§d§lОткрыть эндер-сундук"));
                ecm.lore(List.of(Component.text(en ? "§7Click to view player's ender chest" : "§7Нажмите, чтобы посмотреть эндер-сундук игрока")));
                toEc.setItemMeta(ecm);
            }
            gui.setItem(49, toEc);
        }
    }

    private ItemStack buildInspectInfoItem(Player viewer, String targetName, String mode, boolean offline) {
        boolean en = Languages.isEnglish(plugin.languages.getPlayerLang(viewer));
        ItemStack info = new ItemStack(Material.PAPER);
        ItemMeta pm = info.getItemMeta();
        if (pm != null) {
            pm.displayName(Component.text(en ? "§e§lRead-Only Inspection" : "§e§lПросмотр (только чтение)"));
            pm.lore(en ? List.of(
                Component.text("§7Player: §f" + targetName),
                Component.text("§7Mode: §b" + ("ec".equals(mode) ? "Ender Chest" : "Inventory")),
                Component.text("§7Status: " + (offline ? "§cOffline (saved playerdata)" : "§aOnline (live)")),
                Component.text("§8Items cannot be taken or modified.")
            ) : List.of(
                Component.text("§7Игрок: §f" + targetName),
                Component.text("§7Раздел: §b" + ("ec".equals(mode) ? "Эндер-сундук" : "Инвентарь")),
                Component.text("§7Статус: " + (offline ? "§cОфлайн (сохранённые данные)" : "§aОнлайн (в реальном времени)")),
                Component.text("§8Предметы нельзя забрать или изменить.")
            ));
            info.setItemMeta(pm);
        }
        return info;
    }

    String slotJson(ItemStack item) {
        return slotJson(item, 0, null);
    }

    @SuppressWarnings("UnstableApiUsage")
    private String slotJson(ItemStack item, int depth, Integer containerSlot) {
        if (item == null || item.getType() == Material.AIR) {
            return "null";
        }
        StringBuilder slot = new StringBuilder("{");
        if (containerSlot != null) {
            slot.append("\"slot\":").append(containerSlot).append(',');
        }
        if (depth == 0) {
            String fingerprint;
            try { fingerprint = InventoryNbt.fingerprint(item.serializeAsBytes()); }
            catch (Exception error) { throw new IllegalStateException("Cannot fingerprint inventory item", error); }
            slot.append("\"fingerprint\":\"").append(fingerprint).append("\",");
        } else {
            slot.append("\"fingerprint\":null,");
        }
        String itemKey = item.getType().key().asString();
        slot.append("\"key\":\"").append(LinkBridgePlugin.jsonEscape(itemKey))
            .append("\",\"amount\":").append(item.getAmount());
        ItemMeta meta = item.getItemMeta();
        if (meta instanceof Damageable damageable && item.getType().getMaxDurability() > 0) {
            int max = damageable.hasMaxDamage() ? damageable.getMaxDamage() : item.getType().getMaxDurability();
            int damage = Math.min(Math.max(0, damageable.getDamage()), max);
            slot.append(",\"damage\":").append(damage)
                .append(",\"max_damage\":").append(max);
        } else {
            slot.append(",\"damage\":null,\"max_damage\":null");
        }
        String display = null;
        try {
            var displayComponent = meta != null && meta.hasDisplayName()
                ? meta.displayName()
                : null;
            if (displayComponent != null) {
                display = net.kyori.adventure.text.serializer.plain.PlainTextComponentSerializer.plainText().serialize(displayComponent);
            }
        } catch (Exception error) {
            display = null;
        }
        if (display != null) {
            display = display.trim();
            if (display.isEmpty()) {
                display = null;
            } else if (display.length() > 128) {
                display = display.substring(0, 128);
            }
        }
        slot.append(",\"display_name\":").append(display == null ? "null" : "\"" + LinkBridgePlugin.jsonEscape(display) + "\"");
        int verifiedFuelTier = plugin.customItems.getFuelCrystalTier(item);
        slot.append(",\"fuel_tier\":").append(verifiedFuelTier);

        Map<String, Integer> enchants = new LinkedHashMap<>();
        for (Map.Entry<Enchantment, Integer> entry : item.getEnchantments().entrySet()) {
            NamespacedKey key = entry.getKey().getKey();
            if (key != null && entry.getValue() != null && entry.getValue() > 0) {
                enchants.put(key.asString(), entry.getValue());
            }
        }
        if (meta instanceof EnchantmentStorageMeta storageMeta) {
            for (Map.Entry<Enchantment, Integer> entry : storageMeta.getStoredEnchants().entrySet()) {
                NamespacedKey key = entry.getKey().getKey();
                if (key != null && entry.getValue() != null && entry.getValue() > 0) {
                    enchants.putIfAbsent(key.asString(), entry.getValue());
                }
            }
        }
        slot.append(",\"enchantments\":{");
        int enchantIndex = 0;
        for (Map.Entry<String, Integer> entry : enchants.entrySet()) {
            if (enchantIndex++ > 0) slot.append(',');
            slot.append('"').append(LinkBridgePlugin.jsonEscape(entry.getKey())).append("\":").append(entry.getValue());
        }
        slot.append('}');

        if (depth < 2) {
            if (meta instanceof BlockStateMeta blockStateMeta && itemKey.endsWith("shulker_box")) {
                slot.append(",\"contents\":[");
                try {
                    if (blockStateMeta.hasBlockState() && blockStateMeta.getBlockState() instanceof ShulkerBox shulker) {
                        ItemStack[] boxContents = shulker.getInventory().getContents();
                        int written = 0;
                        int limit = Math.min(27, boxContents.length);
                        for (int i = 0; i < limit; i++) {
                            ItemStack child = boxContents[i];
                            if (child == null || child.getType() == Material.AIR) {
                                continue;
                            }
                            if (written++ > 0) slot.append(',');
                            slot.append(slotJson(child, depth + 1, i));
                        }
                    }
                } catch (Exception ignored) {}
                slot.append(']');
            } else if (meta instanceof BundleMeta bundleMeta) {
                slot.append(",\"contents\":[");
                try {
                    int written = 0;
                    for (ItemStack child : bundleMeta.getItems()) {
                        if (child == null || child.getType() == Material.AIR) {
                            continue;
                        }
                        if (written >= 64) {
                            break;
                        }
                        if (written++ > 0) slot.append(',');
                        slot.append(slotJson(child, depth + 1, null));
                    }
                } catch (Exception ignored) {}
                slot.append(']');
            }
        }

        slot.append('}');
        return slot.toString();
    }

    /**
     * Sends queued item textures and inventory snapshots. Runs off-thread and
     * never overlaps itself, because the scheduler re-arms it after it
     * returns. One pass handles a bounded number of each, so a busy server or
     * a slow panel keeps the pass short instead of starving the main loop.
     */
    void flushInventories() {
        if (!inventoryFlushRunning.compareAndSet(false, true)) return;
        try {
            syncInventoryDeletions();
            plugin.deliveries.syncMarketplace();
            plugin.privateBlocks.loadAllPlacedPrivateBlocks();
            sendInventories();
        } finally { inventoryFlushRunning.set(false); }
    }

    /** HTTP stays off-thread; live and offline changes run on the server thread,
     * so login/logout and disk changes cannot overlap one another. */
    private void syncInventoryDeletions() {
        try {
            var response = plugin.post(plugin.inventoryDeletesUrl, "{}", plugin.requestTimeout);
            if(response == null || response.statusCode() != 200 || response.body().length() > 65536) return;
            for(var element : com.google.gson.JsonParser.parseString(response.body()).getAsJsonArray()) {
                try {
                var task = element.getAsJsonObject();
                var result = plugin.getServer().getScheduler().callSyncMethod(plugin, () -> applyInventoryDeletion(task)).get();
                if(result != null) {
                    boolean refresh = task.get("request_id").isJsonNull();
                    var accepted = plugin.post(refresh ? plugin.inventoryUrl : plugin.inventoryDeletesUrl + "/report", result, plugin.requestTimeout);
                    if(accepted == null || accepted.statusCode() != 200) break;
                }
                } catch(Exception error) {
                    // One unsupported player file must not block the rest of the batch.
                    Throwable cause = (error instanceof java.util.concurrent.ExecutionException && error.getCause() != null)
                        ? error.getCause() : error;
                    plugin.getLogger().warning("Could not process an inventory task: " + cause.getClass().getSimpleName()
                        + (cause.getMessage() != null ? " (" + cause.getMessage() + ")" : ""));
                }
            }
        } catch(Exception error) {
            plugin.getLogger().warning("Inventory deletion synchronization unavailable: " + error.getClass().getSimpleName());
        }
    }

    private String applyInventoryDeletion(com.google.gson.JsonObject task) throws Exception {
        UUID uuid = UUID.fromString(task.get("uuid").getAsString());
        boolean refresh = task.get("request_id").isJsonNull();
        String id = refresh ? "" : task.get("request_id").getAsString();
        int index = refresh ? -1 : task.get("slot").getAsInt();
        String expected = refresh ? "" : task.get("fingerprint").getAsString();
        int qty = refresh || !task.has("quantity") || task.get("quantity").isJsonNull()
            ? 1 : Math.max(1, task.get("quantity").getAsInt());
        if(!refresh && (index < 0 || index > 40 || !id.matches("[0-9a-f]{64}"))) throw new IOException("Invalid deletion task");
        Player player = plugin.getServer().getPlayer(uuid);
        boolean deleted;
        String itemBytesB64 = null;
        String snapshot;
        if(player != null) {
            if(!player.isOnline() || !plugin.isAuthenticated(player)) return null;
            var key = new NamespacedKey(plugin,"inventory_delete");
            var data = player.getPersistentDataContainer();
            String receipt = data.get(key,org.bukkit.persistence.PersistentDataType.STRING);
            boolean replayDeleted = receipt != null && ((id + ":deleted").equals(receipt) || receipt.startsWith(id + ":deleted:"));
            boolean replayConflict = (id + ":conflict").equals(receipt);
            boolean replay = replayDeleted || replayConflict;
            deleted = !refresh && replayDeleted;
            if (replayDeleted && receipt.startsWith(id + ":deleted:")) {
                itemBytesB64 = receipt.substring((id + ":deleted:").length());
            }
            if(!refresh && !replay) {
                ItemStack current = player.getInventory().getItem(index);
                deleted = current != null && !current.isEmpty()
                    && current.getAmount() >= qty
                    && expected.equals(InventoryNbt.fingerprint(current.serializeAsBytes()));
                if(deleted) {
                    ItemStack sentStack = current.clone();
                    sentStack.setAmount(qty);
                    String encoded = java.util.Base64.getEncoder().encodeToString(sentStack.serializeAsBytes());
                    if (encoded.length() > 60_000) {
                        deleted = false;
                    } else {
                        itemBytesB64 = encoded;
                        if (current.getAmount() > qty) {
                            current.setAmount(current.getAmount() - qty);
                        } else {
                            player.getInventory().setItem(index, null);
                        }
                    }
                }
                String newReceipt = deleted
                    ? (itemBytesB64 != null ? id + ":deleted:" + itemBytesB64 : id + ":deleted")
                    : (id + ":conflict");
                data.set(key, org.bukkit.persistence.PersistentDataType.STRING, newReceipt);
            }
            // Item and receipt are saved together. A retry after a lost response
            // sees the receipt and never removes a replacement stack.
            if(!refresh) {
                player.saveData();
                // saveData logs some disk failures instead of throwing them.
                // Verify the receipt on disk before telling the panel it saved.
                Path saved = plugin.getServer().getLevelDirectory()
                    .resolve("players/data").resolve(uuid + ".dat");
                String savedReceipt = InventoryNbt.read(Files.readAllBytes(saved)).receipt();
                boolean savedMatches = deleted
                    ? ((id + ":deleted").equals(savedReceipt) || (savedReceipt != null && savedReceipt.startsWith(id + ":deleted:")))
                    : (id + ":conflict").equals(savedReceipt);
                if(!savedMatches) throw new IOException("Inventory was not saved");
            }
            snapshot = inventorySnapshot(player);
        } else {
            Path file = plugin.getServer().getLevelDirectory()
                .resolve("players/data").resolve(uuid + ".dat");
            if(!Files.isRegularFile(file)) return null;
            var nbt = InventoryNbt.read(Files.readAllBytes(file));
            // Decode the complete snapshot before writing, so unknown item
            // formats fail closed without changing the player file.
            var items = new java.util.TreeMap<Integer,ItemStack>();
            for(var entry:nbt.slots().entrySet()) {
                items.put(entry.getKey(),ItemStack.deserializeBytes(nbt.itemBytes(entry.getValue())));
            }
            String receipt = nbt.receipt();
            boolean replayDeleted = receipt != null && ((id + ":deleted").equals(receipt) || receipt.startsWith(id + ":deleted:"));
            boolean replayConflict = (id + ":conflict").equals(receipt);
            boolean replay = replayDeleted || replayConflict;
            deleted = !refresh && replayDeleted;
            if (replayDeleted && receipt.startsWith(id + ":deleted:")) {
                itemBytesB64 = receipt.substring((id + ":deleted:").length());
            }
            if(!refresh && !replay) {
                ItemStack it = items.get(index);
                if (it != null && it.getAmount() >= qty && expected.equals(InventoryNbt.fingerprint(it.serializeAsBytes()))) {
                    ItemStack sentStack = it.clone();
                    sentStack.setAmount(qty);
                    String encoded = java.util.Base64.getEncoder().encodeToString(sentStack.serializeAsBytes());
                    if (encoded.length() > 60_000) {
                        deleted = false;
                        nbt.receipt(id + ":conflict");
                    } else {
                        itemBytesB64 = encoded;
                        if (it.getAmount() > qty) {
                            it.setAmount(it.getAmount() - qty);
                            nbt.replaceMarketItem(index, InventoryNbt.read(it.serializeAsBytes()).root);
                            nbt.receipt(id + ":deleted:" + encoded);
                            deleted = true;
                        } else {
                            deleted = nbt.delete(index, expected, id);
                            if (deleted) {
                                items.remove(index);
                                nbt.receipt(id + ":deleted:" + encoded);
                            }
                        }
                    }
                } else {
                    deleted = false;
                    nbt.receipt(id + ":conflict");
                }
            }
            if(!refresh && !replay) nbt.save(file);
            String[] slots = new String[41];
            java.util.Arrays.fill(slots,"null");
            for(var entry:items.entrySet()) slots[entry.getKey()] = slotJson(entry.getValue());
            snapshot = "{\"slots\":[" + String.join(",",slots) + "]}";
        }
        // Discard an older queued sample before acknowledging this operation.
        // The sender and deletion synchronizer share one serial HTTP pass.
        plugin.inventoryPending.remove(uuid);
        plugin.inventoryAccepted.remove(uuid);
        plugin.inventoryAcceptedAt.remove(uuid);
        var result = com.google.gson.JsonParser.parseString(snapshot).getAsJsonObject();
        result.addProperty("uuid",uuid.toString()); result.addProperty("request_id",id);
        result.addProperty("username",task.get("username").getAsString());
        result.addProperty("status",deleted ? "deleted" : "conflict");
        if (deleted && itemBytesB64 != null && !itemBytesB64.isEmpty()) {
            result.addProperty("item_bytes", itemBytesB64);
        }
        return result.toString();
    }

    private void sendInventories() {
        if (!plugin.inventoryUrl.isBlank()) {
            plugin.itemArt.drainQueuedIcons(plugin.requestTimeout);
            Map<UUID, String> pending = new LinkedHashMap<>();
            for (Map.Entry<UUID, String> entry : plugin.inventoryPending.entrySet()) {
                pending.put(entry.getKey(), entry.getValue());
                if (pending.size() >= 25) {
                    break;
                }
            }
            for (Map.Entry<UUID, String> entry : pending.entrySet()) {
                HttpResponse<String> response = plugin.post(plugin.inventoryUrl, entry.getValue(), plugin.requestTimeout);
                if (response != null && response.statusCode() == 200) {
                    plugin.inventoryPending.remove(entry.getKey(), entry.getValue());
                    plugin.inventoryAccepted.put(entry.getKey(), entry.getValue());
                    plugin.inventoryAcceptedAt.put(entry.getKey(), System.currentTimeMillis());
                } else if (response == null) {
                    // The panel is unreachable; keep everything for the next pass.
                    break;
                }
            }
        }
    }
}
