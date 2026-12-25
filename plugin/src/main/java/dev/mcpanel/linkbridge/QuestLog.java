package dev.mcpanel.linkbridge;

import java.util.ArrayList;
import java.util.List;
import java.util.Locale;
import java.util.Set;
import java.util.UUID;
import java.util.concurrent.ConcurrentHashMap;
import net.kyori.adventure.text.Component;
import org.bukkit.GameMode;
import org.bukkit.Sound;
import org.bukkit.Material;
import org.bukkit.enchantments.Enchantment;
import org.bukkit.entity.Player;
import org.bukkit.event.EventHandler;
import org.bukkit.event.Listener;
import org.bukkit.event.inventory.InventoryClickEvent;
import org.bukkit.event.inventory.InventoryDragEvent;
import org.bukkit.inventory.Inventory;
import org.bukkit.inventory.ItemStack;
import org.bukkit.inventory.ItemFlag;
import org.bukkit.inventory.meta.ItemMeta;

/** Quests: progress, the menu and starting contracts. */
final class QuestLog implements Listener {

    private final LinkBridgePlugin plugin;

    private final Set<String> questReadyNotified = ConcurrentHashMap.newKeySet();

    private static final int AB_PRIO_INFO = 1;

    QuestLog(LinkBridgePlugin plugin) {
        this.plugin = plugin;
    }


    @EventHandler
    public void onQuestInventoryClick(InventoryClickEvent event) {
        if (!(event.getWhoClicked() instanceof Player player)) return;
        if (!(event.getInventory().getHolder() instanceof QuestHolder holder)) return;

        event.setCancelled(true);
        if (event.getClickedInventory() != event.getInventory()) return;

        int slot = event.getSlot();
        if (slot < 0 || slot >= 54) return;

        var overview = holder.getOverview();
        if (overview == null) return;

        int chapter = holder.getChapter();
        boolean starterCompleted = overview.has("starter_completed") && overview.get("starter_completed").getAsBoolean();
        int starterStep = overview.has("starter_step") ? overview.get("starter_step").getAsInt() : (starterCompleted ? QuestRules.STARTER_QUESTS.size() + 1 : 1);
        int completedToday = overview.has("daily_completed_today") ? overview.get("daily_completed_today").getAsInt() : 0;
        int dailyLimit = overview.has("daily_limit") ? overview.get("daily_limit").getAsInt() : 2;

        if (slot == 53) {
            player.closeInventory();
            player.playSound(player.getLocation(), Sound.BLOCK_CHEST_CLOSE, 0.8f, 1.0f);
            return;
        }

        if (slot == 47) {
            player.playSound(player.getLocation(), Sound.UI_BUTTON_CLICK, 0.8f, 1.2f);
            openQuestsGui(player, chapter);
            return;
        }

        if (slot == 9 && chapter > 1) {
            player.playSound(player.getLocation(), Sound.ITEM_BOOK_PAGE_TURN, 0.9f, 1.0f);
            buildAndOpenQuestsInventory(player, overview, chapter - 1);
            return;
        }

        if (slot == 17 && chapter < QuestRules.CHAPTER_TITLES.size()) {
            player.playSound(player.getLocation(), Sound.ITEM_BOOK_PAGE_TURN, 0.9f, 1.1f);
            buildAndOpenQuestsInventory(player, overview, chapter + 1);
            return;
        }

        if (slot >= 10 && slot <= 15) {
            int stageClicked = (chapter - 1) * 6 + (slot - 10) + 1;
            var sq = QuestRules.starterByStage(stageClicked);
            if (sq == null) return;

            if (starterCompleted || starterStep > stageClicked) {
                player.playSound(player.getLocation(), Sound.ENTITY_VILLAGER_YES, 0.8f, 1.0f);
                plugin.hud.notice(player, plugin.languages.tr(player,
                    "§a[Квесты] Вы уже прошли этап " + stageClicked + " (" + sq.title(false) + ")!",
                    "[Quests] You have already completed Stage " + stageClicked + " (" + sq.title() + ")!"));
                return;
            }
            if (starterStep == stageClicked) {
                var active = overview.has("active_contract") && !overview.get("active_contract").isJsonNull()
                    ? overview.getAsJsonObject("active_contract") : null;
                if (active != null && sq.kind().equals(active.get("kind").getAsString()) && "active".equals(active.get("status").getAsString())) {
                    player.playSound(player.getLocation(), Sound.UI_BUTTON_CLICK, 0.8f, 1.0f);
                    plugin.hud.notice(player, plugin.languages.tr(player,
                        "§e[Квесты] Этот квест уже активен! Следите за прогрессом по компасу внизу.",
                        "[Quests] This quest is already active! Track it with the compass below."));
                    return;
                }
                player.closeInventory();
                startContractFromGui(player, sq.kind());
                return;
            }
            player.playSound(player.getLocation(), Sound.ENTITY_VILLAGER_NO, 1.0f, 0.8f);
            plugin.hud.notice(player, plugin.languages.tr(player,
                "§c[Квесты] Недоступно! Сначала выполните этап " + starterStep + ".",
                "[Quests] §cLocked! Complete Stage " + starterStep + " first."));
            return;
        }

        if (slot >= 28 && slot <= 34) {
            if (!starterCompleted) {
                player.playSound(player.getLocation(), Sound.ENTITY_VILLAGER_NO, 1.0f, 0.8f);
                plugin.hud.notice(player, plugin.languages.tr(player,
                    "§c[Квесты] Недоступно! Пройдите все " + QuestRules.STARTER_QUESTS.size() + " стартовых этапов, чтобы открыть контракты.",
                    "[Quests] §cLocked! Complete all " + QuestRules.STARTER_QUESTS.size() + " Starter Stages to unlock Daily Contracts."));
                return;
            }
            if (completedToday >= dailyLimit) {
                player.playSound(player.getLocation(), Sound.ENTITY_VILLAGER_NO, 1.0f, 0.8f);
                plugin.hud.notice(player, plugin.languages.tr(player,
                    "§c[Квесты] Дневной лимит исчерпан: не более 2 контрактов в сутки (UTC).",
                    "[Quests] §cDaily limit reached: two contracts per UTC day."));
                return;
            }
            String kind = switch (slot) {
                case 28 -> "hunting";
                case 29 -> "fishing";
                case 30 -> "farming";
                case 31 -> "mining";
                case 32 -> "lumberjack";
                case 33 -> "smelting";
                case 34 -> "ranching";
                default -> "hunting";
            };
            player.closeInventory();
            startContractFromGui(player, kind);
        }
    }

    @EventHandler
    public void onQuestInventoryDrag(InventoryDragEvent event) {
        if (event.getInventory().getHolder() instanceof QuestHolder) {
            event.setCancelled(true);
        }
    }
    boolean questAccepts(Player player,String kind) {
        if(!plugin.isAuthenticated(player)||player.getGameMode()!=org.bukkit.GameMode.SURVIVAL)return false;
        var contract=plugin.contracts.get(player.getUniqueId());
        return contract!=null && contract.get("status").getAsString().equals("active")
            && System.currentTimeMillis()/1000<contract.get("expires").getAsLong()
            && (contract.has("kind")?contract.get("kind").getAsString():"hunting").equals(kind);
    }
    void questProgress(Player player,String kind,int counter,int amount) {
        if(amount<=0||!questAccepts(player,kind))return;
        UUID uuid=player.getUniqueId();var contract=plugin.contracts.get(uuid);
        synchronized(plugin.economyLock) {
            var count=plugin.economyCounts.computeIfAbsent(new EconomyKey(uuid,plugin.economy.economyDay(),contract.get("id").getAsString()),k->new EconomyCount());
            switch(counter) {
                case 2 -> count.fish+=amount;
                case 3 -> count.crops+=amount;
                case 4 -> count.mined+=amount;
                case 5 -> count.smelted+=amount;
                case 6 -> count.wood+=amount;
                case 7 -> count.beds+=amount;
                case 8 -> count.privates+=amount;
                case 9 -> count.smeltedAny+=amount;
                case 10 -> count.ranching+=amount;
                case 11 -> count.starterProgress+=amount;
                default -> throw new IllegalArgumentException("Unknown objective");
            }
        }
        checkAndNotifyQuestReady(player);
    }

