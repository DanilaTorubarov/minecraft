package dev.mcpanel.linkbridge;

import java.util.ArrayList;
import java.util.HashMap;
import java.util.List;
import java.util.Locale;
import java.util.Map;
import java.util.UUID;
import net.kyori.adventure.text.Component;
import org.bukkit.Sound;
import org.bukkit.Location;
import org.bukkit.Material;
import org.bukkit.entity.Player;
import org.bukkit.inventory.Inventory;
import org.bukkit.inventory.ItemStack;
import org.bukkit.inventory.meta.ItemMeta;
import org.bukkit.scheduler.BukkitRunnable;

/** /casino: lucky chest and mines. */
final class Casino {

    private final LinkBridgePlugin plugin;


    Casino(LinkBridgePlugin plugin) {
        this.plugin = plugin;
    }


    void casinoCommand(Player player, String label, String[] args) {
        if (!plugin.isAuthenticated(player)) return;
        Location loc = player.getLocation();
        if (loc.getWorld() == null || !CasinoRules.isInsideCasinoZone(
                loc.getWorld().getName(), loc.getBlockX(), loc.getBlockY(), loc.getBlockZ())) {
            player.playSound(loc, Sound.ENTITY_VILLAGER_NO, 0.9f, 0.9f);
            plugin.hud.notice(player, plugin.languages.tr(player,
                "§c[Казино] §7Играть можно только в казино на спавне: §e(-7, 156, -57) .. (7, 162, -35)§7!",
                "§c[Casino] §7Games only work in the casino at spawn: §e(-7, 156, -57) .. (7, 162, -35)§7!"));
            return;
        }
        String lowerLabel = label != null ? label.toLowerCase(Locale.ROOT) : "";
        String sub = args.length > 0 ? args[0].toLowerCase(Locale.ROOT) : "";
        String mode = "hub";
        if (lowerLabel.equals("roulette") || lowerLabel.equals("рулетка")
                || sub.equals("roulette") || sub.equals("chest") || sub.equals("рулетка")) {
            mode = "roulette";
        } else if (lowerLabel.equals("mines") || lowerLabel.equals("minesweeper") || lowerLabel.equals("сапер")
                || sub.equals("mines") || sub.equals("minesweeper") || sub.equals("сапер")) {
            mode = "mines";
        }
        openCasinoMenuAsync(player, mode);
    }

    /** The highest bet the casino pool allows right now; it can be lower than the rules say. */
    private volatile long maxBetNow = Long.MAX_VALUE;

    /** Says why a bet was refused. Games are played with web bank coins, not pocket ones. */
    private void tellRefusal(Player player, java.net.http.HttpResponse<String> response, long bet, long balance) {
        boolean en = plugin.languages.isEnglish(player);
        int status = response == null ? 0 : response.statusCode();
        String text = switch (status) {
            case 409 -> balance < bet
                ? (en ? "Not enough coins in the web bank: " + ServerRules.number(balance, true) + ". Add some: §f/bank deposit <amount>"
                      : "В веб-банке не хватает монет: " + ServerRules.number(balance, false) + ". Пополнить: §f/bank deposit <сумма>")
                : (en ? "The balance has changed. Open the game again." : "Баланс изменился. Откройте игру ещё раз.");
            case 400 -> bet > maxBetNow
                ? (en ? "The highest bet now is " + ServerRules.number(maxBetNow, true) + " coins."
                      : "Сейчас ставка не может быть больше " + ServerRules.number(maxBetNow, false) + " монет.")
                : (en ? "This bet is too high right now. Lower it." : "Сейчас такая ставка слишком большая. Уменьшите её.");
            case 404 -> en ? "Link your account first: §f/website link <code>" : "Сначала привяжите аккаунт: §f/website link <код>";
            default -> en ? "The game server is not answering. Try again." : "Сервер игр не отвечает. Попробуйте ещё раз.";
        };
        plugin.hud.notice(player, "§c" + text);
    }

