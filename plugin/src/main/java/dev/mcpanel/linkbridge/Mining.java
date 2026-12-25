package dev.mcpanel.linkbridge;

import java.util.ArrayList;
import java.util.List;
import java.util.Locale;
import java.util.Map;
import java.util.Set;
import java.util.UUID;
import java.util.concurrent.ConcurrentHashMap;
import net.kyori.adventure.text.Component;
import org.bukkit.Color;
import org.bukkit.Sound;
import org.bukkit.Chunk;
import org.bukkit.Location;
import org.bukkit.Material;
import org.bukkit.NamespacedKey;
import org.bukkit.World;
import org.bukkit.block.Block;
import org.bukkit.entity.Entity;
import org.bukkit.entity.Player;
import org.bukkit.event.EventHandler;
import org.bukkit.event.EventPriority;
import org.bukkit.event.Listener;
import org.bukkit.event.enchantment.EnchantItemEvent;
import org.bukkit.event.entity.EntityDamageByEntityEvent;
import org.bukkit.event.entity.EntityDamageEvent;
import org.bukkit.event.player.PlayerBucketEmptyEvent;
import org.bukkit.event.player.PlayerItemBreakEvent;
import org.bukkit.event.player.PlayerQuitEvent;
import org.bukkit.inventory.Inventory;
import org.bukkit.inventory.ItemStack;
import org.bukkit.inventory.meta.ItemMeta;
import org.bukkit.persistence.PersistentDataType;

/** The mining dimension and the prospector pickaxes. */
final class Mining implements Listener {

    private final LinkBridgePlugin plugin;
    private final org.bukkit.NamespacedKey tripKey;
    private final java.util.Map<UUID, Long> lastEntry = new java.util.concurrent.ConcurrentHashMap<>();
    private final java.util.Set<UUID> entering = java.util.concurrent.ConcurrentHashMap.newKeySet();

    private final Map<UUID, java.util.Set<Integer>> destroyedPickaxes = new java.util.concurrent.ConcurrentHashMap<>();

    Mining(LinkBridgePlugin plugin) {
        this.plugin = plugin;
        this.tripKey = new org.bukkit.NamespacedKey(plugin, "mine_trip");
    }

    /** Starts or continues a trip: the timer, the bar on top and the line in the side panel. */
    private void startTrip(Player player, Location returnTo, long seconds) {
        UUID uuid = player.getUniqueId();
        if (returnTo != null) plugin.mineReturnLocations.put(uuid, returnTo);
        plugin.activeMineExpeditions.put(uuid, System.currentTimeMillis() + seconds * 1000L);
        var bar = net.kyori.adventure.bossbar.BossBar.bossBar(Component.empty(), 1.0f,
            net.kyori.adventure.bossbar.BossBar.Color.BLUE, net.kyori.adventure.bossbar.BossBar.Overlay.PROGRESS);
        var old = plugin.expeditionBossBars.put(uuid, bar);
        if (old != null) player.hideBossBar(old);
        showTimeLeft(player, seconds);
        player.showBossBar(bar);
    }

    /** Every second: refreshes the bar and the copy of the trip that survives a restart. */
    void showTimeLeft(Player player, long seconds) {
        var bar = plugin.expeditionBossBars.get(player.getUniqueId());
        if (bar != null) {
            bar.progress(Math.max(0.0f, Math.min(1.0f, (float) seconds / ServerRules.current().mineDuration())));
            bar.name(Component.text(plugin.languages.tr(player,
                "⏳ [Вылазка в шахту] Осталось: " + ExpeditionRules.formatDuration(seconds),
                "⏳ [Mine Expedition] " + ExpeditionRules.formatDuration(seconds) + " remaining")));
        }
        Location back = plugin.mineReturnLocations.get(player.getUniqueId());
        if (back == null || back.getWorld() == null) back = plugin.getServer().getWorlds().getFirst().getSpawnLocation();
        player.getPersistentDataContainer().set(tripKey, PersistentDataType.STRING, new MineTrip(seconds, back.getWorld().getName(),
            back.getX(), back.getY(), back.getZ(), back.getYaw(), back.getPitch()).encode());
    }

    void forgetTrip(Player player) {
        player.getPersistentDataContainer().remove(tripKey);
    }