    /** Answers can arrive out of order: an older one must not take progress back. */
    void remember(UUID uuid, com.google.gson.JsonObject contract) {
        plugin.contracts.merge(uuid, contract, (old, fresh) -> {
            if (old.has("id") && fresh.has("id") && old.get("id").equals(fresh.get("id"))) {
                for (String field : List.of("progress", "secondary_progress")) {
                    if (old.has(field) && fresh.has(field) && old.get(field).getAsLong() > fresh.get(field).getAsLong()) {
                        fresh.add(field, old.get(field));
                    }
                }
            }
            return fresh;
        });
    }

    /** Every ten seconds: adds what the player did before this quest came up. */
    void countEarlierWork(Player player) {
        long version = plugin.economy.reportVersion();
        var contract = plugin.contracts.get(player.getUniqueId());
        if (version % 2 != 0 || contract == null || !contract.has("kind") || !contract.has("id")) return;
        String kind = contract.get("kind").getAsString();
        var quest = QuestRules.starterByKind(kind);
        if (quest == null || !questAccepts(player, kind)) return;
        long total = doneEver(player, kind);
        if (total <= 0) return;
        long counted = (contract.has("progress") ? contract.get("progress").getAsLong() : 0L)
            + getPendingQuestDelta(player.getUniqueId(), contract.get("id").getAsString(), kind, false);
        // A report that was accepted between the two reads would be counted twice.
        if (version != plugin.economy.reportVersion()) return;
        int missing = QuestRules.missingProgress(contract.get("target").getAsInt(), total, counted);
        if (missing > 0) questProgress(player, kind, switch (kind) { case "starter_private" -> 8; case "starter_bed" -> 7; default -> 11; }, missing);
    }

    /** How often the player did this in their whole life here; 0 for quests that ask for new work. */
    private long doneEver(Player player, String kind) {
        return switch (kind) {
            case "starter_private" -> plugin.placedPrivateBlocks.values().stream()
                .anyMatch(core -> core.placed && player.getUniqueId().equals(core.ownerUuid)) ? 1 : 0;
            case "starter_bed" -> player.getStatistic(org.bukkit.Statistic.SLEEP_IN_BED) > 0
                || org.bukkit.Tag.BEDS.getValues().stream().anyMatch(bed -> player.getStatistic(org.bukkit.Statistic.USE_ITEM, bed) > 0) ? 1 : 0;
            case "starter_06" -> crafted(player, Material.TORCH, Material.SOUL_TORCH);
            case "starter_07" -> crafted(player, Material.CHEST, Material.TRAPPED_CHEST);
            case "starter_08" -> crafted(player, Material.FURNACE, Material.BLAST_FURNACE, Material.SMOKER);
            case "starter_10" -> crafted(player, Material.BREAD);
            case "starter_14" -> crafted(player, Material.SHIELD);
            case "starter_15" -> crafted(player, Material.IRON_HELMET, Material.IRON_CHESTPLATE, Material.IRON_LEGGINGS, Material.IRON_BOOTS);
            case "starter_23" -> crafted(player, Material.ARROW);
            case "starter_30" -> crafted(player, Material.DIAMOND_PICKAXE, Material.DIAMOND_AXE, Material.DIAMOND_SHOVEL, Material.DIAMOND_HOE, Material.DIAMOND_SWORD);
            case "starter_31" -> player.getStatistic(org.bukkit.Statistic.ITEM_ENCHANTED);
            case "starter_24" -> {
                var tamed = org.bukkit.Bukkit.getAdvancement(org.bukkit.NamespacedKey.minecraft("husbandry/tame_an_animal"));
                yield tamed != null && player.getAdvancementProgress(tamed).isDone() ? 1 : 0;
            }
            default -> 0;
        };
    }

    private static long crafted(Player player, Material... items) {
        long total = 0;
        for (Material item : items) total += player.getStatistic(org.bukkit.Statistic.CRAFT_ITEM, item);
        return total;
    }

    private long getPendingQuestDelta(UUID uuid, String contractId, String kind, boolean secondary) {
        if (uuid == null || contractId == null || contractId.isEmpty() || kind == null) return 0L;
        long total = 0L;
        synchronized (plugin.economyLock) {
            for (var entry : plugin.economyCounts.entrySet()) {
                EconomyKey key = entry.getKey();
                if (!uuid.equals(key.uuid()) || !contractId.equals(key.contract())) continue;
                EconomyCount c = entry.getValue();
                if (secondary) {
                    if ("starter_iron".equals(kind)) total += c.smelted;
                } else {
                    total += switch (kind) {
                        case "hunting" -> c.kills;
                        case "fishing" -> c.fish;
                        case "farming" -> c.crops;
                        case "mining" -> c.mined;
                        case "lumberjack" -> c.wood;
                        case "smelting" -> c.smeltedAny;
                        case "ranching" -> c.ranching;
                        case "starter_iron" -> c.mined;
                        case "starter_wood" -> c.wood;
                        case "starter_bed" -> c.beds;
                        case "starter_private" -> c.privates;
                        default -> c.starterProgress;
                    };
                }
            }
        }
        return total;
    }

    String formatQuestDisplayName(String kind, boolean en) {
        if (kind == null) return en ? "Quest" : "Квест";
        var starterMatch = QuestRules.starterByKind(kind);
        if (starterMatch != null) {
            return starterMatch.title(en);
        }
        return switch (kind) {
            case "hunting" -> en ? "Hunting" : "Охота";
            case "fishing" -> en ? "Fishing" : "Рыбалка";
            case "farming" -> en ? "Farming" : "Фермерство";
            case "mining" -> en ? "Mining" : "Шахтёрство";
            case "lumberjack" -> en ? "Lumberjack" : "Лесоруб";
            case "smelting" -> en ? "Smelting" : "Плавка";
            case "ranching" -> en ? "Ranching" : "Животноводство";
            default -> kind;
        };
    }

    String formatActiveQuestHud(Player player, boolean en, int maxTitleLen) {
        if (player == null) return null;
        UUID uuid = player.getUniqueId();
        var contract = plugin.contracts.get(uuid);
        if (contract == null || !contract.has("status") || !"active".equals(contract.get("status").getAsString())) {
            return null;
        }
        if (contract.has("expires") && System.currentTimeMillis() / 1000L >= contract.get("expires").getAsLong()) {
            return null;
        }
        String kind = contract.has("kind") ? contract.get("kind").getAsString() : "hunting";
        String id = contract.has("id") ? contract.get("id").getAsString() : "";
        long target = contract.has("target") ? contract.get("target").getAsLong() : 1L;
        long baseProg = contract.has("progress") ? contract.get("progress").getAsLong() : 0L;
        long prog = Math.min(target, baseProg + getPendingQuestDelta(uuid, id, kind, false));
        boolean ready = prog >= target;
        String title = formatQuestDisplayName(kind, en).replace("<", "").replace(">", "");
        if (title.length() > maxTitleLen) {
            title = title.substring(0, Math.max(1, maxTitleLen - 1)) + "…";
        }
        if ("starter_iron".equals(kind)) {
            long baseSec = contract.has("secondary_progress") ? contract.get("secondary_progress").getAsLong() : 0L;
            long sec = Math.min(target, baseSec + getPendingQuestDelta(uuid, id, kind, true));
            ready = prog >= target && sec >= target;
            if (ready) {
                return "<color:#fde047>" + title + "</color> <color:#4ade80><bold>" + (en ? "✔ Ready!" : "✔ Готов!") + "</bold></color>";
            }
            return "<color:#bae6fd>" + title + "</color> <color:#475569>·</color> <color:#fde047><bold>" + prog + "/" + target + " · " + sec + "/" + target + "</bold></color>";
        }
        if (ready) {
            return "<color:#fde047>" + title + "</color> <color:#4ade80><bold>" + (en ? "✔ Ready!" : "✔ Готов!") + "</bold></color>";
        }
        return "<color:#bae6fd>" + title + "</color> <color:#475569>·</color> <color:#fde047><bold>" + prog + "/" + target + "</bold></color>";
    }