    private void openCasinoMenuAsync(Player player, String mode) {
        UUID uuid = player.getUniqueId();
        plugin.getServer().getScheduler().runTaskAsynchronously(plugin, () -> {
            var body = new com.google.gson.JsonObject();
            body.addProperty("uuid", uuid.toString());
            var resp = plugin.post(plugin.internalBase + "/minigames/state", body.toString(), plugin.requestTimeout);
            plugin.getServer().getScheduler().runTask(plugin, () -> {
                if (!player.isOnline() || !plugin.isAuthenticated(player)) return;
                if (resp == null) {
                    plugin.hud.notice(player, plugin.languages.tr(player,
                        "§c[Казино] §7Сервер панели недоступен. Попробуйте позже.",
                        "§c[Casino] §7Panel server is unavailable. Try again later."));
                    return;
                }
                if (resp.statusCode() == 404) {
                    player.sendMessage(plugin.languages.tr(player,
                        "§e[Казино] §7Сначала привяжите аккаунт к сайту: §f/website link <код>",
                        "§e[Casino] §7Link your account to the website first: §f/website link <code>"));
                    return;
                }
                if (resp.statusCode() != 200) {
                    plugin.hud.notice(player, plugin.languages.tr(player,
                        "§c[Казино] §7Не удалось открыть игры (" + resp.statusCode() + ").",
                        "§c[Casino] §7Could not open games (" + resp.statusCode() + ")."));
                    return;
                }
                try {
                    var json = com.google.gson.JsonParser.parseString(resp.body()).getAsJsonObject();
                    long balance = json.has("balance") ? json.get("balance").getAsLong() : 0L;
                    if (json.has("max_bet")) maxBetNow = json.get("max_bet").getAsLong();
                    com.google.gson.JsonObject activeMines = (json.has("active_mines") && json.get("active_mines").isJsonObject())
                        ? json.getAsJsonObject("active_mines") : null;
                    if ("roulette".equals(mode)) {
                        openLuckyChestGui(player, balance, 2);
                    } else if ("mines".equals(mode)) {
                        openMinesweeperGui(player, balance, 2, 0, activeMines);
                    } else {
                        openCasinoHubGui(player, balance);
                    }
                } catch (Exception ex) {
                    player.sendMessage(plugin.languages.tr(player,
                        "§c[Казино] §7Ошибка чтения данных игр.",
                        "§c[Casino] §7Failed to parse minigame state."));
                }
            });
        });
    }

    private ItemStack casinoItem(Material mat, String name, List<String> loreLines) {
        ItemStack item = new ItemStack(mat);
        ItemMeta meta = item.getItemMeta();
        if (meta != null) {
            meta.displayName(Component.text(name));
            if (loreLines != null && !loreLines.isEmpty()) {
                List<Component> lore = new ArrayList<>();
                for (String line : loreLines) {
                    lore.add(Component.text(line));
                }
                meta.lore(lore);
            }
            item.setItemMeta(meta);
        }
        return item;
    }

    private Material chestSymbolMaterial(String symbolId) {
        if (symbolId == null) return Material.CHEST;
        return switch (symbolId) {
            case "diamond" -> Material.DIAMOND;
            case "heart_of_the_sea" -> Material.HEART_OF_THE_SEA;
            case "trident" -> Material.TRIDENT;
            case "nautilus_shell" -> Material.NAUTILUS_SHELL;
            case "prismarine_crystals" -> Material.PRISMARINE_CRYSTALS;
            case "prismarine_shard" -> Material.PRISMARINE_SHARD;
            case "pufferfish" -> Material.PUFFERFISH;
            case "tropical_fish" -> Material.TROPICAL_FISH;
            default -> Material.CHEST;
        };
    }

    private String chestSymbolName(String symbolId, boolean en) {
        if (symbolId == null) return "?";
        return switch (symbolId) {
            case "diamond" -> en ? "Diamond" : "Алмаз";
            case "heart_of_the_sea" -> en ? "Heart of the Sea" : "Сердце моря";
            case "trident" -> en ? "Trident" : "Трезубец";
            case "nautilus_shell" -> en ? "Nautilus Shell" : "Раковина наутилуса";
            case "prismarine_crystals" -> en ? "Prismarine Crystals" : "Кристаллы призмарина";
            case "prismarine_shard" -> en ? "Prismarine Shard" : "Осколок призмарина";
            case "pufferfish" -> en ? "Pufferfish" : "Иглобрюх";
            case "tropical_fish" -> en ? "Tropical Fish" : "Тропическая рыба";
            default -> symbolId;
        };
    }

