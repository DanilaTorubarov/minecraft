package dev.mcpanel.linkbridge;

import java.nio.file.Files;
import java.nio.file.Path;
import java.io.IOException;
import java.util.Locale;
import java.util.Map;
import java.util.UUID;
import java.util.concurrent.ConcurrentHashMap;
import org.bukkit.Sound;
import org.bukkit.Location;
import org.bukkit.Particle;
import org.bukkit.entity.Player;

/** In-game shop purchases: charged at most once, delivered by the queue. */
final class ShopPurchases {

    private final LinkBridgePlugin plugin;

    private final Map<UUID, Purchase> purchases = new ConcurrentHashMap<>();

    ShopPurchases(LinkBridgePlugin plugin) {
        this.plugin = plugin;
    }


    /** Written by builds that handed purchases over by themselves. */
    private Path purchaseFile(UUID uuid) {
        return plugin.getDataFolder().toPath().resolve("pending-purchases").resolve(uuid + ".json");
    }

    /** Unfinished purchases of an earlier build: settling moves each one to the queue. */
    void loadPendingPurchases() {
        Path directory = plugin.getDataFolder().toPath().resolve("pending-purchases");
        try {
            if (!Files.isDirectory(directory)) return;
            try (var files = Files.list(directory)) {
                for (Path file : files.filter(f -> f.toString().endsWith(".json")).toList()) {
                    try {
                        var json = com.google.gson.JsonParser.parseString(Files.readString(file)).getAsJsonObject();
                        UUID uuid = UUID.fromString(json.get("uuid").getAsString());
                        Purchase purchase = new Purchase(json.get("id").getAsString(), uuid,
                            json.get("kind").getAsString(), json.get("param").getAsInt(), null);
                        purchase.delayed = true;
                        purchases.put(uuid, purchase);
                    } catch (Exception error) {
                        plugin.getLogger().severe("[Shop] Unreadable pending purchase " + file + ": " + error);
                    }
                }
            }
        } catch (IOException error) {
            plugin.getLogger().severe("[Shop] Cannot read pending purchases: " + error);
        }
    }

    private String purchaseTag(Player player, String kind) {
        return switch (kind) {
            case "tnt", "breach" -> plugin.languages.tr(player, "§e[Рейд] ", "§e[Raid] ");
            case "pickaxe" -> plugin.languages.tr(player, "§e[Шахтёры] ", "§e[Miners] ");
            default -> plugin.languages.tr(player, "§e[Приват] ", "§e[Private] ");
        };
    }

    /** Server thread only. */
    void startPurchase(Player player, String kind, int param, Location destination) {
        UUID uuid = player.getUniqueId();
        if (purchases.containsKey(uuid)) {
            player.sendMessage(purchaseTag(player, kind) + plugin.languages.tr(player,
                "Ещё проверяем вашу прошлую покупку. Подождите немного.",
                "Still checking your previous purchase. Please wait a moment."));
            return;
        }
        Purchase purchase = new Purchase(UUID.randomUUID().toString(), uuid, kind, param, destination);
        purchases.put(uuid, purchase);
        purchase.busy = true;

        var body = new com.google.gson.JsonObject();
        body.addProperty("uuid", uuid.toString());
        body.addProperty("username", player.getName());
        body.addProperty("request_id", purchase.id);
        body.addProperty("queue", destination == null);
        String route = switch (kind) {
            case "private" -> "/private/buy";
            case "teleport" -> { body.addProperty("block_index", param); yield "/private/teleport"; }
            case "pickaxe" -> { body.addProperty("tier", param); yield "/minershop/buy"; }
            case "tnt" -> { body.addProperty("amount", param); yield "/raid/tnt"; }
            case "breach" -> "/raid/buy";
            default -> throw new IllegalArgumentException(kind);
        };
        plugin.getServer().getScheduler().runTaskAsynchronously(plugin, () -> {
            var response = plugin.post(plugin.internalBase + route, body.toString(), plugin.requestTimeout);
            if (!plugin.isEnabled()) return;
            plugin.getServer().getScheduler().runTask(plugin, () -> {
                purchase.busy = false;
                int status = response == null ? 0 : response.statusCode();
                if (status == 200) {
                    purchase.receipt = response.body();
                    deliverPurchase(purchase);
                } else if (status >= 400 && status < 500) {
                    forgetPurchase(purchase);
                    if (player.isOnline()) player.sendMessage(purchaseRefusal(player, purchase, status));
                } else {
                    // No clear answer: the coins may or may not be gone. Never guess.
                    purchase.delayed = true;
                    if (player.isOnline()) player.sendMessage(purchaseTag(player, kind) + plugin.languages.tr(player,
                        "Проверяем вашу покупку… Не повторяйте её: монеты не спишутся дважды.",
                        "Checking your purchase… No need to repeat it: you will not be charged twice."));
                    settlePurchase(purchase);
                }
            });
        });
    }