    void checkAndNotifyQuestReady(Player player) {
        if (player == null || !player.isOnline()) return;
        UUID uuid = player.getUniqueId();
        var contract = plugin.contracts.get(uuid);
        if (contract == null || !contract.has("status") || !"active".equals(contract.get("status").getAsString())) {
            return;
        }
        if (contract.has("expires") && System.currentTimeMillis() / 1000L >= contract.get("expires").getAsLong()) {
            return;
        }
        String kind = contract.has("kind") ? contract.get("kind").getAsString() : "hunting";
        String id = contract.has("id") ? contract.get("id").getAsString() : "";
        long target = contract.has("target") ? contract.get("target").getAsLong() : 1L;
        long prog = (contract.has("progress") ? contract.get("progress").getAsLong() : 0L)
            + getPendingQuestDelta(uuid, id, kind, false);
        boolean ready = prog >= target;
        if ("starter_iron".equals(kind)) {
            long sec = (contract.has("secondary_progress") ? contract.get("secondary_progress").getAsLong() : 0L)
                + getPendingQuestDelta(uuid, id, kind, true);
            ready = ready && sec >= target;
        }
        if (!ready) {
            boolean en = plugin.languages.isEnglish(player);
            String title = formatQuestDisplayName(kind, en);
            String msg;
            if ("starter_iron".equals(kind)) {
                long sec = (contract.has("secondary_progress") ? contract.get("secondary_progress").getAsLong() : 0L)
                    + getPendingQuestDelta(uuid, id, kind, true);
                msg = en
                    ? "§e[Quest] §f" + title + ": §a" + Math.min(prog, target) + "/" + target + " §7| §b" + Math.min(sec, target) + "/" + target
                    : "§e[Квест] §f" + title + ": §a" + Math.min(prog, target) + "/" + target + " §7| §b" + Math.min(sec, target) + "/" + target;
            } else {
                long reward = contract.has("reward_coins") ? contract.get("reward_coins").getAsLong() : 0L;
                String rewSuffix = reward > 0 ? (" §6+" + reward + (en ? "c" : "м")) : "";
                msg = en
                    ? "§e[Quest] §f" + title + ": §a" + Math.min(prog, target) + "/" + target + rewSuffix
                    : "§e[Квест] §f" + title + ": §a" + Math.min(prog, target) + "/" + target + rewSuffix;
            }
            plugin.hud.sendHudActionBar(player, AB_PRIO_INFO, 2500L, msg);
            return;
        }

        if (questReadyNotified.add(uuid + ":" + id)) {
            boolean en = plugin.languages.isEnglish(player);
            String title = formatQuestDisplayName(kind, en);
            plugin.hud.sendHudActionBar(player, LinkBridgePlugin.AB_PRIO_DENY, 3500L, en
                ? "§a✔ Completed: §e" + title + " §7— delivering reward..."
                : "§a✔ Выполнен: §e" + title + " §7— начисляем награду...");
            player.playSound(player.getLocation(), Sound.ENTITY_PLAYER_LEVELUP, 0.9f, 1.3f);
            plugin.getServer().getScheduler().runTaskAsynchronously(plugin, () -> {
                plugin.economy.flushEconomy(plugin.requestTimeout);
            });
        }
    }

    private void autoAcceptAvailableQuestAsync(Player player) {
        if (player == null || !player.isOnline() || !plugin.isAuthenticated(player)) return;
        UUID uuid = player.getUniqueId();
        if (!plugin.autoQuestInFlight.add(uuid)) return;

        String username = player.getName();
        plugin.getServer().getScheduler().runTaskAsynchronously(plugin, () -> {
            try {
                plugin.economy.flushEconomy(plugin.requestTimeout);
                var ovBody = new com.google.gson.JsonObject();
                ovBody.addProperty("uuid", uuid.toString());
                ovBody.addProperty("username", username);
                var ovResp = plugin.post(plugin.internalBase + "/economy/quests/overview", ovBody.toString(), plugin.requestTimeout);
                if (ovResp == null || ovResp.statusCode() != 200) return;
                var overview = com.google.gson.JsonParser.parseString(ovResp.body()).getAsJsonObject();
                if (overview.has("active_contract") && !overview.get("active_contract").isJsonNull()) {
                    var active = overview.getAsJsonObject("active_contract");
                    if (active.has("status") && "active".equals(active.get("status").getAsString())) {
                        remember(uuid, active);
                        return;
                    }
                }
                boolean starterCompleted = overview.has("starter_completed") && overview.get("starter_completed").getAsBoolean();
                if (starterCompleted) return;
                int starterStep = overview.has("starter_step") ? overview.get("starter_step").getAsInt() : 1;
                if (starterStep < 1 || starterStep > QuestRules.STARTER_QUESTS.size()) return;
                String nextKind = QuestRules.STARTER_QUESTS.get(starterStep - 1).kind();

                var startBody = new com.google.gson.JsonObject();
                startBody.addProperty("uuid", uuid.toString());
                startBody.addProperty("username", username);
                startBody.addProperty("start", true);
                startBody.addProperty("kind", nextKind);
                var startResp = plugin.post(plugin.economyBase + "/contract", startBody.toString(), plugin.requestTimeout);
                if (startResp == null || startResp.statusCode() != 200) return;
                var contractJson = com.google.gson.JsonParser.parseString(startResp.body()).getAsJsonObject();
                remember(uuid, contractJson);
                String acceptedKind = contractJson.has("kind") ? contractJson.get("kind").getAsString() : nextKind;
                int target = contractJson.has("target") ? contractJson.get("target").getAsInt() : 1;
                long reward = contractJson.has("reward") ? contractJson.get("reward").getAsLong() : 0L;
                plugin.getServer().getScheduler().runTask(plugin, () -> {
                    if (!player.isOnline() || !plugin.isAuthenticated(player)) return;
                    boolean en = plugin.languages.isEnglish(player);
                    String title = formatQuestDisplayName(acceptedKind, en);
                    player.playSound(player.getLocation(), Sound.UI_TOAST_CHALLENGE_COMPLETE, 0.8f, 1.2f);
                    player.sendMessage(en
                        ? "§8[§6Quests§8] §aAuto-accepted starter quest: §f" + title + " §7(Target: §e" + target + "§7, Reward: §6" + reward + " coins§7)"
                        : "§8[§6Квесты§8] §aАвтоматически принят стартовый квест: §f" + title + " §7(Цель: §e" + target + "§7, Награда: §6" + reward + " монет§7)");
                });
            } catch (Exception ignored) {
            } finally {
                plugin.autoQuestInFlight.remove(uuid);
            }
        });
    }
    void queryContract(Player player, boolean start, boolean announceResult) {queryContract(player,start,announceResult,"hunting");}
    void queryContract(Player player, boolean start, boolean announceResult,String kind) {
        UUID uuid=player.getUniqueId(); String username=player.getName();
        boolean en = plugin.languages.isEnglish(player);
        plugin.getServer().getScheduler().runTaskAsynchronously(plugin,() -> {
            String message;
            if (!plugin.economy.flushEconomy(plugin.requestTimeout)) {
                message = en
                    ? "[Quests] Cannot sync activity. Try /quests again."
                    : "§c[Квесты] Не удалось синхронизировать прогресс. Повторите /quests позже.";
            } else {
                var body=new com.google.gson.JsonObject(); body.addProperty("uuid",uuid.toString()); body.addProperty("username",username);body.addProperty("start",start);body.addProperty("kind",kind);
                var response=plugin.post(plugin.economyBase+"/contract",body.toString(),plugin.requestTimeout);
                if(response==null) {
                    message = en ? "[Quests] The panel is unavailable. Try again." : "§c[Квесты] Сервер панели недоступен. Попробуйте чуть позже.";
                } else if(response.statusCode()==429) {
                    message = en ? "[Quests] Daily limit reached: two contracts per UTC day." : "§e[Квесты] Дневной лимит исчерпан: не более 2 контрактов в сутки (UTC).";
                } else if(response.statusCode()==402) {
                    message = en
                        ? "[Quests] No funded coin reward is available. Coin shares renew at UTC midnight after observed activity; your existing coins are unchanged."
                        : "§e[Квесты] Сейчас нет доступного фонда монет. Новые награды обновляются в 00:00 UTC; ваш баланс не изменился.";
                } else if(response.statusCode()!=200) {
                    message = en ? "[Quests] Cannot load your contract. Try again." : "§c[Квесты] Не удалось загрузить контракт. Повторите попытку.";
                } else {
                    try {
                        var json=com.google.gson.JsonParser.parseString(response.body());
                        if(json.isJsonNull()) {
                            plugin.contracts.remove(uuid);
                            autoAcceptAvailableQuestAsync(player);
                            message = en
                                ? "[Quests] Use /quests to open the Quests Board and begin your Starter Journey."
                                : "§b[Квесты] §7Откройте доску квестов через §f/quests§7, чтобы начать путь новичка!";
                        } else {
                            var contract=json.getAsJsonObject(); remember(uuid,contract);
                            if (!contract.has("status") || !"active".equals(contract.get("status").getAsString())) {
                                autoAcceptAvailableQuestAsync(player);
                            } else {
                                plugin.getServer().getScheduler().runTask(plugin, () -> checkAndNotifyQuestReady(player));
                            }
                            String objective=contract.has("kind")?contract.get("kind").getAsString():"hunting";
                            int progress=contract.get("progress").getAsInt(),target=contract.get("target").getAsInt();
                            var starterMatch = QuestRules.starterByKind(objective);
                            String goal = ifStarterGoal(objective, starterMatch, progress, target, contract, en);
                            String legacy="";
                            if(contract.has("iron") && (contract.get("iron").getAsInt()>0||contract.get("bread").getAsInt()>0||contract.get("xp").getAsInt()>0)) {
                                legacy = en
                                    ? "; existing promised items: "+contract.get("iron")+" iron, "+contract.get("bread")+" bread, "+contract.get("xp")+" XP"
                                    : "; предметы в награду: "+contract.get("iron")+" железа, "+contract.get("bread")+" хлеба, "+contract.get("xp")+" опыта";
                            }
                            String rawStatus = contract.get("status").getAsString();
                            String statusLabel = en
                                ? (rawStatus.equals("paid") ? "completed" : rawStatus)
                                : switch (rawStatus) {
                                    case "paid" -> "выполнен";
                                    case "active" -> "активен";
                                    case "expired" -> "истёк";
                                    default -> rawStatus;
                                };
                            message = en
                                ? "[Quests] "+statusLabel+": "+goal+". Reward: "+contract.get("reward").getAsLong()+" coins"+legacy+". Two contracts per UTC day; 24-hour expiry. Use /quests (visual GUI) or /quests start [hunting|fishing|farming|mining|lumberjack|smelting|ranching]."
                                : "§b[Квесты] §7Статус — §f"+statusLabel+"§7: "+goal+". Награда: §6"+contract.get("reward").getAsLong()+" монет"+legacy+"§7. Доступно 2 контракта в сутки (срок 24 ч). Меню: §f/quests§7.";
                        }
                    }catch(Exception error) {message = en ? "[Quests] Could not read the contract. Try again." : "§c[Квесты] Ошибка чтения контракта. Попробуйте снова.";}
                }
            }
            if(announceResult) {
                String result=message;
                try {plugin.getServer().getScheduler().runTask(plugin,() -> {if(player.isOnline() && plugin.isAuthenticated(player))player.sendMessage(result);});}catch(Exception ignored){}
            }
        });
    }

