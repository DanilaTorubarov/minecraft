package dev.mcpanel.linkbridge;

import java.io.InputStream;
import java.net.http.HttpResponse;
import java.io.IOException;
import java.time.Duration;
import java.util.ArrayList;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Locale;
import java.util.Map;
import java.util.Set;
import java.util.concurrent.ConcurrentHashMap;
import org.bukkit.Material;
import org.bukkit.block.ShulkerBox;
import org.bukkit.inventory.ItemStack;
import org.bukkit.inventory.PlayerInventory;
import org.bukkit.inventory.meta.BlockStateMeta;
import org.bukkit.inventory.meta.BundleMeta;
import org.bukkit.inventory.meta.ItemMeta;

/** Item icons sent to the website. */
final class ItemArt {

    private final LinkBridgePlugin plugin;

    /** Item keys whose texture the panel has (or will never have) accepted. */
    private final Set<String> iconsAccepted = ConcurrentHashMap.newKeySet();
    /** Item keys queued for a texture upload; failures re-queue on the next sample. */
    private final Set<String> iconsQueued = ConcurrentHashMap.newKeySet();
    private final Object iconUploadLock = new Object();

    ItemArt(LinkBridgePlugin plugin) {
        this.plugin = plugin;
    }


    /** Every item key whose texture the panel has not accepted yet. */
    void queueIconKeys(PlayerInventory inventory) {
        for (ItemStack item : inventory.getStorageContents()) {
            queueIconKey(item);
        }
        for (ItemStack item : inventory.getArmorContents()) {
            queueIconKey(item);
        }
        queueIconKey(inventory.getItemInOffHand());
    }

    void queueIconKey(ItemStack item) {
        queueIconKey(item, 0);
    }

    @SuppressWarnings("UnstableApiUsage")
    private void queueIconKey(ItemStack item, int depth) {
        if (item == null || item.getType() == Material.AIR) {
            return;
        }
        String key = item.getType().key().asString();
        if (!iconsAccepted.contains(key)) {
            iconsQueued.add(key);
        }
        if (depth >= 2) {
            return;
        }
        ItemMeta meta = item.getItemMeta();
        if (meta instanceof BlockStateMeta blockStateMeta && key.endsWith("shulker_box")) {
            try {
                if (blockStateMeta.hasBlockState() && blockStateMeta.getBlockState() instanceof ShulkerBox shulker) {
                    for (ItemStack child : shulker.getInventory().getContents()) {
                        queueIconKey(child, depth + 1);
                    }
                }
            } catch (Exception ignored) {}
        } else if (meta instanceof BundleMeta bundleMeta) {
            try {
                for (ItemStack child : bundleMeta.getItems()) {
                    queueIconKey(child, depth + 1);
                }
            } catch (Exception ignored) {}
        }
    }

    /**
     * Queues all pre-rendered item/block icons bundled inside the plugin jar
     * and uploads them in batches so offline inventories, marketplace listings,
     * and shulkers never miss textures after a cache refresh.
     */
    void seedBundledIcons() {
        if (plugin.iconsUrl.isBlank() || plugin.pluginShuttingDown) {
            return;
        }
        java.io.File pluginFile = plugin.jarFile();
        if (pluginFile == null || !pluginFile.isFile()) {
            return;
        }
        String prefix = "assets/minecraft/rendered/";
        int queued = 0;
        try (java.util.jar.JarFile jar = new java.util.jar.JarFile(pluginFile)) {
            java.util.Enumeration<java.util.jar.JarEntry> entries = jar.entries();
            while (entries.hasMoreElements()) {
                String entryName = entries.nextElement().getName();
                if (!entryName.startsWith(prefix) || !entryName.endsWith(".png")) {
                    continue;
                }
                String base = entryName.substring(prefix.length(), entryName.length() - 4).toLowerCase(Locale.ROOT);
                if (base.isEmpty() || base.contains("/") || base.length() > 54 || !base.matches("[a-z0-9_.-]+")) {
                    continue;
                }
                String key = "minecraft:" + base;
                if (!iconsAccepted.contains(key) && iconsQueued.add(key)) {
                    queued++;
                }
            }
        } catch (IOException error) {
            plugin.getLogger().warning("Could not scan bundled item icons: " + error.getMessage());
        }
        if (queued > 0) {
            drainQueuedIcons(plugin.requestTimeout);
        }
    }