    /**
     * Every second: nobody stays in the mine without a timer. A restart keeps players in the mine
     * (they are saved where they stood) but clears the timers, so the trip goes on with the time
     * that was left, or ends if nothing is known about it.
     */
    void resumeLostTrips() {
        for (Player player : plugin.getServer().getOnlinePlayers()) {
            if (!player.getWorld().getName().equals("mine_world") || player.isDead()
                    || plugin.activeMineExpeditions.containsKey(player.getUniqueId())
                    || !plugin.isAuthenticated(player) || plugin.staffMode.isStaffCharacter(player)) {
                continue;
            }
            MineTrip trip = MineTrip.decode(player.getPersistentDataContainer().get(tripKey, PersistentDataType.STRING));
            World home = trip == null ? null : plugin.getServer().getWorld(trip.world());
            if (home != null) {
                plugin.mineReturnLocations.put(player.getUniqueId(),
                    new Location(home, trip.x(), trip.y(), trip.z(), trip.yaw(), trip.pitch()));
            }
            if (trip == null || trip.secondsLeft() <= 0) {
                endMineExpedition(player, plugin.languages.tr(player,
                    "Время вылазки истекло! Вы возвращены на поверхность.",
                    "Expedition time expired! You have been returned to the surface."));
                continue;
            }
            startTrip(player, null, Math.min(trip.secondsLeft(), ServerRules.current().mineDuration()));
            player.sendMessage(plugin.languages.tr(player,
                "§e[Шахта] Сервер перезапускался. Вылазка продолжается, осталось: §a",
                "§e[Mine] The server restarted. Your trip goes on, time left: §a") + ExpeditionRules.formatDuration(trip.secondsLeft()));
        }
    }


    void endMineExpedition(Player player, String message) {
        UUID uuid = player.getUniqueId();
        plugin.activeMineExpeditions.remove(uuid);
        forgetTrip(player);
        var bar = plugin.expeditionBossBars.remove(uuid);
        if (bar != null) {
            player.hideBossBar(bar);
        }
        Location returnLoc = plugin.mineReturnLocations.remove(uuid);
        if (returnLoc != null && returnLoc.getWorld() != null && !returnLoc.getWorld().getName().equals("mine_world")) {
            player.teleport(returnLoc);
        } else {
            World overworld = plugin.getServer().getWorlds().getFirst();
            player.teleport(overworld.getSpawnLocation());
        }
        player.playSound(player.getLocation(), org.bukkit.Sound.BLOCK_CHEST_CLOSE, 1.0f, 1.0f);
        if (message != null && !message.isBlank()) {
            plugin.hud.notice(player, plugin.languages.tr(player, "§e[Шахта] ", "§e[Mine] ") + message);
        }
    }

    private void openMineConfirmGui(Player player) {
        boolean en = Languages.isEnglish(plugin.languages.getPlayerLang(player));
        MineConfirmHolder holder = new MineConfirmHolder();
        Inventory inv = org.bukkit.Bukkit.createInventory(holder, 27,
            Component.text(en ? "§8Enter Mining Dimension?" : "§8Точно пойти в шахту?"));
        holder.setInventory(inv);

        ItemStack pane = new ItemStack(Material.GRAY_STAINED_GLASS_PANE);
        ItemMeta pm = pane.getItemMeta();
        if (pm != null) {
            pm.displayName(Component.text(" "));
            pane.setItemMeta(pm);
        }
        for (int i = 0; i < 27; i++) inv.setItem(i, pane.clone());

        ItemStack confirm = new ItemStack(Material.LIME_CONCRETE);
        ItemMeta cm = confirm.getItemMeta();
        if (cm != null) {
            cm.displayName(Component.text(en ? "§a§lEnter Mine" : "§a§lВойти в шахту"));
            cm.lore(en ? List.of(
                Component.text("§7Expedition duration: §e" + ExpeditionRules.minutes() + " minutes"),
                Component.text("§7Cooldown after entry: §c" + ExpeditionRules.cooldownHours() + " hours")
            ) : List.of(
                Component.text("§7Длительность вылазки: §e" + ExpeditionRules.minutes() + " мин"),
                Component.text("§7Перезарядка после входа: §c" + ExpeditionRules.cooldownHours() + " ч")
            ));
            confirm.setItemMeta(cm);
        }
        inv.setItem(11, confirm);

        ItemStack info = new ItemStack(Material.DIAMOND_PICKAXE);
        ItemMeta im = info.getItemMeta();
        if (im != null) {
            im.displayName(Component.text(en ? "§e§lEnter Mining Dimension?" : "§e§lТочно пойти в шахту?"));
            im.lore(en ? List.of(
                Component.text("§7Take a Prospector Pickaxe (/minershop)"),
                Component.text("§7to harvest fuel crystals for privates.")
            ) : List.of(
                Component.text("§7Возьмите кирку старателя (/minershop)"),
                Component.text("§7для добычи кристаллов топлива.")
            ));
            im.setEnchantmentGlintOverride(true);
            info.setItemMeta(im);
        }
        inv.setItem(13, info);

        ItemStack cancel = new ItemStack(Material.RED_CONCRETE);
        ItemMeta xm = cancel.getItemMeta();
        if (xm != null) {
            xm.displayName(Component.text(en ? "§c§lCancel" : "§c§lОтмена"));
            cancel.setItemMeta(xm);
        }
        inv.setItem(15, cancel);

        player.openInventory(inv);
        player.playSound(player.getLocation(), Sound.UI_BUTTON_CLICK, 0.7f, 1.0f);
    }