    private String ifStarterGoal(String objective, QuestRules.StarterQuest starterMatch, int progress, int target, com.google.gson.JsonObject contract) {
        return ifStarterGoal(objective, starterMatch, progress, target, contract, true);
    }

    private String ifStarterGoal(String objective, QuestRules.StarterQuest starterMatch, int progress, int target, com.google.gson.JsonObject contract, boolean en) {
        if ("starter_iron".equals(objective)) {
            return en
                ? "Mine iron ore: " + progress + "/" + target + "; smelt/extract iron ingots: " + contract.get("secondary_progress").getAsInt() + "/" + target
                : "Добыть железной руды: " + progress + "/" + target + "; выплавить слитков: " + contract.get("secondary_progress").getAsInt() + "/" + target;
        }
        if (starterMatch != null) {
            return starterMatch.desc(en) + ": " + progress + "/" + target;
        }
        if (!en) {
            return switch (objective) {
                case "fishing" -> "Поймать рыбу удочкой: " + progress + "/" + target;
                case "farming" -> "Собрать спелый урожай: " + progress + "/" + target;
                case "mining" -> "Добыть природные руды: " + progress + "/" + target;
                case "lumberjack" -> "Срубить природные брёвна: " + progress + "/" + target;
                case "smelting" -> "Переплавить руду или еду в печи: " + progress + "/" + target;
                case "ranching" -> "Развести, постричь или приручить животных: " + progress + "/" + target;
                default -> "Природные враждебные мобы: " + progress + "/" + target;
            };
        }
        return switch (objective) {
            case "fishing" -> "Catch fish with a rod: " + progress + "/" + target;
            case "farming" -> "Harvest mature wheat, carrots, potatoes or beetroot: " + progress + "/" + target;
            case "mining" -> "Mine natural underground ores: " + progress + "/" + target;
            case "lumberjack" -> "Chop natural wood logs: " + progress + "/" + target;
            case "smelting" -> "Smelt ores, glass, or cook food in a furnace: " + progress + "/" + target;
            case "ranching" -> "Breed, shear, or tame animals: " + progress + "/" + target;
            default -> "Natural hostile mobs: " + progress + "/" + target;
        };
    }

    static String formatQuestProgressBar(int current, int max, int barLength) {
        if (max <= 0) return "§8[§a" + "█".repeat(barLength) + "§8]";
        int filled = Math.min(barLength, Math.max(0, (int) Math.round(((double) current / max) * barLength)));
        int empty = barLength - filled;
        return "§8[§a" + "█".repeat(filled) + "§7" + "░".repeat(empty) + "§8]";
    }

    static String formatQuestExpiry(long expirySeconds) {
        return formatQuestExpiry(expirySeconds, true);
    }

    static String formatQuestExpiry(long expirySeconds, boolean en) {
        long remaining = Math.max(0, expirySeconds - (System.currentTimeMillis() / 1000));
        long hours = remaining / 3600;
        long minutes = (remaining % 3600) / 60;
        return en ? (hours + "h " + minutes + "m") : (hours + "ч " + minutes + "м");
    }

    private void openQuestsGui(Player player) {
        openQuestsGui(player, 0);
    }

    void openQuestsGui(Player player, int requestedChapter) {
        UUID uuid = player.getUniqueId();
        String username = player.getName();
        plugin.hud.notice(player, plugin.languages.tr(player, "§b[Квесты] §7Загружаем доску квестов...", "[Quests] Loading quest board..."));
        plugin.getServer().getScheduler().runTaskAsynchronously(plugin, () -> {
            plugin.economy.flushEconomy(plugin.requestTimeout);
            String url = plugin.internalBase + "/economy/quests/overview";
            var body = new com.google.gson.JsonObject();
            body.addProperty("uuid", uuid.toString());
            body.addProperty("username", username);
            var response = plugin.post(url, body.toString(), plugin.requestTimeout);
            if (response == null || response.statusCode() != 200) {
                plugin.getServer().getScheduler().runTask(plugin, () -> {
                    if (player.isOnline() && plugin.isAuthenticated(player)) {
                        plugin.hud.notice(player, plugin.languages.tr(player,
                            "§c[Квесты] Доска квестов временно недоступна. Попробуйте снова.",
                            "[Quests] The quest board is unavailable. Please try again."));
                    }
                });
                return;
            }
            try {
                var overview = com.google.gson.JsonParser.parseString(response.body()).getAsJsonObject();
                plugin.getServer().getScheduler().runTask(plugin, () -> {
                    if (!player.isOnline() || !plugin.isAuthenticated(player)) return;
                    buildAndOpenQuestsInventory(player, overview, requestedChapter);
                });
            } catch (Exception ex) {
                plugin.getLogger().warning("Failed to parse quests overview: " + ex);
            }
        });
    }