    private void openCasinoHubGui(Player player, long balance) {
        boolean en = plugin.languages.isEnglish(player);
        CasinoHubHolder holder = new CasinoHubHolder(balance);
        Inventory inv = org.bukkit.Bukkit.createInventory(holder, 27,
            Component.text(en ? "§8Oasis Casino" : "§8Игровая зона Oasis"));
        holder.setInventory(inv);
        ItemStack pane = casinoItem(Material.GRAY_STAINED_GLASS_PANE, "§7 ", List.of());
        for (int i = 0; i < 27; i++) inv.setItem(i, pane.clone());

        inv.setItem(11, casinoItem(Material.NAUTILUS_SHELL,
            en ? "§b§lLucky Chest (Roulette)" : "§b§lРулетка (Сундук удачи)",
            en
                ? List.of("§7Spin 3 reels and win up to 40x!", "§7Uses your Web Bank balance.", "", "§eClick to play")
                : List.of("§7Крутите 3 барабана с выигрышем до 40x!", "§7Ставки списываются из Веб-банка.", "", "§eНажмите, чтобы играть")));

        inv.setItem(13, casinoItem(Material.GOLD_INGOT,
            en ? "§6§lWeb Bank Balance" : "§6§lБаланс Веб-банка",
            List.of(
                en ? "§7Available: §6" + ScoreboardRules.formatCoins(balance) + " coins"
                   : "§7Доступно: §6" + ScoreboardRules.formatCoins(balance) + " монет",
                en ? "§8Deposit via /bank deposit <amount>" : "§8Пополнение: /bank deposit <сумма>"
            )));

        inv.setItem(15, casinoItem(Material.TNT,
            en ? "§c§lMinesweeper" : "§c§lСапёр",
            en
                ? List.of("§75×5 field with TNT and ores.", "§7Cash out after 2 safe cells!", "", "§eClick to play")
                : List.of("§7Поле 5×5 с динамитом и рудами.", "§7Забрать выигрыш можно после 2 клеток!", "", "§eНажмите, чтобы играть")));

        player.openInventory(inv);
    }

    void handleCasinoHubClick(Player player, CasinoHubHolder holder, int slot) {
        if (slot == 11) {
            player.playSound(player.getLocation(), Sound.UI_BUTTON_CLICK, 0.8f, 1.2f);
            openLuckyChestGui(player, holder.getBalance(), 2);
        } else if (slot == 15) {
            player.playSound(player.getLocation(), Sound.UI_BUTTON_CLICK, 0.8f, 1.2f);
            openCasinoMenuAsync(player, "mines");
        }
    }

    private void openLuckyChestGui(Player player, long balance, int betIndex) {
        boolean en = plugin.languages.isEnglish(player);
        int clampedBetIdx = Math.max(0, Math.min(CasinoRules.betSteps().length - 1, betIndex));
        LuckyChestHolder holder = new LuckyChestHolder(balance, clampedBetIdx);
        Inventory inv = org.bukkit.Bukkit.createInventory(holder, 27,
            Component.text(en ? "§8Lucky Chest · Roulette" : "§8Рулетка · Сундук удачи"));
        holder.setInventory(inv);
        renderLuckyChestGui(player, holder);
        player.openInventory(inv);
    }