    void mineCommand(Player player, String[] args) {
        boolean en = Languages.isEnglish(plugin.languages.getPlayerLang(player));
        if (args.length == 0 || args[0].equalsIgnoreCase("enter")) {
            if (plugin.pvpCombat.isInPvpCombat(player)) {
                plugin.hud.notice(player, en
                    ? "§c[Mine] You cannot enter the Mining Dimension while in PvP combat!"
                    : "§c[Шахта] Нельзя войти в шахту в режиме PvP!");
                return;
            }
            if (plugin.activeMineExpeditions.containsKey(player.getUniqueId())) {
                plugin.hud.notice(player, en ? "[Mine] You are already inside the Mining Dimension!" : "[Шахта] Вы уже находитесь в измерении шахты!");
                return;
            }
            openMineConfirmGui(player);
            return;
        }
        if (args[0].equalsIgnoreCase("confirm")) {
            executeMineEnter(player);
            return;
        }
        mineCommandRest(player, args, en);
    }

    void executeMineEnter(Player player) {
        boolean en = Languages.isEnglish(plugin.languages.getPlayerLang(player));
        {
            if (plugin.pvpCombat.isInPvpCombat(player)) {
                plugin.hud.notice(player, en
                    ? "§c[Mine] You cannot enter the Mining Dimension while in PvP combat!"
                    : "§c[Шахта] Нельзя войти в шахту в режиме PvP!");
                return;
            }
            UUID uuid = player.getUniqueId();
            if (plugin.activeMineExpeditions.containsKey(uuid)) {
                plugin.hud.notice(player, en ? "[Mine] You are already inside the Mining Dimension!" : "[Шахта] Вы уже находитесь в измерении шахты!");
                return;
            }
            World mineWorld = plugin.getServer().getWorld("mine_world");
            if (mineWorld == null) {
                plugin.hud.notice(player, en ? "[Mine] Mining world is not loaded. Contact operator." : "[Шахта] Мир шахты не загружен. Сообщите администратору.");
                return;
            }
            if (!entering.add(uuid)) return;
            plugin.hud.notice(player, en ? "[Mine] Checking expedition clearance..." : "[Шахта] Проверяем допуск к вылазке...");
            // The place comes first: the attempt is only spent when there is somewhere to go.
            plugin.mineLandings.take(mineWorld, place -> askToEnter(player, place));
        }
    }

    private void askToEnter(Player player, Location place) {
        UUID uuid = player.getUniqueId();
        String body = "{\"uuid\":\"" + uuid + "\",\"username\":\"" + LinkBridgePlugin.jsonEscape(player.getName()) + "\"}";
        plugin.getServer().getScheduler().runTaskAsynchronously(plugin, () -> {
            var response = plugin.post(plugin.internalBase + "/mine/enter", body, plugin.requestTimeout);
            plugin.getServer().getScheduler().runTask(plugin, () -> {
                entering.remove(uuid);
                boolean en = plugin.languages.isEnglish(player);
                boolean allowed;
                long wait;
                try {
                    if (response == null || response.statusCode() != 200) throw new IllegalStateException("no answer");
                    var json = com.google.gson.JsonParser.parseString(response.body()).getAsJsonObject();
                    allowed = json.get("allowed").getAsBoolean();
                    wait = json.get("cooldown_remaining").getAsLong();
                } catch (RuntimeException unclear) {
                    plugin.mineLandings.giveBack(place);
                    // The attempt may have been counted without an answer. A trip made just now stays counted.
                    if (System.currentTimeMillis() - lastEntry.getOrDefault(uuid, 0L) > 180_000L) returnAttempt(body);
                    plugin.hud.notice(player, en ? "[Mine] Cannot enter the mine right now. Try again shortly." : "[Шахта] Сейчас не удаётся войти в шахту. Попробуйте чуть позже.");
                    return;
                }
                if (!allowed) {
                    plugin.mineLandings.giveBack(place);
                    plugin.hud.notice(player, en
                        ? "§c[Mine] The Mining Dimension is on cooldown! Available in: §e" + ExpeditionRules.formatDuration(wait) + "§c."
                        : "§c[Шахта] Вылазка в шахту на перезарядке! Доступно через: §e" + ExpeditionRules.formatDuration(wait) + "§c.");
                    return;
                }
                boolean fighting = plugin.pvpCombat.isInPvpCombat(player);
                Location returnTo = player.getLocation().clone();
                if (!player.isOnline() || player.isDead() || fighting || !enterMine(player, place)) {
                    plugin.mineLandings.giveBack(place);
                    returnAttempt(body);
                    plugin.hud.notice(player, en
                        ? "§c[Mine] Teleport cancelled" + (fighting ? ": you entered PvP combat" : "") + ". Your attempt was not used."
                        : "§c[Шахта] Телепорт отменён" + (fighting ? ": вы вступили в PvP-бой" : "") + ". Попытка не потрачена.");
                    return;
                }
                lastEntry.put(uuid, System.currentTimeMillis());
                startTrip(player, returnTo, ServerRules.current().mineDuration());
                player.playSound(player.getLocation(), org.bukkit.Sound.ENTITY_PLAYER_LEVELUP, 1.0f, 1.0f);
                plugin.hud.notice(player, en
                    ? "§aThe mine is yours for " + ExpeditionRules.minutes() + " minutes. Leave earlier: §f/mine leave"
                    : "§aШахта ваша на " + ExpeditionRules.minutes() + " мин. Выйти раньше: §f/mine leave");
            });
        });
    }