    private void startContractFromGui(Player player, String kind) {
        UUID uuid = player.getUniqueId();
        String username = player.getName();
        plugin.hud.notice(player, plugin.languages.tr(player, "§b[Квесты] §7Активируем контракт: " + kind + "...", "[Quests] Starting contract: " + kind + "..."));
        plugin.getServer().getScheduler().runTaskAsynchronously(plugin, () -> {
            plugin.economy.flushEconomy(plugin.requestTimeout);
            var body = new com.google.gson.JsonObject();
            body.addProperty("uuid", uuid.toString());
            body.addProperty("username", username);
            body.addProperty("start", true);
            body.addProperty("kind", kind);
            var response = plugin.post(plugin.economyBase + "/contract", body.toString(), plugin.requestTimeout);
            plugin.getServer().getScheduler().runTask(plugin, () -> {
                if (!player.isOnline() || !plugin.isAuthenticated(player)) return;
                boolean en = plugin.languages.isEnglish(player);
                if (response == null) {
                    plugin.hud.notice(player, en ? "[Quests] The panel is unavailable. Try again." : "§c[Квесты] Сайт временно недоступен. Попробуйте снова.");
                    player.playSound(player.getLocation(), Sound.ENTITY_VILLAGER_NO, 1.0f, 1.0f);
                } else if (response.statusCode() == 429) {
                    plugin.hud.notice(player, en ? "[Quests] Daily limit reached: two contracts per UTC day." : "§e[Квесты] Дневной лимит исчерпан: 2 контракта в сутки (UTC).");
                    player.playSound(player.getLocation(), Sound.ENTITY_VILLAGER_NO, 1.0f, 1.0f);
                } else if (response.statusCode() == 402) {
                    plugin.hud.notice(player, en ? "[Quests] No coins left for quests today. New ones at 00:00 UTC." : "§e[Квесты] Фонд монет на сегодня пуст. Обновление в 00:00 UTC.");
                    player.playSound(player.getLocation(), Sound.ENTITY_VILLAGER_NO, 1.0f, 1.0f);
                } else if (response.statusCode() != 200) {
                    plugin.hud.notice(player, en ? "[Quests] Cannot start this contract. Try again." : "§c[Квесты] Не удалось взять этот контракт. Попробуйте снова.");
                    player.playSound(player.getLocation(), Sound.ENTITY_VILLAGER_NO, 1.0f, 1.0f);
                } else {
                    try {
                        var json = com.google.gson.JsonParser.parseString(response.body()).getAsJsonObject();
                        remember(uuid, json);
                        String startedKind = json.has("kind") ? json.get("kind").getAsString() : kind;
                        int target = json.get("target").getAsInt();
                        long reward = json.get("reward").getAsLong();
                        player.playSound(player.getLocation(), Sound.UI_TOAST_CHALLENGE_COMPLETE, 0.9f, 1.2f);
                        player.playSound(player.getLocation(), Sound.ENTITY_PLAYER_LEVELUP, 0.7f, 1.4f);
                        var starterMatch = QuestRules.starterByKind(startedKind);
                        String kindName = starterMatch != null
                            ? (en ? "Starter " : "Этап ") + starterMatch.stage() + ": " + starterMatch.title(en)
                            : switch (startedKind) {
                                case "hunting" -> en ? "Hunting" : "Охота";
                                case "fishing" -> en ? "Fishing" : "Рыбалка";
                                case "farming" -> en ? "Farming" : "Фермерство";
                                case "mining" -> en ? "Mining" : "Шахтёрство";
                                case "lumberjack" -> en ? "Lumberjack" : "Лесоруб";
                                case "smelting" -> en ? "Smelting" : "Плавка";
                                case "ranching" -> en ? "Ranching" : "Животноводство";
                                default -> startedKind;
                            };
                        player.sendMessage(en
                            ? "§8[§6Quests§8] §aAccepted §f" + kindName + " §aContract! §7Target: §e" + target + " §7| Reward: §6" + reward + " coins"
                            : "§8[§6Квесты§8] §aКонтракт принят: §f" + kindName + "§a! §7Цель: §e" + target + " §7| Награда: §6" + reward + " монет");
                        openQuestsGui(player, 0);
                    } catch (Exception ex) {
                        player.sendMessage(en ? "[Quests] Contract started!" : "§a[Квесты] Контракт взят!");
                    }
                }
            });
        });
    }