    private void renderLuckyChestGui(Player player, LuckyChestHolder holder) {
        Inventory inv = holder.getInventory();
        if (inv == null) return;
        boolean en = plugin.languages.isEnglish(player);
        ItemStack dark = casinoItem(Material.BLACK_STAINED_GLASS_PANE, "§7 ", List.of());
        ItemStack cyan = casinoItem(Material.LIGHT_BLUE_STAINED_GLASS_PANE, "§7 ", List.of());
        for (int i = 0; i < 27; i++) {
            inv.setItem(i, (i == 3 || i == 4 || i == 5) ? cyan.clone() : dark.clone());
        }
        long bet = CasinoRules.betStep(holder.betIndex);
        for (int r = 0; r < 3; r++) {
            String sym = holder.lastReels != null && r < holder.lastReels.length ? holder.lastReels[r] : "diamond";
            inv.setItem(12 + r, casinoItem(
                chestSymbolMaterial(sym),
                "§b§l" + chestSymbolName(sym, en),
                holder.spinning ? List.of(en ? "§7Spinning..." : "§7Вращение...") : List.of()
            ));
        }

        inv.setItem(18, casinoItem(Material.ARROW, en ? "§7← Back to Casino" : "§7← В меню казино", List.of()));
        inv.setItem(20, casinoItem(Material.RED_CONCRETE, en ? "§c- Lower Bet" : "§c- Меньше ставка", List.of("§7" + ScoreboardRules.formatCoins(bet))));
        List<String> infoLore = new ArrayList<>();
        infoLore.add((en ? "§7Bet: §e" : "§7Ставка: §e") + ScoreboardRules.formatCoins(bet));
        infoLore.add((en ? "§7Web Bank: §6" : "§7Веб-банк: §6") + ScoreboardRules.formatCoins(holder.balance));
        if (holder.lastPayout >= 0L) {
            if (holder.lastPayout > 0L) {
                infoLore.add((en ? "§aLast Win: §6+" : "§aПрошлый выигрыш: §6+") + ScoreboardRules.formatCoins(holder.lastPayout)
                    + " §7(" + String.format(Locale.ROOT, "%.2fx", holder.lastMultX100 / 100.0) + ")");
            } else {
                infoLore.add(en ? "§cLast Spin: No match" : "§cПрошлый спин: Без совпадений");
            }
        }
        inv.setItem(21, casinoItem(Material.GOLD_INGOT, en ? "§6§lBalance & Bet" : "§6§lБаланс и ставка", infoLore));
        inv.setItem(22, casinoItem(
            holder.spinning ? Material.YELLOW_CONCRETE : Material.EMERALD_BLOCK,
            holder.spinning
                ? (en ? "§e§lSpinning..." : "§e§lКрутим...")
                : (en ? "§a§lSPIN (" + ScoreboardRules.formatCoins(bet) + ")" : "§a§lКРУТИТЬ (" + ScoreboardRules.formatCoins(bet) + ")"),
            List.of(en ? "§7Click to spin the reels!" : "§7Нажмите, чтобы крутить барабаны!")
        ));
        inv.setItem(23, casinoItem(Material.LIME_CONCRETE, en ? "§a+ Raise Bet" : "§a+ Больше ставка", List.of("§7" + ScoreboardRules.formatCoins(bet))));
    }