    private boolean enterMine(Player player, Location place) {
        plugin.mineLandings.makeSafe(place);
        return player.teleport(place);
    }

    /** The panel counts the attempt before the teleport, so one that failed is given back. */
    private void returnAttempt(String body) {
        plugin.getServer().getScheduler().runTaskAsynchronously(plugin, () ->
            plugin.post(plugin.internalBase + "/mine/cancel", body, plugin.requestTimeout));
    }

    /** Leaving by /spawn, /home or any other teleport ends the trip where the player went. */
    @EventHandler(priority = EventPriority.MONITOR)
    public void onLeaveMine(org.bukkit.event.player.PlayerChangedWorldEvent event) {
        Player player = event.getPlayer();
        if (!event.getFrom().getName().equals("mine_world")
                || plugin.activeMineExpeditions.remove(player.getUniqueId()) == null) {
            return;
        }
        var bar = plugin.expeditionBossBars.remove(player.getUniqueId());
        if (bar != null) player.hideBossBar(bar);
        plugin.mineReturnLocations.remove(player.getUniqueId());
        forgetTrip(player);
        plugin.hud.notice(player, plugin.languages.tr(player,
            "§e[Шахта] Вы покинули шахту, вылазка завершена.",
            "§e[Mine] You left the mine, the trip is over."));
    }

    private void mineCommandRest(Player player, String[] args, boolean en) {
        if (args[0].equalsIgnoreCase("time")) {
            UUID uuid = player.getUniqueId();
            Long expires = plugin.activeMineExpeditions.get(uuid);
            if (expires != null) {
                long left = Math.max(0, (expires - System.currentTimeMillis()) / 1000L);
                plugin.hud.notice(player, en
                    ? "§e[Mine] Expedition time remaining: §a" + ExpeditionRules.formatDuration(left)
                    : "§e[Шахта] До конца вылазки осталось: §a" + ExpeditionRules.formatDuration(left));
            } else {
                plugin.getServer().getScheduler().runTaskAsynchronously(plugin, () -> {
                    var response = plugin.get(plugin.internalBase + "/mine/status?uuid=" + uuid, plugin.requestTimeout);
                    plugin.getServer().getScheduler().runTask(plugin, () -> {
                        boolean enNow = Languages.isEnglish(plugin.languages.getPlayerLang(player));
                        if (response == null || response.statusCode() != 200) {
                            plugin.hud.notice(player, enNow ? "[Mine] Cannot check status right now." : "[Шахта] Не удалось проверить статус вылазки.");
                            return;
                        }
                        try {
                            var json = com.google.gson.JsonParser.parseString(response.body()).getAsJsonObject();
                            boolean allowed = json.get("allowed").getAsBoolean();
                            if (allowed) {
                                plugin.hud.notice(player, enNow ? "§a[Mine] Expedition is ready! Type /mine enter to start." : "§a[Шахта] Вылазка готова! Введите /mine enter, чтобы начать.");
                            } else {
                                long rem = json.get("cooldown_remaining").getAsLong();
                                plugin.hud.notice(player, enNow ? "§e[Mine] Cooldown remaining: §c" + ExpeditionRules.formatDuration(rem) : "§e[Шахта] До следующей вылазки: §c" + ExpeditionRules.formatDuration(rem));
                            }
                        } catch (Exception ignored) {}
                    });
                });
            }
            return;
        }
        if (args[0].equalsIgnoreCase("leave")) {
            UUID uuid = player.getUniqueId();
            if (!plugin.activeMineExpeditions.containsKey(uuid)) {
                plugin.hud.notice(player, en ? "[Mine] You are not currently in the Mining Dimension." : "[Шахта] Вы сейчас не в измерении шахты.");
                return;
            }
            endMineExpedition(player, en ? "You returned safely to the surface." : "Вы благополучно вернулись на поверхность.");
            return;
        }
        if (args[0].equalsIgnoreCase("shop")) {
            minershopCommand(player, new String[]{});
            return;
        }
        player.sendMessage(en ? "[Mine] Usage: /mine [enter|time|leave|shop]" : "[Шахта] Использование: /mine [enter|time|leave|shop]");
    }