    private void buildAndOpenQuestsInventory(Player player, com.google.gson.JsonObject overview, int requestedChapter) {
        boolean en = plugin.languages.isEnglish(player);
        int totalStarter = QuestRules.STARTER_QUESTS.size();
        boolean starterCompleted = overview.has("starter_completed") && overview.get("starter_completed").getAsBoolean();
        int starterStep = overview.has("starter_step") ? overview.get("starter_step").getAsInt() : (starterCompleted ? totalStarter + 1 : 1);
        int defaultChapter = starterCompleted ? 1 : Math.min(QuestRules.CHAPTER_TITLES.size(), Math.max(1, ((starterStep - 1) / 6) + 1));
        int chapter = (requestedChapter >= 1 && requestedChapter <= QuestRules.CHAPTER_TITLES.size()) ? requestedChapter : defaultChapter;

        QuestHolder holder = new QuestHolder(54, en ? ("§8Quests Board §7(Ch. " + chapter + "/6)") : ("§8Доска квестов §7(Гл. " + chapter + "/6)"), overview, chapter);
        org.bukkit.inventory.Inventory inv = holder.getInventory();

        int completedToday = overview.has("daily_completed_today") ? overview.get("daily_completed_today").getAsInt() : 0;
        int dailyLimit = overview.has("daily_limit") ? overview.get("daily_limit").getAsInt() : 2;
        long coins = overview.has("coins") ? overview.get("coins").getAsLong() : 0;
        long reward = overview.has("reward") ? overview.get("reward").getAsLong() : 0;
        long baseReward = overview.has("base_reward") ? overview.get("base_reward").getAsLong() : reward;
        int huntingTarget = overview.has("hunting_target") ? overview.get("hunting_target").getAsInt() : 10;
        int fishingTarget = overview.has("fishing_target") ? overview.get("fishing_target").getAsInt() : 5;
        int farmingTarget = overview.has("farming_target") ? overview.get("farming_target").getAsInt() : 16;
        int miningTarget = overview.has("mining_target") ? overview.get("mining_target").getAsInt() : 12;
        int lumberjackTarget = overview.has("lumberjack_target") ? overview.get("lumberjack_target").getAsInt() : 20;
        int smeltingTarget = overview.has("smelting_target") ? overview.get("smelting_target").getAsInt() : 16;
        int ranchingTarget = overview.has("ranching_target") ? overview.get("ranching_target").getAsInt() : 6;

        com.google.gson.JsonObject active = overview.has("active_contract") && !overview.get("active_contract").isJsonNull()
            ? overview.getAsJsonObject("active_contract") : null;
        if (active != null) {
            remember(player.getUniqueId(), active);
        } else {
            plugin.contracts.remove(player.getUniqueId());
        }

        ItemStack border = new ItemStack(Material.GRAY_STAINED_GLASS_PANE);
        ItemMeta bm = border.getItemMeta();
        if (bm != null) {
            bm.displayName(net.kyori.adventure.text.Component.text("§7 "));
            border.setItemMeta(bm);
        }
        for (int i = 0; i < 54; i++) {
            inv.setItem(i, border.clone());
        }

        // Slot 4: Player Stats
        ItemStack stats = new ItemStack(Material.NETHER_STAR);
        ItemMeta sm = stats.getItemMeta();
        if (sm != null) {
            sm.displayName(net.kyori.adventure.text.Component.text(en ? "§e§l📜 Quests & Economy Status" : "§e§l📜 Статус квестов и экономики"));
            List<net.kyori.adventure.text.Component> lore = new ArrayList<>();
            lore.add(net.kyori.adventure.text.Component.text((en ? "§7Player: §f" : "§7Игрок: §f") + player.getName()));
            lore.add(net.kyori.adventure.text.Component.text(en
                ? String.format(Locale.ROOT, "§7Coin Balance: §6%,d coins", coins)
                : String.format(Locale.ROOT, "§7Баланс: §6%,d монет", coins)));
            lore.add(net.kyori.adventure.text.Component.text(en
                ? "§7Starter Journey: " + (starterCompleted ? "§a✔ Completed (" + totalStarter + "/" + totalStarter + ")" : "§e⭐ Stage " + starterStep + " of " + totalStarter)
                : "§7Путь новичка: " + (starterCompleted ? "§a✔ Пройден (" + totalStarter + "/" + totalStarter + ")" : "§e⭐ Этап " + starterStep + " из " + totalStarter)));
            lore.add(net.kyori.adventure.text.Component.text((en ? "§7Viewing Chapter: §b" : "§7Глава: §b") + QuestRules.chapterTitle(chapter - 1, en)));
            lore.add(net.kyori.adventure.text.Component.text(en
                ? "§7Daily Contracts Completed: §b" + completedToday + "/" + dailyLimit + " §7Today"
                : "§7Контрактов сегодня: §b" + completedToday + "/" + dailyLimit));
            lore.add(net.kyori.adventure.text.Component.text(en
                ? "§7Funded Daily Reward: §6" + reward + " coins" + (reward < baseReward ? " §8(Base: " + baseReward + ")" : "")
                : "§7Дневная награда: §6" + reward + " монет" + (reward < baseReward ? " §8(База: " + baseReward + ")" : "")));
            lore.add(net.kyori.adventure.text.Component.text("§8--------------------------------"));
            if (active != null && "active".equals(active.get("status").getAsString())) {
                String activeKind = active.get("kind").getAsString();
                var activeStarter = QuestRules.starterByKind(activeKind);
                String activeLabel = activeStarter != null
                    ? ((en ? "Stage " : "Этап ") + activeStarter.stage() + ": " + activeStarter.title(en))
                    : activeKind;
                lore.add(net.kyori.adventure.text.Component.text((en ? "§a▶ Active Quest: §e" : "§a▶ Активный квест: §e") + activeLabel));
            } else {
                lore.add(net.kyori.adventure.text.Component.text(en ? "§eClick an available contract to begin!" : "§eНажмите на доступный квест, чтобы начать!"));
            }
            sm.lore(lore);
            stats.setItemMeta(sm);
        }
        inv.setItem(4, stats);

        // Row 1: Chapter Pagination (Slots 9..17)
        if (chapter > 1) {
            inv.setItem(9, createChapterPageButton(false, chapter - 1, en));
        }
        int startStage = (chapter - 1) * 6 + 1;
        for (int offset = 0; offset < 6; offset++) {
            var sq = QuestRules.starterByStage(startStage + offset);
            if (sq != null) {
                Material icon = Material.matchMaterial(sq.iconName());
                if (icon == null) icon = Material.OAK_LOG;
                inv.setItem(10 + offset, createStarterStageItem(sq.stage(), sq.kind(), sq.title(en), sq.desc(en), sq.target(), sq.reward(), icon, active, starterStep, starterCompleted, en));
            }
        }
        if (chapter < QuestRules.CHAPTER_TITLES.size()) {
            inv.setItem(17, createChapterPageButton(true, chapter + 1, en));
        }

        // Row 2 (Slot 22): Chapter Indicator
        ItemStack chapterBanner = new ItemStack(Material.WRITABLE_BOOK);
        ItemMeta chm = chapterBanner.getItemMeta();
        if (chm != null) {
            chm.displayName(net.kyori.adventure.text.Component.text(en
                ? "§6§lChapter " + chapter + " of 6: §e" + QuestRules.chapterTitle(chapter - 1, true)
                : "§6§lГлава " + chapter + " из 6: §e" + QuestRules.chapterTitle(chapter - 1, false)));
            int doneInChapter = starterCompleted ? 6 : Math.max(0, Math.min(6, starterStep - startStage));
            chm.lore(List.of(
                net.kyori.adventure.text.Component.text((en ? "§7Stages in Chapter: §e" : "§7Этапы в главе: §e") + startStage + " – " + (startStage + 5)),
                net.kyori.adventure.text.Component.text((en ? "§7Chapter Progress: " : "§7Прогресс главы: ") + formatQuestProgressBar(doneInChapter, 6, 12) + " §a" + doneInChapter + "/6"),
                net.kyori.adventure.text.Component.text(en ? "§7Use the arrows on the sides to browse chapters." : "§7Листайте главы стрелками по бокам.")
            ));
            chapterBanner.setItemMeta(chm);
        }
        inv.setItem(22, chapterBanner);

        // Row 3: 7 Daily Contracts Board (Slots 28..34)
        if (!starterCompleted) {
            inv.setItem(28, createLockedContractItem(en ? "Hunting" : "Охота", huntingTarget, reward, Material.DIAMOND_SWORD, en));
            inv.setItem(29, createLockedContractItem(en ? "Fishing" : "Рыбалка", fishingTarget, reward, Material.FISHING_ROD, en));
            inv.setItem(30, createLockedContractItem(en ? "Farming" : "Фермерство", farmingTarget, reward, Material.GOLDEN_HOE, en));
            inv.setItem(31, createLockedContractItem(en ? "Mining" : "Шахтёрство", miningTarget, reward, Material.DIAMOND_PICKAXE, en));
            inv.setItem(32, createLockedContractItem(en ? "Lumberjack" : "Лесоруб", lumberjackTarget, reward, Material.IRON_AXE, en));
            inv.setItem(33, createLockedContractItem(en ? "Smelting" : "Плавка", smeltingTarget, reward, Material.FURNACE, en));
            inv.setItem(34, createLockedContractItem(en ? "Ranching" : "Животноводство", ranchingTarget, reward, Material.SHEARS, en));
        } else {
            inv.setItem(28, createDailyContractItem("hunting", en ? "🏹 Hunting Contract" : "🏹 Контракт: Охота", en ? "Track down and slay natural hostile monsters." : "Выслеживайте и убивайте природных враждебных мобов.", huntingTarget, reward, Material.DIAMOND_SWORD, active, completedToday >= dailyLimit, en));
            inv.setItem(29, createDailyContractItem("fishing", en ? "🎣 Fishing Contract" : "🎣 Контракт: Рыбалка", en ? "Cast your line and catch fish from rivers and seas." : "Закиньте удочку и поймайте рыбу в водоёмах.", fishingTarget, reward, Material.FISHING_ROD, active, completedToday >= dailyLimit, en));
            inv.setItem(30, createDailyContractItem("farming", en ? "🌾 Farming Contract" : "🌾 Контракт: Фермерство", en ? "Harvest mature wheat, carrots, potatoes, or beetroots." : "Соберите спелую пшеницу, морковь, картофель или свёклу.", farmingTarget, reward, Material.GOLDEN_HOE, active, completedToday >= dailyLimit, en));
            inv.setItem(31, createDailyContractItem("mining", en ? "⛏ Mining Contract" : "⛏ Контракт: Шахтёрство", en ? "Delve deep underground and mine natural ores." : "Спуститесь под землю и добудьте природные руды.", miningTarget, reward, Material.DIAMOND_PICKAXE, active, completedToday >= dailyLimit, en));
            inv.setItem(32, createDailyContractItem("lumberjack", en ? "🪓 Lumberjack Contract" : "🪓 Контракт: Лесоруб", en ? "Chop down natural forest logs and timber." : "Срубите природные стволы деревьев в лесу.", lumberjackTarget, reward, Material.IRON_AXE, active, completedToday >= dailyLimit, en));
            inv.setItem(33, createDailyContractItem("smelting", en ? "🔥 Smelting Contract" : "🔥 Контракт: Плавка", en ? "Smelt ores, glass, or cook food in a furnace." : "Переплавляйте руду, стекло или готовьте еду в печи.", smeltingTarget, reward, Material.FURNACE, active, completedToday >= dailyLimit, en));
            inv.setItem(34, createDailyContractItem("ranching", en ? "🐑 Ranching Contract" : "🐑 Контракт: Животноводство", en ? "Breed livestock, shear sheep, or tame companions." : "Разводите скот, стригите овец или приручайте питомцев.", ranchingTarget, reward, Material.SHEARS, active, completedToday >= dailyLimit, en));
        }

        // Slot 47: Refresh
        ItemStack refresh = new ItemStack(Material.CLOCK);
        ItemMeta rm = refresh.getItemMeta();
        if (rm != null) {
            rm.displayName(net.kyori.adventure.text.Component.text(en ? "§e§l⏱ Refresh Quests" : "§e§l⏱ Обновить квесты"));
            rm.lore(en
                ? List.of(
                    net.kyori.adventure.text.Component.text("§7Click to update live quest progress"),
                    net.kyori.adventure.text.Component.text("§7and synchronize counters with the server.")
                )
                : List.of(
                    net.kyori.adventure.text.Component.text("§7Нажмите, чтобы обновить текущий прогресс"),
                    net.kyori.adventure.text.Component.text("§7и синхронизировать счётчики с сервером.")
                ));
            refresh.setItemMeta(rm);
        }
        inv.setItem(47, refresh);

        // Slot 49: Active Tracker Compass
        ItemStack tracker = new ItemStack(Material.COMPASS);
        ItemMeta tm = tracker.getItemMeta();
        if (tm != null) {
            if (active != null && "active".equals(active.get("status").getAsString())) {
                String activeKind = active.get("kind").getAsString();
                int prog = active.get("progress").getAsInt();
                int tgt = active.get("target").getAsInt();
                var activeStarter = QuestRules.starterByKind(activeKind);
                tm.displayName(net.kyori.adventure.text.Component.text(en ? "§e§l🧭 Active Objective Tracker" : "§e§l🧭 Трекер текущей цели"));
                List<net.kyori.adventure.text.Component> tlore = new ArrayList<>();
                tlore.add(net.kyori.adventure.text.Component.text((en ? "§7Objective: §f" : "§7Цель: §f") + (activeStarter != null ? ((en ? "Stage " : "Этап ") + activeStarter.stage() + ": " + activeStarter.title(en)) : activeKind.toUpperCase(Locale.ROOT))));
                if ("starter_iron".equals(activeKind)) {
                    int mined = prog;
                    int smelted = active.get("secondary_progress").getAsInt();
                    tlore.add(net.kyori.adventure.text.Component.text((en ? "§f • Mine Iron Ore: §e" : "§f • Железная руда: §e") + mined + "/" + tgt));
                    tlore.add(net.kyori.adventure.text.Component.text((en ? "§f • Smelt Iron Ingots: §e" : "§f • Выплавлено слитков: §e") + smelted + "/" + tgt));
                    int total = mined + smelted;
                    int max = tgt * 2;
                    int pct = max > 0 ? (int) Math.round(((double) total / max) * 100) : 0;
                    tlore.add(net.kyori.adventure.text.Component.text((en ? "§7Progress: §e" : "§7Прогресс: §e") + total + "/" + max + " (" + pct + "%)"));
                    tlore.add(net.kyori.adventure.text.Component.text((en ? "§7Bar: " : "§7Шкала: ") + formatQuestProgressBar(total, max, 14)));
                } else {
                    int pct = tgt > 0 ? (int) Math.round(((double) prog / tgt) * 100) : 0;
                    tlore.add(net.kyori.adventure.text.Component.text((en ? "§7Progress: §e" : "§7Прогресс: §e") + prog + "/" + tgt + " (" + pct + "%)"));
                    tlore.add(net.kyori.adventure.text.Component.text((en ? "§7Bar: " : "§7Шкала: ") + formatQuestProgressBar(prog, tgt, 14)));
                }
                if (active.has("expires")) {
                    if (activeKind.startsWith("starter_")) {
                        tlore.add(net.kyori.adventure.text.Component.text(en ? "§7Time Limit: §aNo expiration" : "§7Срок: §aБез ограничения"));
                    } else {
                        tlore.add(net.kyori.adventure.text.Component.text((en ? "§7Time Remaining: §e" : "§7Осталось: §e") + formatQuestExpiry(active.get("expires").getAsLong(), en)));
                    }
                }
                tm.lore(tlore);
                tm.addEnchant(Enchantment.LURE, 1, true);
                tm.addItemFlags(ItemFlag.HIDE_ENCHANTS);
            } else {
                tm.displayName(net.kyori.adventure.text.Component.text(en ? "§7🧭 Objective Tracker" : "§7🧭 Трекер цели"));
                tm.lore(en
                    ? List.of(
                        net.kyori.adventure.text.Component.text("§7No active quest selected."),
                        net.kyori.adventure.text.Component.text("§eClick any available quest above to start.")
                    )
                    : List.of(
                        net.kyori.adventure.text.Component.text("§7Активный квест не выбран."),
                        net.kyori.adventure.text.Component.text("§eНажмите на любой доступный квест выше.")
                    ));
            }
            tracker.setItemMeta(tm);
        }
        inv.setItem(49, tracker);

        // Slot 51: Quest Guidelines
        ItemStack book = new ItemStack(Material.BOOK);
        ItemMeta bom = book.getItemMeta();
        if (bom != null) {
            bom.displayName(net.kyori.adventure.text.Component.text(en ? "§6§l⭐ Quest Guidelines" : "§6§l⭐ Правила квестов"));
            bom.lore(en
                ? List.of(
                    net.kyori.adventure.text.Component.text("§7• Complete the §e36 Starter Stages §7(6 chapters) to unlock Daily Contracts."),
                    net.kyori.adventure.text.Component.text("§7• 2 Daily Contracts allowed per UTC day."),
                    net.kyori.adventure.text.Component.text("§7• Daily types: Hunting, Fishing, Farming, Mining,"),
                    net.kyori.adventure.text.Component.text("§7  Lumberjack, Smelting, and Ranching."),
                    net.kyori.adventure.text.Component.text("§7• Contracts expire after 24 hours."),
                    net.kyori.adventure.text.Component.text("§7• Hostile monsters, ores, obsidian, and logs must be natural.")
                )
                : List.of(
                    net.kyori.adventure.text.Component.text("§7• Пройдите §e36 стартовых этапов §7(6 глав), чтобы открыть контракты дня."),
                    net.kyori.adventure.text.Component.text("§7• Доступно до 2 ежедневных контрактов в сутки (UTC)."),
                    net.kyori.adventure.text.Component.text("§7• Направления: охота, рыбалка, ферма, шахта,"),
                    net.kyori.adventure.text.Component.text("§7  лесозаготовка, плавка и животноводство."),
                    net.kyori.adventure.text.Component.text("§7• Срок выполнения контракта — 24 часа."),
                    net.kyori.adventure.text.Component.text("§7• Засчитываются только природные мобы, руды, брёвна и обсидиан.")
                ));
            book.setItemMeta(bom);
        }
        inv.setItem(51, book);

        // Slot 53: Close
        ItemStack close = new ItemStack(Material.BARRIER);
        ItemMeta cm = close.getItemMeta();
        if (cm != null) {
            cm.displayName(net.kyori.adventure.text.Component.text(en ? "§c§lClose Menu" : "§c§lЗакрыть меню"));
            cm.lore(List.of(net.kyori.adventure.text.Component.text(en ? "§7Click to exit the quest board." : "§7Нажмите, чтобы закрыть доску квестов.")));
            close.setItemMeta(cm);
        }
        inv.setItem(53, close);

        player.openInventory(inv);
        player.playSound(player.getLocation(), Sound.BLOCK_CHEST_OPEN, 0.8f, 1.2f);
    }