    void handleLuckyChestClick(Player player, LuckyChestHolder holder, int slot) {
        if (holder.spinning) return;
        if (slot == 18) {
            player.playSound(player.getLocation(), Sound.UI_BUTTON_CLICK, 0.7f, 1.0f);
            openCasinoHubGui(player, holder.balance);
            return;
        }
        if (slot == 20 && holder.betIndex > 0) {
            holder.betIndex--;
            player.playSound(player.getLocation(), Sound.UI_BUTTON_CLICK, 0.7f, 0.9f);
            renderLuckyChestGui(player, holder);
            return;
        }
        if (slot == 23 && holder.betIndex < CasinoRules.betSteps().length - 1) {
            holder.betIndex++;
            player.playSound(player.getLocation(), Sound.UI_BUTTON_CLICK, 0.7f, 1.1f);
            renderLuckyChestGui(player, holder);
            return;
        }
        if (slot == 22) {
            long bet = CasinoRules.betStep(holder.betIndex);
            holder.spinning = true;
            renderLuckyChestGui(player, holder);
            player.playSound(player.getLocation(), Sound.BLOCK_NOTE_BLOCK_PLING, 0.8f, 1.0f);
            UUID uuid = player.getUniqueId();
            // A spin whose answer was lost is shown on the next click, not paid for again.
            if (holder.unansweredSpin == null) holder.unansweredSpin = UUID.randomUUID().toString();
            String clientId = holder.unansweredSpin;
            plugin.getServer().getScheduler().runTaskAsynchronously(plugin, () -> {
                var body = new com.google.gson.JsonObject();
                body.addProperty("uuid", uuid.toString());
                body.addProperty("bet", bet);
                body.addProperty("client_id", clientId);
                var resp = plugin.post(plugin.internalBase + "/minigames/chest/spin", body.toString(), plugin.requestTimeout);
                plugin.getServer().getScheduler().runTask(plugin, () -> {
                    if (resp != null && resp.statusCode() < 500) holder.unansweredSpin = null;
                    if (!player.isOnline()) return;
                    if (resp == null || resp.statusCode() != 200) {
                        holder.spinning = false;
                        renderLuckyChestGui(player, holder);
                        player.playSound(player.getLocation(), Sound.ENTITY_VILLAGER_NO, 0.9f, 0.9f);
                        tellRefusal(player, resp, bet, holder.balance);
                        return;
                    }
                    try {
                        var json = com.google.gson.JsonParser.parseString(resp.body()).getAsJsonObject();
                        var reelsArr = json.getAsJsonArray("reels");
                        String[] finalReels = new String[]{
                            reelsArr.get(0).getAsString(),
                            reelsArr.get(1).getAsString(),
                            reelsArr.get(2).getAsString()
                        };
                        long payout = json.get("payout").getAsLong();
                        long multX100 = json.get("multiplier_x100").getAsLong();
                        long newBalance = json.get("balance").getAsLong();
                        String[] animPool = new String[]{"diamond", "heart_of_the_sea", "trident", "nautilus_shell", "prismarine_crystals", "pufferfish"};
                        int[] step = {0};
                        new BukkitRunnable() {
                            @Override
                            public void run() {
                                if (!player.isOnline()) {
                                    cancel();
                                    return;
                                }
                                if (step[0] < 3) {
                                    holder.lastReels = new String[]{
                                        animPool[(step[0] * 2) % animPool.length],
                                        animPool[(step[0] * 2 + 2) % animPool.length],
                                        animPool[(step[0] * 2 + 4) % animPool.length]
                                    };
                                    player.playSound(player.getLocation(), Sound.BLOCK_NOTE_BLOCK_HAT, 0.7f, 1.0f + step[0] * 0.15f);
                                    renderLuckyChestGui(player, holder);
                                    step[0]++;
                                    return;
                                }
                                holder.lastReels = finalReels;
                                holder.lastPayout = payout;
                                holder.lastMultX100 = multX100;
                                holder.balance = newBalance;
                                holder.spinning = false;
                                renderLuckyChestGui(player, holder);
                                if (payout > 0) {
                                    player.playSound(player.getLocation(), Sound.ENTITY_PLAYER_LEVELUP, 0.9f, 1.25f);
                                    player.sendMessage(plugin.languages.tr(player,
                                        "§a[Рулетка] §fВыигрыш: §6+" + ScoreboardRules.formatCoins(payout) + " монет §7(" + String.format(Locale.ROOT, "%.2fx", multX100 / 100.0) + ")!",
                                        "§a[Roulette] §fWon §6+" + ScoreboardRules.formatCoins(payout) + " coins §7(" + String.format(Locale.ROOT, "%.2fx", multX100 / 100.0) + ")!"));
                                } else {
                                    player.playSound(player.getLocation(), Sound.BLOCK_NOTE_BLOCK_BASS, 0.8f, 0.8f);
                                }
                                cancel();
                            }
                        }.runTaskTimer(plugin, 2L, 3L);
                    } catch (Exception ex) {
                        holder.spinning = false;
                        renderLuckyChestGui(player, holder);
                    }
                });
            });
        }
    }

    private void openMinesweeperGui(Player player, long balance, int betIndex, int minesPresetIndex, com.google.gson.JsonObject activeRound) {
        boolean en = plugin.languages.isEnglish(player);
        int clampedBet = Math.max(0, Math.min(CasinoRules.betSteps().length - 1, betIndex));
        int clampedMines = Math.max(0, Math.min(ServerRules.current().mines().length - 1, minesPresetIndex));
        MinesweeperHolder holder = new MinesweeperHolder(balance, clampedBet, clampedMines, activeRound);
        Inventory inv = org.bukkit.Bukkit.createInventory(holder, 54,
            Component.text(en ? "§8Minesweeper (5×5)" : "§8Сапёр (5×5)"));
        holder.setInventory(inv);
        renderMinesweeperGui(player, holder);
        player.openInventory(inv);
    }