    /** Asks the panel for the final word. Only 200 and 410 settle it; anything else is retried. */
    private void settlePurchase(Purchase purchase) {
        if (purchase.busy) return;
        purchase.busy = true;
        plugin.getServer().getScheduler().runTaskAsynchronously(plugin, () -> {
            var response = plugin.post(plugin.internalBase + "/purchases/settle",
                "{\"request_id\":\"" + purchase.id + "\",\"uuid\":\"" + purchase.uuid + "\",\"queue\":"
                    + (purchase.destination == null) + "}", plugin.requestTimeout);
            if (!plugin.isEnabled()) return;
            plugin.getServer().getScheduler().runTask(plugin, () -> {
                purchase.busy = false;
                int status = response == null ? 0 : response.statusCode();
                if (status == 200) {
                    purchase.receipt = response.body();
                    deliverPurchase(purchase);
                } else if (status == 410) {
                    forgetPurchase(purchase);
                    Player player = plugin.getServer().getPlayer(purchase.uuid);
                    if (player != null) player.sendMessage(purchaseTag(player, purchase.kind) + plugin.languages.tr(player,
                        "Покупка не прошла. Монеты не списаны, можно попробовать ещё раз.",
                        "The purchase did not go through. No coins were charged; you can try again."));
                }
            });
        });
    }

    void tickPurchases() {
        for (Purchase purchase : purchases.values()) {
            if (purchase.receipt != null) deliverPurchase(purchase);
            else settlePurchase(purchase);
        }
    }

    private void forgetPurchase(Purchase purchase) {
        purchases.remove(purchase.uuid, purchase);
        if (purchase.destination != null) return;
        try {
            Files.deleteIfExists(purchaseFile(purchase.uuid));
        } catch (IOException error) {
            plugin.getLogger().warning("[Shop] Cannot remove a finished purchase: " + error);
        }
    }

    private String purchaseRefusal(Player player, Purchase purchase, int status) {
        boolean en = plugin.languages.isEnglish(player);
        String tag = purchaseTag(player, purchase.kind);
        if (status == 429) return tag + (en
            ? "Earlier deliveries are still waiting for space. Free some inventory slots first. No coins were charged."
            : "Прошлые доставки ещё ждут места. Сначала освободите слоты в инвентаре. Монеты не списаны.");
        if (status == 402) {
            long needed = switch (purchase.kind) {
                case "tnt" -> purchase.param * RaidRules.tntPrice();
                case "breach" -> RaidRules.chargePrice();
                default -> 0L;
            };
            boolean reserve = !purchase.kind.equals("pickaxe") || PickaxeRules.requiredReserve(purchase.param) > 0;
            return "§c" + tag.substring(2)
                + (en ? "Insufficient coins!" : "Недостаточно монет!")
                + (needed > 0 ? String.format(Locale.ROOT, en ? " The price is %,d coins." : " Цена: %,d монет.", needed) : "")
                + (reserve ? (en ? " Keep at least " + ServerRules.reserve(true) + " coins in reserve." : " Необходим неснижаемый резерв " + ServerRules.reserve(false) + " монет.") : "");
        }
        if (purchase.kind.equals("private") && status == 409) {
            return tag + (en ? "You already own the maximum of 3 private blocks!" : "Вы уже владеете максимумом из 3 ядер привата!");
        }
        if (purchase.kind.equals("teleport")) {
            if (status == 403) return tag + (en
                ? "Fast travel failed: Protection Core #" + purchase.param + " is dormant (out of fuel)!"
                : "Телепорт невозможен: Ядро привата №" + purchase.param + " без топлива!");
            if (status == 404 || status == 400) return tag + (en
                ? "Fast travel failed: Protection Core #" + purchase.param + " is not placed in the world."
                : "Телепорт невозможен: Ядро привата №" + purchase.param + " не установлено.");
        }
        return tag + (en
            ? "This is not available right now (" + status + "). No coins were charged."
            : "Сейчас это недоступно (" + status + "). Монеты не списаны.");
    }