    private void openMinerShopGui(Player player) {
        UUID uuid = player.getUniqueId();
        String lang = plugin.languages.getPlayerLang(player);
        boolean en = Languages.isEnglish(lang);
        plugin.hud.notice(player, en ? "§e[Miners] Opening Prospector Equipment shop..." : "§e[Шахтёры] Открытие мастерской старателя...");
        plugin.getServer().getScheduler().runTaskAsynchronously(plugin, () -> {
            long coins = 0L;
            var balResp = plugin.post(plugin.internalBase + "/balance", "{\"uuid\":\"" + uuid + "\"}", plugin.requestTimeout);
            if (balResp != null && balResp.statusCode() == 200) {
                coins = Accounts.parseBalanceCoins(balResp.body());
            }
            long finalCoins = coins;

            plugin.getServer().getScheduler().runTask(plugin, () -> {
                if (!player.isOnline()) return;

                MinerShopHolder holder = new MinerShopHolder(finalCoins);
                Inventory inv = org.bukkit.Bukkit.createInventory(holder, 27,
                    Component.text(en ? "§8Prospector Pickaxe Workshop" : "§8Мастерская кирок старателя"));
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
                        Component.text("§7Pickaxes mine Fuel Crystals inside §e/mine§7!")
                    ) : List.of(
                        Component.text(String.format(Locale.ROOT, "§7В кармане: §6%,d монет", finalCoins)),
                        Component.text("§7Несгораемый резерв: §e" + ServerRules.reserve(false) + " монет"),
                        Component.text("§7Кирки добывают топливные кристаллы в §e/mine§7!")
                    ));
                    bal.setItemMeta(bm);
                }
                inv.setItem(4, bal);

                // 4 Tiers: slots 10, 12, 14, 16
                int[] slots = {10, 12, 14, 16};
                for (int tier = 1; tier <= 4; tier++) {
                    int slot = slots[tier - 1];
                    ItemStack pickaxe = plugin.customItems.createProspectorPickaxeItem(tier, lang);
                    long price = PickaxeRules.pickaxePrice(tier);
                    long reserve = PickaxeRules.requiredReserve(tier);
                    boolean canReclaim = destroyedPickaxes.getOrDefault(uuid, java.util.Set.of()).contains(tier);
                    boolean canAfford = finalCoins >= price + reserve;

                    ItemMeta meta = pickaxe.getItemMeta();
                    if (meta != null) {
                        List<Component> lore = new ArrayList<>();
                        if (meta.hasLore() && meta.lore() != null) {
                            lore.addAll(meta.lore());
                        }
                        lore.add(Component.text("§8-----------------------------"));
                        if (canReclaim) {
                            lore.add(Component.text(en ? "§b§l▶ Free Reclaim (Destroyed)!" : "§b§l▶ Бесплатно забрать (пропала)!"));
                        } else {
                            lore.add(Component.text(String.format(Locale.ROOT, en ? "§7Price: §6%,d coins" : "§7Цена: §6%,d монет", price)));
                            lore.add(Component.text(""));
                            if (canAfford) {
                                lore.add(Component.text(en ? "§a§l▶ Click to Purchase!" : "§a§l▶ Нажмите, чтобы купить!"));
                            } else {
                                lore.add(Component.text(reserve > 0
                                    ? (en ? "§cInsufficient coins (" + ServerRules.reserve(true) + "c reserve required)" : "§cНедостаточно монет (нужен резерв " + ServerRules.reserve(false) + "м)")
                                    : (en ? "§cInsufficient coins" : "§cНедостаточно монет")));
                            }
                        }
                        meta.lore(lore);
                        pickaxe.setItemMeta(meta);
                    }
                    inv.setItem(slot, pickaxe);
                }

                player.openInventory(inv);
                player.playSound(player.getLocation(), Sound.BLOCK_ANVIL_USE, 0.8f, 1.2f);
            });
        });
    }

    void handleMinerShopClick(Player player, MinerShopHolder holder, int slot) {
        int tier = switch (slot) {
            case 10 -> 1;
            case 12 -> 2;
            case 14 -> 3;
            case 16 -> 4;
            default -> 0;
        };
        if (tier == 0) return;

        boolean en = Languages.isEnglish(plugin.languages.getPlayerLang(player));
        java.util.Set<Integer> lost = destroyedPickaxes.get(player.getUniqueId());
        if (lost != null && lost.remove(tier)) {
            saveDestroyedPickaxes();
            player.closeInventory();
            ItemStack reclaimed = plugin.customItems.createProspectorPickaxeItem(tier, plugin.languages.getPlayerLang(player), player.getUniqueId());
            var leftovers = player.getInventory().addItem(reclaimed);
            for (ItemStack leftover : leftovers.values()) {
                player.getWorld().dropItemNaturally(player.getLocation(), leftover);
            }
            player.saveData();
            player.playSound(player.getLocation(), Sound.ITEM_ARMOR_EQUIP_NETHERITE, 1.0f, 1.2f);
            player.sendMessage(en
                ? "§b[Miners] You reclaimed your destroyed " + PickaxeRules.pickaxeName(tier, true) + " for free!"
                : "§b[Шахтёры] Вы бесплатно восстановили пропавшую «" + PickaxeRules.pickaxeName(tier, false) + "»!");
            return;
        }
        long price = PickaxeRules.pickaxePrice(tier);
        long reserve = PickaxeRules.requiredReserve(tier);
        if (holder.getCoinBalance() < price + reserve) {
            player.playSound(player.getLocation(), Sound.ENTITY_VILLAGER_NO, 1.0f, 0.8f);
            plugin.hud.notice(player, String.format(Locale.ROOT,
                reserve > 0
                    ? (en ? "§c[Miners] You need at least %,d coins (including " + ServerRules.reserve(true) + "c reserve) to purchase %s!"
                          : "§c[Шахтёры] Нужно минимум %,d монет (с учётом резерва " + ServerRules.reserve(false) + "м), чтобы купить «%s»!")
                    : (en ? "§c[Miners] You need at least %,d coins to purchase %s!"
                          : "§c[Шахтёры] Нужно минимум %,d монет, чтобы купить «%s»!"),
                price + reserve, PickaxeRules.pickaxeName(tier, en)));
            return;
        }

        player.closeInventory();
        minershopCommand(player, new String[]{"buy", String.valueOf(tier)});
    }

    void minershopCommand(Player player, String[] args) {
        boolean en = Languages.isEnglish(plugin.languages.getPlayerLang(player));
        if (args.length == 0 || args[0].equalsIgnoreCase("gui") || args[0].equalsIgnoreCase("menu")) {
            openMinerShopGui(player);
            return;
        }
        if (args.length == 2 && args[0].equalsIgnoreCase("buy")) {
            int tier;
            try {
                tier = Integer.parseInt(args[1].trim());
                if (tier < 1 || tier > 4) throw new NumberFormatException();
            } catch (Exception e) {
                plugin.hud.notice(player, en ? "[Miners] Tier must be between 1 and 4." : "[Шахтёры] Уровень должен быть от 1 до 4.");
                return;
            }
            plugin.hud.notice(player, en
                ? "[Miners] Purchasing Tier " + tier + " Prospector Pickaxe..."
                : "[Шахтёры] Покупаем кирку старателя " + tier + " ур....");
            plugin.shopPurchases.startPurchase(player, "pickaxe", tier, null);
            return;
        }
        player.sendMessage(en ? "[Miners] Usage: /minershop or /minershop buy <1-4>" : "[Шахтёры] Использование: /minershop или /minershop buy <1-4>");
    }

    /**
     * Bedrock clients that join through Geyser predict their own block changes
     * and only correct themselves when the server sends the real block back. A
     * cancelled Bukkit event sends no correction, so a refused break leaves a
     * client-side hole the server still has: the player then walks into the
     * block and is pushed back out of it (Java clients roll the prediction back
     * on their own). Hand the authoritative block back on every refusal.
     */
    void resyncBlockForClient(Player player, Block block) {
        if (player == null || block == null || !player.isOnline()) return;
        player.sendBlockChange(block.getLocation(), block.getBlockData());
    }

    /**
     * The same problem in reverse for a refused placement: the Bedrock client
     * keeps the block it thinks it placed. The event fires before the server
     * applies the change, so re-read the real block on the next tick instead of
     * guessing what was there.
     */
    void resyncBlockNextTick(Player player, Block block) {
        if (player == null || block == null) return;
        Location location = block.getLocation().clone();
        plugin.getServer().getScheduler().runTask(plugin, () -> {
            if (!player.isOnline() || location.getWorld() == null) return;
            player.sendBlockChange(location, location.getBlock().getBlockData());
        });
    }

    void loadDestroyedPickaxes() {
        java.io.File f = new java.io.File(plugin.getDataFolder(), "destroyed-pickaxes.yml");
        if (!f.exists()) return;
        try {
            var cfg = org.bukkit.configuration.file.YamlConfiguration.loadConfiguration(f);
            for (String key : cfg.getKeys(false)) {
                try {
                    UUID owner = UUID.fromString(key);
                    java.util.Set<Integer> tiers = java.util.concurrent.ConcurrentHashMap.newKeySet();
                    for (int t : cfg.getIntegerList(key)) {
                        if (t >= 1 && t <= 4) tiers.add(t);
                    }
                    if (!tiers.isEmpty()) destroyedPickaxes.put(owner, tiers);
                } catch (IllegalArgumentException ignored) {}
            }
        } catch (Exception e) {
            plugin.getLogger().warning("Failed to load destroyed-pickaxes.yml: " + e.getMessage());
        }
    }

    private void saveDestroyedPickaxes() {
        try {
            if (!plugin.getDataFolder().exists()) plugin.getDataFolder().mkdirs();
            java.io.File f = new java.io.File(plugin.getDataFolder(), "destroyed-pickaxes.yml");
            var cfg = new org.bukkit.configuration.file.YamlConfiguration();
            for (var entry : destroyedPickaxes.entrySet()) {
                if (!entry.getValue().isEmpty()) {
                    cfg.set(entry.getKey().toString(), new ArrayList<>(entry.getValue()));
                }
            }
            cfg.save(f);
        } catch (Exception e) {
            plugin.getLogger().warning("Failed to save destroyed-pickaxes.yml: " + e.getMessage());
        }
    }

    private UUID getProspectorPickaxeOwner(ItemStack item) {
        if (item == null || item.getType().isAir() || !item.hasItemMeta()) return null;
        var pdc = item.getItemMeta().getPersistentDataContainer();
        var key = new NamespacedKey(plugin, "prospector_owner");
        String raw = pdc.get(key, org.bukkit.persistence.PersistentDataType.STRING);
        if (raw == null || raw.isBlank()) return null;
        try { return UUID.fromString(raw); } catch (IllegalArgumentException ignored) { return null; }
    }

    private void markProspectorPickaxeDestroyed(ItemStack item) {
        int tier = getProspectorPickaxeTier(item);
        if (tier < 1 || tier > 4) return;
        UUID owner = getProspectorPickaxeOwner(item);
        if (owner == null) return;
        boolean added = destroyedPickaxes
            .computeIfAbsent(owner, k -> java.util.concurrent.ConcurrentHashMap.newKeySet())
            .add(tier);
        if (added) {
            saveDestroyedPickaxes();
        }
    }

    /** Only when the item is really gone: a burnt pickaxe that survived can still be picked up. */
    @EventHandler(priority = EventPriority.MONITOR)
    public void onProspectorPickaxeGone(org.bukkit.event.entity.EntityRemoveEvent event) {
        if (event.getEntity() instanceof org.bukkit.entity.Item item
            && PickaxeRules.goneForGood(event.getCause().name())) {
            markProspectorPickaxeDestroyed(item.getItemStack());
        }
    }

    /** A death in the mine takes everything, but the workshop gives the pickaxes back.
     * @return whether at least one pickaxe can be reclaimed by the player who died */
    boolean keepPickaxesForReclaim(Player player) {
        boolean own = false;
        for (ItemStack item : player.getInventory().getContents()) {
            if (getProspectorPickaxeTier(item) == 0) continue;
            markProspectorPickaxeDestroyed(item);
            own |= player.getUniqueId().equals(getProspectorPickaxeOwner(item));
        }
        return own;
    }

    @EventHandler(priority = EventPriority.MONITOR, ignoreCancelled = true)
    public void onProspectorPickaxeBreak(org.bukkit.event.player.PlayerItemBreakEvent event) {
        markProspectorPickaxeDestroyed(event.getBrokenItem());
    }

    int getProspectorPickaxeTier(ItemStack item) {
        if (item == null || item.getType().isAir() || !item.hasItemMeta()) return 0;
        var pdc = item.getItemMeta().getPersistentDataContainer();
        var key = new NamespacedKey(plugin, "prospector_tier");
        return pdc.has(key, org.bukkit.persistence.PersistentDataType.INTEGER)
            ? pdc.get(key, org.bukkit.persistence.PersistentDataType.INTEGER)
            : 0;
    }

    @EventHandler(priority = EventPriority.NORMAL, ignoreCancelled = true)
    public void onProspectorBlockDamage(org.bukkit.event.block.BlockDamageEvent event) {
        Player player = event.getPlayer();
        int tier = getProspectorPickaxeTier(event.getItemInHand());
        if (!PickaxeRules.canUseInWorld(tier, event.getBlock().getWorld().getName())) {
            event.setCancelled(true);
            plugin.hud.notice(player, plugin.languages.tr(player,
                "§c[Шахта] Кирки старателя работают только в измерении шахты (/mine)!",
                "§c[Mine] Prospector pickaxes only work in the Mining Dimension (/mine)!"));
        }
    }

    @EventHandler(priority = EventPriority.NORMAL, ignoreCancelled = true)
    public void onProspectorEntityDamage(EntityDamageByEntityEvent event) {
        if (!(event.getDamager() instanceof Player attacker)) return;
        int tier = getProspectorPickaxeTier(attacker.getInventory().getItemInMainHand());
        if (!PickaxeRules.canUseInWorld(tier, attacker.getWorld().getName())) {
            event.setCancelled(true);
            plugin.hud.notice(attacker, plugin.languages.tr(attacker,
                "§c[Шахта] Кирки старателя работают только в измерении шахты (/mine)!",
                "§c[Mine] Prospector pickaxes only work in the Mining Dimension (/mine)!"));
        }
    }

    @EventHandler(priority = EventPriority.NORMAL, ignoreCancelled = true)
    public void onProspectorEnchant(EnchantItemEvent event) {
        if (getProspectorPickaxeTier(event.getItem()) > 0) {
            event.setCancelled(true);
            plugin.hud.notice(event.getEnchanter(), plugin.languages.tr(event.getEnchanter(),
                "§c[Шахта] Кирки старателя нельзя зачаровывать!",
                "§c[Mine] Prospector pickaxes cannot be enchanted!"));
        }
    }

    @EventHandler(priority = EventPriority.NORMAL)
    public void onProspectorCraft(org.bukkit.event.inventory.PrepareItemCraftEvent event) {
        for (ItemStack item : event.getInventory().getMatrix()) {
            if (getProspectorPickaxeTier(item) > 0) {
                event.getInventory().setResult(null);
                return;
            }
        }
    }

    @EventHandler(priority = EventPriority.NORMAL)
    public void onProspectorAnvil(org.bukkit.event.inventory.PrepareAnvilEvent event) {
        for (ItemStack item : event.getInventory().getContents()) {
            if (getProspectorPickaxeTier(item) > 0) {
                event.setResult(null);
                return;
            }
        }
    }

    @EventHandler(priority = EventPriority.NORMAL)
    public void onProspectorGrindstone(org.bukkit.event.inventory.PrepareGrindstoneEvent event) {
        for (ItemStack item : event.getInventory().getContents()) {
            if (getProspectorPickaxeTier(item) > 0) {
                event.setResult(null);
                return;
            }
        }
    }

    @EventHandler(priority = EventPriority.NORMAL)
    public void onProspectorSmithing(org.bukkit.event.inventory.PrepareSmithingEvent event) {
        for (ItemStack item : event.getInventory().getContents()) {
            if (getProspectorPickaxeTier(item) > 0) {
                event.setResult(null);
                return;
            }
        }
    }

    @EventHandler(priority = EventPriority.NORMAL, ignoreCancelled = true)
    public void onMineBucketEmpty(PlayerBucketEmptyEvent event) {
        Player player = event.getPlayer();
        if (!plugin.isAuthenticated(player)) {
            event.setCancelled(true);
            return;
        }
        if (event.getBlock().getWorld().getName().equals("mine_world")) {
            event.setCancelled(true);
            plugin.hud.notice(player, plugin.languages.tr(player,
                "§c[Шахта] Нельзя разливать жидкости в измерении шахты!",
                "§c[Mine] You cannot place liquids in the Mining Dimension!"));
            return;
        }
        Block targetBlock = event.getBlock();
        PlacedPrivateBlock pb = plugin.privateBlocks.getProtectingBlock(targetBlock.getLocation());
        if (pb == null) {
            pb = plugin.privateBlocks.getProtectingBlock(event.getBlockClicked().getLocation());
        }
        if (pb != null && !plugin.clans.canAccessZone(player.getUniqueId(), pb)) {
            ActiveBreach breach = plugin.activeBreaches.get(pb.id);
            if (breach == null) {
                event.setCancelled(true);
                plugin.hud.notice(player, plugin.languages.tr(player,
                    "§c[Приват] Территория игрока " + pb.ownerName + "!",
                    "§c[Protected] Zone owned by " + pb.ownerName + "!"));
                return;
            }
            if (plugin.privateBlocks.getPlacedCoreAt(targetBlock.getLocation()) != null
                    || PrivateRules.isIndestructibleCoreMaterial(targetBlock.getType().name())) {
                event.setCancelled(true);
                return;
            }
            String targetKey = plugin.privateBlocks.blockKey(targetBlock.getLocation());
            if (PrivateRules.isRaidLootContainer(targetBlock.getType().name())
                    && !breach.raiderPlacedBlocks.containsKey(targetKey)) {
                event.setCancelled(true);
                return;
            }
            Material curType = targetBlock.getType();
            if (!curType.isAir() && curType != Material.CAVE_AIR && curType != Material.VOID_AIR
                    && !breach.raiderPlacedBlocks.containsKey(targetKey)) {
                breach.recordIfAbsent(targetKey, new BreachedBlock(targetBlock.getLocation().clone(), targetBlock.getBlockData().clone()));
            }
            breach.raiderPlacedBlocks.put(targetKey, targetBlock.getLocation().clone());
            breach.raiderPlacedBy.put(targetKey, player.getUniqueId());
        }
    }

    @EventHandler
    public void onMinePlayerQuit(PlayerQuitEvent event) {
        Player player = event.getPlayer();
        UUID uuid = player.getUniqueId();
        plugin.playerScoreboards.remove(uuid);
        plugin.cachedBalances.remove(uuid);
        plugin.scoreboardDisabled.remove(uuid);
        plugin.lastDmPartner.remove(uuid);
        if (plugin.activeMineExpeditions.containsKey(uuid)) {
            endMineExpedition(player, null);
        }
        for (ActiveBreach breach : plugin.activeBreaches.values()) {
            boolean removedViewer = breach.bossBarViewers.remove(player.getUniqueId());
            Boolean wasEn = breach.bossBarViewerEn.remove(player.getUniqueId());
            if (removedViewer || wasEn != null) {
                player.hideBossBar(breach.raidBossBar);
                player.hideBossBar(breach.raidBossBarEn);
            }
        }
    }

    @EventHandler(priority = EventPriority.NORMAL)
    public void onPlayerItemDamage(org.bukkit.event.player.PlayerItemDamageEvent event) {
        if (event.getPlayer().getWorld().getName().equals("mine_world")) {
            event.setCancelled(true);
        }
    }
}