    private ItemStack createChapterPageButton(boolean next, int targetChapter, boolean en) {
        ItemStack item = new ItemStack(Material.ARROW);
        ItemMeta meta = item.getItemMeta();
        if (meta != null) {
            meta.displayName(net.kyori.adventure.text.Component.text(en
                ? (next ? ("§e§lNext Chapter ▶ §7(" + targetChapter + "/6)") : ("§e§l◀ Prev Chapter §7(" + targetChapter + "/6)"))
                : (next ? ("§e§lСледующая глава ▶ §7(" + targetChapter + "/6)") : ("§e§l◀ Предыдущая глава §7(" + targetChapter + "/6)"))));
            meta.lore(List.of(net.kyori.adventure.text.Component.text((en ? "§7Click to view Chapter " : "§7Открыть главу ") + targetChapter + ": §f" + QuestRules.chapterTitle(targetChapter - 1, en))));
            item.setItemMeta(meta);
        }
        return item;
    }

    private ItemStack createStarterStageItem(int stage, String kind, String title, String desc, int target, long stageReward, Material icon, com.google.gson.JsonObject active, int currentStep, boolean allCompleted, boolean en) {
        boolean isDone = allCompleted || currentStep > stage;
        boolean isCurrent = !allCompleted && currentStep == stage;
        boolean isActive = active != null && kind.equals(active.get("kind").getAsString()) && "active".equals(active.get("status").getAsString());

        ItemStack item = new ItemStack(icon);
        ItemMeta meta = item.getItemMeta();
        if (meta == null) return item;

        List<net.kyori.adventure.text.Component> lore = new ArrayList<>();
        lore.add(net.kyori.adventure.text.Component.text((en ? "§7Stage " : "§7Этап ") + stage + ": " + desc));
        lore.add(net.kyori.adventure.text.Component.text("§8--------------------------------"));

        if (isDone) {
            meta.displayName(net.kyori.adventure.text.Component.text(en
                ? "§a§l✔ Stage " + stage + ": " + title + " §2[DONE]"
                : "§a§l✔ Этап " + stage + ": " + title + " §2[ГОТОВО]"));
            lore.add(net.kyori.adventure.text.Component.text(en
                ? "§a✔ Completed! Reward: §6" + stageReward + " coins"
                : "§a✔ Выполнено! Награда: §6" + stageReward + " монет"));
            meta.addEnchant(Enchantment.LURE, 1, true);
            meta.addItemFlags(ItemFlag.HIDE_ENCHANTS);
        } else if (isCurrent) {
            meta.displayName(net.kyori.adventure.text.Component.text(en
                ? "§e§l⭐ Stage " + stage + ": " + title + (isActive ? " §a[ACTIVE]" : " §e[CURRENT]")
                : "§e§l⭐ Этап " + stage + ": " + title + (isActive ? " §a[АКТИВЕН]" : " §e[ДОСТУПЕН]")));
            if ("starter_iron".equals(kind)) {
                int mined = isActive ? active.get("progress").getAsInt() : 0;
                int smelted = isActive ? active.get("secondary_progress").getAsInt() : 0;
                int total = mined + smelted;
                int max = target * 2;
                int pct = max > 0 ? (int) Math.round(((double) total / max) * 100) : 0;
                lore.add(net.kyori.adventure.text.Component.text((en ? "§f • Mine Iron Ore: §e" : "§f • Железная руда: §e") + mined + "/" + target));
                lore.add(net.kyori.adventure.text.Component.text((en ? "§f • Smelt Iron Ingots: §e" : "§f • Слитки железа: §e") + smelted + "/" + target));
                lore.add(net.kyori.adventure.text.Component.text((en ? "§7Live Progress: " : "§7Прогресс: ") + formatQuestProgressBar(total, max, 12) + " §b" + pct + "%"));
            } else {
                int prog = isActive ? active.get("progress").getAsInt() : 0;
                int pct = target > 0 ? (int) Math.round(((double) prog / target) * 100) : 0;
                lore.add(net.kyori.adventure.text.Component.text((en ? "§f • Objective: §e" : "§f • Прогресс: §e") + prog + "/" + target));
                lore.add(net.kyori.adventure.text.Component.text((en ? "§7Live Progress: " : "§7Шкала: ") + formatQuestProgressBar(prog, target, 12) + " §b" + pct + "%"));
            }
            lore.add(net.kyori.adventure.text.Component.text(en ? "§7Stage Reward: §6" + stageReward + " coins" : "§7Награда за этап: §6" + stageReward + " монет"));
            lore.add(net.kyori.adventure.text.Component.text("§8--------------------------------"));
            if (isActive) {
                lore.add(net.kyori.adventure.text.Component.text(en ? "§a§l▶ Currently tracking progress" : "§a§l▶ Прогресс отслеживается"));
                meta.addEnchant(Enchantment.LURE, 1, true);
                meta.addItemFlags(ItemFlag.HIDE_ENCHANTS);
            } else {
                lore.add(net.kyori.adventure.text.Component.text(en ? "§e§lClick to Begin Stage " + stage + "!" : "§e§lНажмите, чтобы начать этап " + stage + "!"));
            }
        } else {
            meta.displayName(net.kyori.adventure.text.Component.text((en ? "§c§l🔒 Stage " : "§c§l🔒 Этап ") + stage + ": " + title));
            lore.add(net.kyori.adventure.text.Component.text(en ? "§cLocked! Complete Stage " + (stage - 1) + " first." : "§cЗакрыто! Сначала пройдите этап " + (stage - 1) + "."));
            lore.add(net.kyori.adventure.text.Component.text(en
                ? "§7Target: §e" + target + " §7| Reward: §6" + stageReward + " coins"
                : "§7Цель: §e" + target + " §7| Награда: §6" + stageReward + " монет"));
        }
        meta.lore(lore);
        item.setItemMeta(meta);
        return item;
    }