    /** The coins are taken. Items already wait in the delivery queue; travel happens here. */
    private void deliverPurchase(Purchase purchase) {
        if (purchases.get(purchase.uuid) != purchase) return;
        Player player = plugin.getServer().getPlayer(purchase.uuid);
        if (purchase.destination == null) {
            forgetPurchase(purchase);
            plugin.getServer().getScheduler().runTaskAsynchronously(plugin, () -> {
                boolean arrived = plugin.deliveries.deliverNow(purchase.uuid);
                if (!plugin.isEnabled()) return;
                plugin.getServer().getScheduler().runTask(plugin, () -> {
                    if (player == null || !player.isOnline()) return;
                    if (!arrived) player.sendMessage(purchaseTag(player, purchase.kind) + plugin.languages.tr(player,
                        "Покупка оплачена. Освободите слот в инвентаре, и она придёт сама.",
                        "Your purchase is paid. Free an inventory slot and it will arrive on its own."));
                    if (player.getOpenInventory().getTopInventory().getHolder() instanceof RaidShopHolder) {
                        plugin.raidShop.openRaidShopGui(player, true);
                    }
                });
            });
            return;
        }
        if (player == null) {
            forgetPurchase(purchase); // Travel cannot be saved for a later visit.
            return;
        }
        if (player.isDead() || !plugin.isAuthenticated(player)) return;
        // A late answer must not become an escape from a fight.
        if (purchase.delayed && plugin.pvpCombat.isInPvpCombat(player)) return;
        forgetPurchase(purchase);
        var receipt = com.google.gson.JsonParser.parseString(purchase.receipt).getAsJsonObject();
        Location target = purchase.destination;
        player.teleport(target);
        target.getWorld().spawnParticle(Particle.REVERSE_PORTAL, target.clone().add(0, 1.0, 0), 50, 0.4, 0.8, 0.4, 0.1);
        player.playSound(target, Sound.ENTITY_ENDERMAN_TELEPORT, 1.0f, 1.0f);
        plugin.teleportCooldowns.put(purchase.uuid, System.currentTimeMillis() + 30_000L);
        player.sendMessage(String.format(Locale.ROOT, plugin.languages.isEnglish(player)
            ? "§a[Private] Successfully fast-traveled to Protection Core #%d! (-%,d coins, %,d coins remaining)"
            : "§a[Приват] Вы телепортировались к Ядру привата №%d! (-%,d монет, осталось: %,d монет)",
            purchase.param, receipt.get("price").getAsLong(), receipt.get("remaining_coins").getAsLong()));
    }

    void executeTeleportAsync(Player player, int targetIndex, Location targetLoc) {
        player.sendMessage(plugin.languages.tr(player,
            "§b[Приват] §7Подтверждаем телепорт на сервере...",
            "[Private] Confirming fast travel with economy ledger..."));

        startPurchase(player, "teleport", targetIndex, targetLoc);
    }
}