    private void renderMinesweeperGui(Player player, MinesweeperHolder holder) {
        Inventory inv = holder.getInventory();
        if (inv == null) return;
        boolean en = plugin.languages.isEnglish(player);
        ItemStack bg = casinoItem(Material.BLACK_STAINED_GLASS_PANE, "§7 ", List.of());
        for (int i = 0; i < 54; i++) inv.setItem(i, bg.clone());

        com.google.gson.JsonObject round = holder.round;
        boolean isActive = round != null && "active".equals(round.has("status") ? round.get("status").getAsString() : "");
        boolean isSettled = round != null && "settled".equals(round.has("status") ? round.get("status").getAsString() : "");
        Map<Integer, String> revealedMap = new HashMap<>();
        if (round != null && round.has("revealed") && round.get("revealed").isJsonArray()) {
            for (var el : round.getAsJsonArray("revealed")) {
                var obj = el.getAsJsonObject();
                revealedMap.put(obj.get("cell").getAsInt(), obj.get("content").getAsString());
            }
        }

        for (int cell = 0; cell < 25; cell++) {
            int row = cell / 5;
            int col = cell % 5;
            int slot = row * 9 + col;
            String content = revealedMap.get(cell);
            if (content == null) {
                inv.setItem(slot, casinoItem(
                    Material.GRAY_STAINED_GLASS_PANE,
                    isActive ? (en ? "§fHidden Cell #" + (cell + 1) : "§fКлетка #" + (cell + 1)) : "§7•",
                    isActive ? List.of(en ? "§eClick to reveal!" : "§eНажмите, чтобы открыть!") : List.of()
                ));
            } else {
                inv.setItem(slot, switch (content) {
                    case "iron" -> casinoItem(Material.IRON_INGOT, en ? "§fIron Ingot" : "§fЖелезный слиток", List.of());
                    case "gold" -> casinoItem(Material.GOLD_INGOT, en ? "§6Gold Ingot" : "§6Золотой слиток", List.of());
                    case "diamond" -> casinoItem(Material.DIAMOND, en ? "§bDiamond!" : "§bАлмаз!", List.of());
                    case "tnt" -> casinoItem(Material.TNT, en ? "§cTNT!" : "§cДинамит!", List.of());
                    default -> casinoItem(Material.STONE, content, List.of());
                });
            }
        }

        long bet = CasinoRules.betStep(holder.betIndex);
        int minesCount = CasinoRules.minesPreset(holder.minesPresetIndex);
        List<String> statusLore = new ArrayList<>();
        statusLore.add((en ? "§7Web Bank: §6" : "§7Веб-банк: §6") + ScoreboardRules.formatCoins(holder.balance));
        if (isActive) {
            long multX100 = round.get("multiplier_x100").getAsLong();
            long cashout = round.get("cashout").getAsLong();
            int minSafe = round.get("min_safe").getAsInt();
            statusLore.add((en ? "§7Mines: §c" : "§7Мин: §c") + round.get("mines").getAsInt());
            statusLore.add((en ? "§7Multiplier: §e" : "§7Множитель: §e") + String.format(Locale.ROOT, "%.2fx", multX100 / 100.0));
            statusLore.add((en ? "§7Cashout: §a" : "§7Выигрыш сейчас: §a") + ScoreboardRules.formatCoins(cashout));
            statusLore.add((en ? "§7Opened: §f" : "§7Открыто: §f") + revealedMap.size() + " §8(min " + minSafe + ")");
        } else if (isSettled) {
            String outcome = round.has("outcome") && !round.get("outcome").isJsonNull() ? round.get("outcome").getAsString() : "";
            long payout = round.get("payout").getAsLong();
            if ("paid".equals(outcome)) {
                statusLore.add((en ? "§aWon: §6+" : "§aПобеда: §6+") + ScoreboardRules.formatCoins(payout));
            } else {
                statusLore.add(en ? "§cLost: Hit TNT" : "§cПроигрыш: подрыв на динамите");
            }
        } else {
            statusLore.add(en ? "§7Press Start to deal a new field." : "§7Нажмите Старт для новой игры.");
        }
        inv.setItem(7, casinoItem(Material.GOLD_INGOT, en ? "§6§lMinesweeper Status" : "§6§lСтатус игры", statusLore));

        if (!isActive) {
            inv.setItem(15, casinoItem(Material.RED_CONCRETE, en ? "§c- Bet" : "§c- Ставка", List.of("§7" + ScoreboardRules.formatCoins(bet))));
            inv.setItem(16, casinoItem(Material.SUNFLOWER, (en ? "§eBet: " : "§eСтавка: ") + ScoreboardRules.formatCoins(bet), List.of()));
            inv.setItem(17, casinoItem(Material.LIME_CONCRETE, en ? "§a+ Bet" : "§a+ Ставка", List.of("§7" + ScoreboardRules.formatCoins(bet))));

            inv.setItem(24, casinoItem(Material.RED_DYE, en ? "§c- Mines" : "§c- Мины", List.of("§7" + minesCount)));
            inv.setItem(25, casinoItem(Material.TNT, (en ? "§cMines: " : "§cМин: ") + minesCount, List.of()));
            inv.setItem(26, casinoItem(Material.LIME_DYE, en ? "§a+ Mines" : "§a+ Мины", List.of("§7" + minesCount)));

            inv.setItem(34, casinoItem(Material.LIME_CONCRETE, en ? "§a§lSTART GAME" : "§a§lНАЧАТЬ ИГРУ",
                List.of((en ? "§7Bet: §e" : "§7Ставка: §e") + ScoreboardRules.formatCoins(bet))));
        } else {
            int minSafe = round.get("min_safe").getAsInt();
            long cashout = round.get("cashout").getAsLong();
            boolean canCashout = revealedMap.size() >= minSafe;
            inv.setItem(34, casinoItem(
                canCashout ? Material.EMERALD_BLOCK : Material.GRAY_CONCRETE,
                canCashout
                    ? (en ? "§a§lCASHOUT (" + ScoreboardRules.formatCoins(cashout) + ")" : "§a§lЗАБРАТЬ (" + ScoreboardRules.formatCoins(cashout) + ")")
                    : (en ? "§7Open " + (minSafe - revealedMap.size()) + " more cell(s)" : "§7Откройте ещё " + (minSafe - revealedMap.size()) + " кл."),
                List.of()
            ));
        }

        inv.setItem(52, casinoItem(Material.ARROW, en ? "§7← Back to Casino" : "§7← В меню казино", List.of()));
    }