    private ItemStack createLockedContractItem(String kindName, int target, long reward, Material icon, boolean en) {
        ItemStack item = new ItemStack(Material.IRON_BARS);
        ItemMeta meta = item.getItemMeta();
        if (meta != null) {
            meta.displayName(net.kyori.adventure.text.Component.text(en ? "§c§l🔒 " + kindName + " Contract" : "§c§l🔒 Контракт: " + kindName));
            meta.lore(en
                ? List.of(
                    net.kyori.adventure.text.Component.text("§7Requirement: §eComplete all " + QuestRules.STARTER_QUESTS.size() + " Starter Stages"),
                    net.kyori.adventure.text.Component.text("§7Target: §e" + target + " §7| Daily Limit: §b2 contracts/day"),
                    net.kyori.adventure.text.Component.text(""),
                    net.kyori.adventure.text.Component.text("§8Graduate from the Starter Trials to unlock.")
                )
                : List.of(
                    net.kyori.adventure.text.Component.text("§7Условие: §eпройти все " + QuestRules.STARTER_QUESTS.size() + " стартовых этапов"),
                    net.kyori.adventure.text.Component.text("§7Цель: §e" + target + " §7| Лимит: §b2 контракта/день"),
                    net.kyori.adventure.text.Component.text(""),
                    net.kyori.adventure.text.Component.text("§8Откроется после прохождения пути новичка.")
                ));
            item.setItemMeta(meta);
        }
        return item;
    }

    private ItemStack createDailyContractItem(String kind, String displayName, String desc, int target, long reward,
                                              Material icon, com.google.gson.JsonObject active, boolean limitReached, boolean en) {
        ItemStack item = new ItemStack(icon);
        ItemMeta meta = item.getItemMeta();
        if (meta == null) return item;

        boolean isActive = active != null && kind.equals(active.get("kind").getAsString()) && "active".equals(active.get("status").getAsString());
        boolean otherActive = active != null && !kind.equals(active.get("kind").getAsString()) && "active".equals(active.get("status").getAsString());

        List<net.kyori.adventure.text.Component> lore = new ArrayList<>();
        lore.add(net.kyori.adventure.text.Component.text("§7" + desc));
        lore.add(net.kyori.adventure.text.Component.text("§8--------------------------------"));

        if (isActive) {
            int progress = active.get("progress").getAsInt();
            int actTarget = active.get("target").getAsInt();
            long actReward = active.get("reward").getAsLong();
            int pct = actTarget > 0 ? (int) Math.round(((double) progress / actTarget) * 100) : 0;

            meta.displayName(net.kyori.adventure.text.Component.text("§a§l" + displayName + (en ? " §2[ACTIVE]" : " §2[АКТИВЕН]")));
            lore.add(net.kyori.adventure.text.Component.text((en ? "§7Objective: §e" : "§7Прогресс: §e") + progress + "/" + actTarget));
            lore.add(net.kyori.adventure.text.Component.text((en ? "§7Live Progress: " : "§7Шкала: ") + formatQuestProgressBar(progress, actTarget, 12) + " §b" + pct + "%"));
            lore.add(net.kyori.adventure.text.Component.text(en ? "§7Contract Reward: §6" + actReward + " coins" : "§7Награда: §6" + actReward + " монет"));
            if (active.has("expires")) {
                lore.add(net.kyori.adventure.text.Component.text((en ? "§7Expires in: §e" : "§7Истекает через: §e") + formatQuestExpiry(active.get("expires").getAsLong(), en)));
            }
            lore.add(net.kyori.adventure.text.Component.text("§8--------------------------------"));
            lore.add(net.kyori.adventure.text.Component.text(en ? "§a§l▶ Currently in progress" : "§a§l▶ Выполняется сейчас"));
            meta.addEnchant(Enchantment.LURE, 1, true);
            meta.addItemFlags(ItemFlag.HIDE_ENCHANTS);
        } else {
            meta.displayName(net.kyori.adventure.text.Component.text(displayName));
            lore.add(net.kyori.adventure.text.Component.text((en ? "§7Objective Target: §e" : "§7Цель: §e") + target));
            lore.add(net.kyori.adventure.text.Component.text(en ? "§7Funded Reward: §6" + reward + " coins" : "§7Награда: §6" + reward + " монет"));
            lore.add(net.kyori.adventure.text.Component.text("§8--------------------------------"));
            if (otherActive) {
                lore.add(net.kyori.adventure.text.Component.text(en ? "§eAnother contract is currently in progress." : "§eУ вас уже активен другой контракт."));
            } else if (limitReached) {
                lore.add(net.kyori.adventure.text.Component.text(en ? "§cDaily limit of 2 contracts reached today." : "§cДневной лимит из 2 контрактов исчерпан."));
            } else {
                lore.add(net.kyori.adventure.text.Component.text(en ? "§a§lClick to Accept Contract!" : "§a§lНажмите, чтобы взять контракт!"));
            }
        }
        meta.lore(lore);
        item.setItemMeta(meta);
        return item;
    }
}