    void drainQueuedIcons(Duration timeout) {
        if (plugin.iconsUrl.isBlank() || iconsQueued.isEmpty()) {
            return;
        }
        synchronized (iconUploadLock) {
            while (!iconsQueued.isEmpty() && !plugin.pluginShuttingDown) {
                if (!sendIconBatch(new ArrayList<>(iconsQueued), timeout)) {
                    break;
                }
            }
        }
    }

    /**
     * Uploads one batch of item textures from the official version-matched
     * client PNGs packaged in this plugin, so an icon always matches the version that produced
     * the snapshot. Keys without a texture file are marked accepted so they
     * are never retried; the panel then answers no icon and the website shows
     * its fallback artwork with the item name. Failed batches stay in
     * {@code iconsQueued} so the next flush pass retries them, and keys beyond the
     * 40-item batch cap remain queued instead of being dropped.
     */
    private boolean sendIconBatch(List<String> keys, Duration timeout) {
        Map<String, String> encoded = new LinkedHashMap<>();
        List<String> missing = new ArrayList<>();
        for (String key : keys) {
            if (encoded.size() >= 40) {
                break;
            }
            byte[] bytes = iconBytes(key);
            if (bytes == null || bytes.length == 0 || bytes.length > 48 * 1024) {
                missing.add(key);
            } else {
                encoded.put(key, java.util.Base64.getEncoder().encodeToString(bytes));
            }
        }
        if (!missing.isEmpty()) {
            iconsAccepted.addAll(missing);
            iconsQueued.removeAll(missing);
        }
        if (encoded.isEmpty()) {
            return true;
        }
        StringBuilder body = new StringBuilder("{\"items\":[");
        boolean first = true;
        for (Map.Entry<String, String> entry : encoded.entrySet()) {
            if (!first) body.append(',');
            first = false;
            body.append("{\"key\":\"").append(LinkBridgePlugin.jsonEscape(entry.getKey()))
                .append("\",\"icon\":\"").append(entry.getValue()).append("\"}");
        }
        body.append("]}");
        HttpResponse<String> response = plugin.post(plugin.iconsUrl, body.toString(), timeout);
        if (response != null && response.statusCode() == 200) {
            iconsAccepted.addAll(encoded.keySet());
            iconsQueued.removeAll(encoded.keySet());
            return true;
        }
        if (response != null) {
            plugin.getLogger().warning("Panel rejected item icon batch (" + encoded.size() + " items) with HTTP " + response.statusCode());
        }
        return false;
    }

    /**
     * The item's texture from the version-matched client assets in this plugin jar: most items live under
     * {@code textures/item}, most blocks under {@code textures/block}, and
     * armor under {@code textures/item/armor}. The first readable PNG wins;
     * nothing here is generated or substituted.
     */
    private byte[] iconBytes(String key) {
        String name = key.startsWith("minecraft:") ? key.substring("minecraft:".length()) : key;
        for (String path : List.of(
            "assets/minecraft/rendered/" + name + ".png",
            "assets/minecraft/textures/item/" + name + ".png",
            "assets/minecraft/textures/block/" + name + ".png",
            "assets/minecraft/textures/block/" + name + "_top.png",
            "assets/minecraft/textures/block/" + name + "_side.png",
            "assets/minecraft/textures/block/" + name + "_front.png",
            "assets/minecraft/textures/block/" + name + "_side0.png",
            "assets/minecraft/textures/item/armor/" + name + ".png")) {
            try (InputStream stream = plugin.getResource(path)) {
                if (stream == null) {
                    continue;
                }
                byte[] bytes = stream.readAllBytes();
                if (bytes.length >= 4 && (bytes[0] & 0xFF) == 0x89 && bytes[1] == 'P' && bytes[2] == 'N' && bytes[3] == 'G') {
                    return bytes;
                }
            } catch (IOException error) {
                // Try the next candidate path.
            }
        }
        return null;
    }
}