    private void moveFailed(Player player) {
        player.playSound(player.getLocation(), Sound.ENTITY_VILLAGER_NO, 0.9f, 0.9f);
        plugin.hud.notice(player, plugin.languages.tr(player,
            "§cХод не прошёл. Показываем поле заново.", "§cThe move did not go through. Showing the field again."));
        openCasinoMenuAsync(player, "mines");
    }

    void handleMinesweeperClick(Player player, MinesweeperHolder holder, int slot) {
        if (holder.busy) return;
        if (slot == 52) {
            player.playSound(player.getLocation(), Sound.UI_BUTTON_CLICK, 0.7f, 1.0f);
            openCasinoHubGui(player, holder.balance);
            return;
        }
        com.google.gson.JsonObject round = holder.round;
        boolean isActive = round != null && "active".equals(round.has("status") ? round.get("status").getAsString() : "");
        if (!isActive) {
            if (slot == 15 && holder.betIndex > 0) {
                holder.betIndex--;
                renderMinesweeperGui(player, holder);
            } else if (slot == 17 && holder.betIndex < CasinoRules.betSteps().length - 1) {
                holder.betIndex++;
                renderMinesweeperGui(player, holder);
            } else if (slot == 24 && holder.minesPresetIndex > 0) {
                holder.minesPresetIndex--;
                renderMinesweeperGui(player, holder);
            } else if (slot == 26 && holder.minesPresetIndex < ServerRules.current().mines().length - 1) {
                holder.minesPresetIndex++;
                renderMinesweeperGui(player, holder);
            } else if (slot == 34) {
                long bet = CasinoRules.betStep(holder.betIndex);
                int mines = CasinoRules.minesPreset(holder.minesPresetIndex);
                holder.busy = true;
                UUID uuid = player.getUniqueId();
                plugin.getServer().getScheduler().runTaskAsynchronously(plugin, () -> {
                    var body = new com.google.gson.JsonObject();
                    body.addProperty("uuid", uuid.toString());
                    body.addProperty("bet", bet);
                    body.addProperty("mines", mines);
                    var resp = plugin.post(plugin.internalBase + "/minigames/mines/start", body.toString(), plugin.requestTimeout);
                    plugin.getServer().getScheduler().runTask(plugin, () -> {
                        holder.busy = false;
                        if (!player.isOnline()) return;
                        if (resp == null || resp.statusCode() != 200) {
                            player.playSound(player.getLocation(), Sound.ENTITY_VILLAGER_NO, 0.9f, 0.9f);
                            tellRefusal(player, resp, bet, holder.balance);
                            return;
                        }
                        try {
                            var json = com.google.gson.JsonParser.parseString(resp.body()).getAsJsonObject();
                            holder.round = json;
                            holder.balance = json.get("balance").getAsLong();
                            player.playSound(player.getLocation(), Sound.UI_BUTTON_CLICK, 0.9f, 1.2f);
                            renderMinesweeperGui(player, holder);
                        } catch (Exception ignored) {}
                    });
                });
            }
            return;
        }

        String roundId = round.get("round_id").getAsString();
        if (slot == 34) {
            int minSafe = round.get("min_safe").getAsInt();
            int opened = round.getAsJsonArray("revealed").size();
            if (opened < minSafe) return;
            holder.busy = true;
            UUID uuid = player.getUniqueId();
            plugin.getServer().getScheduler().runTaskAsynchronously(plugin, () -> {
                var body = new com.google.gson.JsonObject();
                body.addProperty("uuid", uuid.toString());
                body.addProperty("round_id", roundId);
                var resp = plugin.post(plugin.internalBase + "/minigames/mines/cashout", body.toString(), plugin.requestTimeout);
                plugin.getServer().getScheduler().runTask(plugin, () -> {
                    holder.busy = false;
                    if (!player.isOnline()) return;
                    if (resp != null && resp.statusCode() == 200) {
                        try {
                            var json = com.google.gson.JsonParser.parseString(resp.body()).getAsJsonObject();
                            holder.round = json;
                            holder.balance = json.get("balance").getAsLong();
                            long payout = json.get("payout").getAsLong();
                            player.playSound(player.getLocation(), Sound.ENTITY_PLAYER_LEVELUP, 0.9f, 1.25f);
                            player.sendMessage(plugin.languages.tr(player,
                                "§a[Сапёр] §fВы забрали выигрыш: §6+" + ScoreboardRules.formatCoins(payout) + " монет!",
                                "§a[Minesweeper] §fCashed out §6+" + ScoreboardRules.formatCoins(payout) + " coins!"));
                            renderMinesweeperGui(player, holder);
                        } catch (Exception ignored) {}
                    } else {
                        moveFailed(player);
                    }
                });
            });
            return;
        }

        int row = slot / 9;
        int col = slot % 9;
        if (row < 0 || row >= 5 || col < 0 || col >= 5) return;
        int cell = row * 5 + col;
        for (var el : round.getAsJsonArray("revealed")) {
            if (el.getAsJsonObject().get("cell").getAsInt() == cell) return;
        }
        holder.busy = true;
        UUID uuid = player.getUniqueId();
        plugin.getServer().getScheduler().runTaskAsynchronously(plugin, () -> {
            var body = new com.google.gson.JsonObject();
            body.addProperty("uuid", uuid.toString());
            body.addProperty("round_id", roundId);
            body.addProperty("cell", cell);
            var resp = plugin.post(plugin.internalBase + "/minigames/mines/reveal", body.toString(), plugin.requestTimeout);
            plugin.getServer().getScheduler().runTask(plugin, () -> {
                holder.busy = false;
                if (!player.isOnline()) return;
                if (resp != null && resp.statusCode() == 200) {
                    try {
                        var json = com.google.gson.JsonParser.parseString(resp.body()).getAsJsonObject();
                        holder.round = json;
                        holder.balance = json.get("balance").getAsLong();
                        String status = json.get("status").getAsString();
                        String outcome = json.has("outcome") && !json.get("outcome").isJsonNull() ? json.get("outcome").getAsString() : "";
                        if ("settled".equals(status) && "lost".equals(outcome)) {
                            player.playSound(player.getLocation(), Sound.ENTITY_GENERIC_EXPLODE, 0.7f, 1.0f);
                            player.sendMessage(plugin.languages.tr(player, "§c[Сапёр] §7Бум! Вы попали на динамит.", "§c[Minesweeper] §7Boom! You hit TNT."));
                        } else if ("settled".equals(status) && "paid".equals(outcome)) {
                            long payout = json.get("payout").getAsLong();
                            player.playSound(player.getLocation(), Sound.UI_TOAST_CHALLENGE_COMPLETE, 0.9f, 1.2f);
                            player.sendMessage(plugin.languages.tr(player,
                                "§a[Сапёр] §fПоле очищено! Выигрыш: §6+" + ScoreboardRules.formatCoins(payout) + " монет!",
                                "§a[Minesweeper] §fField cleared! Won §6+" + ScoreboardRules.formatCoins(payout) + " coins!"));
                        } else {
                            player.playSound(player.getLocation(), Sound.ENTITY_EXPERIENCE_ORB_PICKUP, 0.8f, 1.3f);
                        }
                        renderMinesweeperGui(player, holder);
                    } catch (Exception ignored) {}
                } else {
                    moveFailed(player);
                }
            });
        });
    }
}
