package dev.mcpanel.linkbridge;

import java.nio.file.Files;
import java.nio.file.Path;
import java.nio.file.StandardCopyOption;
import java.io.IOException;
import java.time.Duration;
import java.util.ArrayList;
import java.util.LinkedHashMap;
import java.util.HashSet;
import java.util.List;
import java.util.Locale;
import java.util.Map;
import java.util.UUID;
import java.util.concurrent.ConcurrentHashMap;
import net.kyori.adventure.text.Component;
import org.bukkit.GameMode;
import org.bukkit.Sound;
import org.bukkit.Material;
import org.bukkit.NamespacedKey;
import org.bukkit.block.Block;
import org.bukkit.entity.Player;
import org.bukkit.event.EventHandler;
import org.bukkit.event.EventPriority;
import org.bukkit.event.Listener;
import org.bukkit.event.block.BlockBreakEvent;
import org.bukkit.event.block.BlockPlaceEvent;
import org.bukkit.event.enchantment.EnchantItemEvent;
import org.bukkit.event.entity.EntityBreedEvent;
import org.bukkit.event.entity.EntityDeathEvent;
import org.bukkit.event.inventory.CraftItemEvent;
import org.bukkit.event.player.PlayerBedEnterEvent;
import org.bukkit.event.player.PlayerFishEvent;
import org.bukkit.block.data.Ageable;
import org.bukkit.event.inventory.FurnaceExtractEvent;
import org.bukkit.event.player.PlayerShearEntityEvent;
import org.bukkit.inventory.ItemStack;
import org.bukkit.inventory.meta.Damageable;

/** Play sessions that earn coins, the durable outbox and paid services. */
final class Economy implements Listener {

    private final LinkBridgePlugin plugin;

    private final Object economyFlushLock = new Object();
    private final Map<UUID, Long> economySampleAt = new ConcurrentHashMap<>();
    private Path economyOutbox;
    private String economyPending;
    private Map<EconomyKey, long[]> economyPendingCounts = Map.of();
    private final Map<UUID, String> pendingRepairs = new ConcurrentHashMap<>();
    private final java.util.concurrent.atomic.AtomicBoolean economyTasksRunning = new java.util.concurrent.atomic.AtomicBoolean();
    private Path repairDirectory;

    Economy(LinkBridgePlugin plugin) {
        this.plugin = plugin;
    }


    void initializeEconomy() {
        plugin.internalBase = plugin.statsUrl.substring(0, plugin.statsUrl.length()-"/internal/stats/report".length()) + "/internal";
        plugin.economyBase = plugin.internalBase + "/economy";
        economyOutbox = plugin.getDataFolder().toPath().resolve("pending-economy.json");
        try { if (Files.exists(economyOutbox)) economyPending = Files.readString(economyOutbox); }
        catch (IOException error) { throw new IllegalStateException("Cannot recover economy outbox", error); }
        if (plugin.getCommand("quests") != null) {
            plugin.getCommand("quests").setExecutor(plugin);
            plugin.getCommand("quests").setTabCompleter((sender,command,alias,args) -> {
                if (!(sender instanceof Player player) || !plugin.isAuthenticated(player)) return List.of();
                if(args.length==2 && args[0].equalsIgnoreCase("start"))return List.of("hunting","fishing","farming","mining","lumberjack","smelting","ranching").stream().filter(v->v.startsWith(args[1].toLowerCase(Locale.ROOT))).toList();
                if(args.length!=1)return List.of();
                return "start".startsWith(args[0].toLowerCase(Locale.ROOT)) ? List.of("start") : List.of();
            });
        }
        plugin.getServer().getScheduler().runTaskTimer(plugin, this::sampleEconomy, 200L, 200L);
        plugin.getServer().getScheduler().runTaskTimerAsynchronously(plugin, () -> flushEconomy(plugin.requestTimeout), 100L, 100L);
        for (Player player : plugin.getServer().getOnlinePlayers()) if (plugin.isAuthenticated(player)) economyLogin(player);
    }
    String economyDay() { return java.time.LocalDate.now(java.time.ZoneOffset.UTC).toString(); }
    void economyLogin(Player player) {
        if (!plugin.isAuthenticated(player)) return;
        plugin.statistics.countersFor(player); // Remember a server-observed name even without activity.
        UUID uuid = player.getUniqueId();
        String username = player.getName();
        economySampleAt.put(uuid, System.currentTimeMillis());
        synchronized (plugin.economyLock) {
            plugin.economyCounts.computeIfAbsent(new EconomyKey(uuid, economyDay(), ""), k -> new EconomyCount());
        }
        plugin.getServer().getScheduler().runTaskAsynchronously(plugin, () -> {
            flushEconomy(plugin.requestTimeout);
            var body = new com.google.gson.JsonObject();
            body.addProperty("uuid", uuid.toString());
            body.addProperty("username", username);
            var resp = plugin.post(plugin.economyBase + "/session", body.toString(), plugin.requestTimeout);
            if (resp != null && resp.statusCode() == 200) {
                try {
                    var json = com.google.gson.JsonParser.parseString(resp.body());
                    if (json.isJsonNull()) {
                        plugin.contracts.remove(uuid);
                    } else if (json.isJsonObject()) {
                        var contract = json.getAsJsonObject();
                        if (contract.has("status") && "active".equals(contract.get("status").getAsString())) {
                            plugin.questLog.remember(uuid, contract);
                        } else {
                            plugin.contracts.remove(uuid);
                        }
                    }
                    return;
                } catch (Exception ignored) {}
            }
            plugin.questLog.queryContract(player, false, false);
        });
    }
    private final java.util.concurrent.atomic.AtomicLong reportVersion = new java.util.concurrent.atomic.AtomicLong();
    /** Odd while an accepted report moves from the pending counts into the quest itself. */
    long reportVersion() { return reportVersion.get(); }

    private void sampleEconomy() {
        for (Player player : plugin.getServer().getOnlinePlayers()) plugin.questLog.countEarlierWork(player);
        // A ten-second sample is credited only following recent physical activity.
        // Lag never creates extra time, and ticks on UTC midnight belong to the
        // preceding interval, avoiding a fabricated activity day from a boundary.
        String day = java.time.Instant.now().minusSeconds(10).atZone(java.time.ZoneOffset.UTC).toLocalDate().toString();
        long now=System.currentTimeMillis();
        synchronized (plugin.economyLock) {
            for (Player player : plugin.getServer().getOnlinePlayers()) {
                if (!plugin.isAuthenticated(player) || player.getGameMode()!=org.bukkit.GameMode.SURVIVAL) continue;
                long previous=economySampleAt.getOrDefault(player.getUniqueId(),now);
                economySampleAt.put(player.getUniqueId(),now);
                long seconds=Math.max(0,Math.min(10,(now-previous)/1000));
                if (seconds==0 || now-plugin.lastActive.getOrDefault(player.getUniqueId(),0L)>60_000L) continue;
                plugin.names.put(player.getUniqueId(),player.getName());
                EconomyCount count=plugin.economyCounts.computeIfAbsent(new EconomyKey(player.getUniqueId(),day,""), k -> new EconomyCount());
                count.seconds+=seconds;
            }
        }
    }
    @EventHandler(priority=EventPriority.MONITOR,ignoreCancelled=true)
    public void onEconomySpawn(org.bukkit.event.entity.CreatureSpawnEvent event) {
        if (!(event.getEntity() instanceof org.bukkit.entity.Enemy)) return;
        var key = new NamespacedKey(plugin, "quest_artificial");
        if (QuestRules.isArtificialSpawnReason(event.getSpawnReason().name())) {
            event.getEntity().getPersistentDataContainer().set(key, org.bukkit.persistence.PersistentDataType.BYTE, (byte) 1);
        }
    }
    void economyKill(EntityDeathEvent event, Player killer) {
        if (killer.getGameMode() != org.bukkit.GameMode.SURVIVAL || !(event.getEntity() instanceof org.bukkit.entity.Enemy)) return;
        if (event.getEntity().getPersistentDataContainer().has(new NamespacedKey(plugin, "quest_artificial"), org.bukkit.persistence.PersistentDataType.BYTE)) return;
        UUID uuid = killer.getUniqueId();
        plugin.lastActive.put(uuid, System.currentTimeMillis());
        var contract = plugin.contracts.get(uuid);
        boolean hunt = plugin.questLog.questAccepts(killer, "hunting");
        boolean starterKill = plugin.questLog.questAccepts(killer, "starter_18") || plugin.questLog.questAccepts(killer, "starter_34");
        if (!hunt && !starterKill) return;
        synchronized (plugin.economyLock) {
            var count = plugin.economyCounts.computeIfAbsent(new EconomyKey(uuid, economyDay(), contract.get("id").getAsString()), k -> new EconomyCount());
            if (hunt) count.kills++;
            else count.starterProgress++;
        }
        plugin.questLog.checkAndNotifyQuestReady(killer);
    }
    private boolean ironOre(org.bukkit.block.Block block) {
        return block.getType()==org.bukkit.Material.IRON_ORE||block.getType()==org.bukkit.Material.DEEPSLATE_IRON_ORE;
    }
    private boolean isMiningOre(org.bukkit.block.Block block) {
        String name = block.getType().name();
        return name.endsWith("_ORE") || name.equals("ANCIENT_DEBRIS");
    }
    private boolean isLog(org.bukkit.block.Block block) {
        String name = block.getType().name();
        return name.endsWith("_LOG") || name.endsWith("_WOOD") || name.endsWith("_STEM") || name.endsWith("_HYPHAE");
    }
    private long orePosition(org.bukkit.block.Block block) {return ((long)block.getY()<<8)|((block.getZ()&15)<<4)|(block.getX()&15);}
    private boolean placedOre(org.bukkit.block.Block block,boolean add,boolean remove) {
        var key=new NamespacedKey(plugin,"quest_placed_iron");var data=block.getChunk().getPersistentDataContainer();
        long[] saved=data.getOrDefault(key,org.bukkit.persistence.PersistentDataType.LONG_ARRAY,new long[0]);
        var positions=new java.util.HashSet<Long>();for(long position:saved)positions.add(position);
        boolean exists=positions.contains(orePosition(block));
        if(add)positions.add(orePosition(block));if(remove)positions.remove(orePosition(block));
        if(add||remove) {if(positions.isEmpty())data.remove(key);else data.set(key,org.bukkit.persistence.PersistentDataType.LONG_ARRAY,positions.stream().mapToLong(Long::longValue).toArray());}
        return exists;
    }
    private boolean placedLog(org.bukkit.block.Block block,boolean add,boolean remove) {
        var key=new NamespacedKey(plugin,"quest_placed_log");var data=block.getChunk().getPersistentDataContainer();
        long[] saved=data.getOrDefault(key,org.bukkit.persistence.PersistentDataType.LONG_ARRAY,new long[0]);
        var positions=new java.util.HashSet<Long>();for(long position:saved)positions.add(position);
        boolean exists=positions.contains(orePosition(block));
        if(add)positions.add(orePosition(block));if(remove)positions.remove(orePosition(block));
        if(add||remove) {if(positions.isEmpty())data.remove(key);else data.set(key,org.bukkit.persistence.PersistentDataType.LONG_ARRAY,positions.stream().mapToLong(Long::longValue).toArray());}
        return exists;
    }
    private boolean isTrackedPlacedBlock(org.bukkit.block.Block block) {
        Material m = block.getType();
        return isMiningOre(block) || m == Material.OBSIDIAN || QuestRules.harvestFruit(m.name());
    }
    @EventHandler(priority=EventPriority.MONITOR,ignoreCancelled=true)
    public void onQuestOrePlace(BlockPlaceEvent event) {
        if(isTrackedPlacedBlock(event.getBlockPlaced()))placedOre(event.getBlockPlaced(),true,false);
        if(isLog(event.getBlockPlaced()))placedLog(event.getBlockPlaced(),true,false);
        if(event.getBlockPlaced().getType().name().endsWith("_BED"))plugin.questLog.questProgress(event.getPlayer(),"starter_bed",7,1);
    }
    @EventHandler(priority=EventPriority.MONITOR,ignoreCancelled=true)
    public void onQuestBedEnter(org.bukkit.event.player.PlayerBedEnterEvent event) {
        if(event.getBedEnterResult()==org.bukkit.event.player.PlayerBedEnterEvent.BedEnterResult.OK) {
            Player player=event.getPlayer();
            if(plugin.isAuthenticated(player)) {
                plugin.lastActive.put(player.getUniqueId(),System.currentTimeMillis());
                plugin.questLog.questProgress(player,"starter_bed",7,1);
            }
        }
    }
    @EventHandler(priority=EventPriority.MONITOR,ignoreCancelled=true)
    public void onQuestPiston(org.bukkit.event.block.BlockPistonExtendEvent event) {
        for(var block:event.getBlocks()) {
            if(isTrackedPlacedBlock(block))placedOre(block.getRelative(event.getDirection()),true,false);
            if(isLog(block))placedLog(block.getRelative(event.getDirection()),true,false);
        }
    }
    @EventHandler(priority=EventPriority.MONITOR,ignoreCancelled=true)
    public void onQuestPistonRetract(org.bukkit.event.block.BlockPistonRetractEvent event) {
        for(var block:event.getBlocks()) {
            if(isTrackedPlacedBlock(block))placedOre(block.getRelative(event.getDirection()),true,false);
            if(isLog(block))placedLog(block.getRelative(event.getDirection()),true,false);
        }
    }
    @EventHandler(priority=EventPriority.MONITOR,ignoreCancelled=true)
    public void onQuestHarvest(BlockBreakEvent event) {
        Player player=event.getPlayer();var block=event.getBlock();
        boolean ore = isMiningOre(block);
        boolean tracked = isTrackedPlacedBlock(block);
        boolean placed = tracked && placedOre(block,false,true);
        if(!plugin.isAuthenticated(player)||player.getGameMode()!=org.bukkit.GameMode.SURVIVAL||!event.isDropItems())return;
        Material mat = block.getType();
        boolean hasDrops = !block.getDrops(player.getInventory().getItemInMainHand(), player).isEmpty();
        if(ironOre(block)&&!placed&&block.getDrops(player.getInventory().getItemInMainHand(),player).stream().anyMatch(item->item.getType()==org.bukkit.Material.RAW_IRON))plugin.questLog.questProgress(player,"starter_iron",4,1);
        if(ore && !placed && hasDrops) {
            plugin.questLog.questProgress(player,"mining",4,1);
            plugin.questLog.questProgress(player,"starter_36",11,1);
            if(mat==Material.COAL_ORE||mat==Material.DEEPSLATE_COAL_ORE) plugin.questLog.questProgress(player,"starter_09",11,1);
            if(mat==Material.COPPER_ORE||mat==Material.DEEPSLATE_COPPER_ORE) plugin.questLog.questProgress(player,"starter_13",11,1);
            if(mat==Material.REDSTONE_ORE||mat==Material.DEEPSLATE_REDSTONE_ORE) plugin.questLog.questProgress(player,"starter_25",11,1);
            if(mat==Material.LAPIS_ORE||mat==Material.DEEPSLATE_LAPIS_ORE) plugin.questLog.questProgress(player,"starter_26",11,1);
            if(mat==Material.GOLD_ORE||mat==Material.DEEPSLATE_GOLD_ORE||mat==Material.NETHER_GOLD_ORE) plugin.questLog.questProgress(player,"starter_27",11,1);
            if(mat==Material.DIAMOND_ORE||mat==Material.DEEPSLATE_DIAMOND_ORE) plugin.questLog.questProgress(player,"starter_29",11,1);
            if(mat==Material.NETHER_QUARTZ_ORE) plugin.questLog.questProgress(player,"starter_33",11,1);
        }
        if(mat==Material.OBSIDIAN && !placed && hasDrops) plugin.questLog.questProgress(player,"starter_32",11,1);
        if(QuestRules.stoneBlock(mat.name()) && hasDrops) plugin.questLog.questProgress(player,"starter_05",11,1);
        if(isLog(block)&&!placedLog(block,false,true)) {
            plugin.questLog.questProgress(player,"starter_wood",6,1);
            plugin.questLog.questProgress(player,"lumberjack",6,1);
            plugin.questLog.questProgress(player,"starter_19",11,1);
        }
        boolean harvestedCrop = (block.getBlockData() instanceof org.bukkit.block.data.Ageable crop
                && QuestRules.harvest(mat.name(),crop.getAge(),crop.getMaximumAge()))
            || (QuestRules.harvestFruit(mat.name()) && !placed && hasDrops);
        if(harvestedCrop) {
            plugin.questLog.questProgress(player,"farming",3,1);
            plugin.questLog.questProgress(player,"starter_12",11,1);
            plugin.questLog.questProgress(player,"starter_22",11,1);
        }
    }
    @EventHandler(priority=EventPriority.MONITOR,ignoreCancelled=true)
    public void onQuestFish(PlayerFishEvent event) {
        if(event.getState()!=PlayerFishEvent.State.CAUGHT_FISH||!(event.getCaught() instanceof org.bukkit.entity.Item caught))return;
        if(!QuestRules.fish(caught.getItemStack().getType().name()))return;
        if(plugin.isAuthenticated(event.getPlayer()))plugin.lastActive.put(event.getPlayer().getUniqueId(),System.currentTimeMillis());
        plugin.questLog.questProgress(event.getPlayer(),"fishing",2,1);
        plugin.questLog.questProgress(event.getPlayer(),"starter_16",11,1);
        plugin.questLog.questProgress(event.getPlayer(),"starter_35",11,1);
    }
    @EventHandler(priority=EventPriority.MONITOR)
    public void onQuestSmelt(org.bukkit.event.inventory.FurnaceExtractEvent event) {
        Player player = event.getPlayer();
        int amt = event.getItemAmount();
        if(amt<=0)return;
        if(plugin.isAuthenticated(player))plugin.lastActive.put(player.getUniqueId(),System.currentTimeMillis());
        Material mat = event.getItemType();
        if(mat==org.bukkit.Material.IRON_INGOT) plugin.questLog.questProgress(player,"starter_iron",5,amt);
        if(QuestRules.smeltable(mat.name())) plugin.questLog.questProgress(player,"smelting",9,amt);
        if(mat==org.bukkit.Material.GLASS) plugin.questLog.questProgress(player,"starter_11",11,amt);
        if(QuestRules.cookedFood(mat.name())) plugin.questLog.questProgress(player,"starter_17",11,amt);
        if(mat==org.bukkit.Material.GOLD_INGOT) plugin.questLog.questProgress(player,"starter_28",11,amt);
    }
    private int craftedAmount(CraftItemEvent event, Player player) {
        if (player.getGameMode() != org.bukkit.GameMode.SURVIVAL) return 0;
        ItemStack result = event.getRecipe().getResult();
        if (result == null || result.getType().isAir()) return 0;
        int perCraft = result.getAmount();
        int maxStack = result.getMaxStackSize();
        ItemStack cursor = event.getCursor();
        boolean cursorEmpty = cursor == null || cursor.getType().isAir();
        boolean cursorMatches = !cursorEmpty && cursor.isSimilar(result);
        int cursorAmt = cursorEmpty ? 0 : cursor.getAmount();
        boolean hotbarEmpty = true;
        if (event.getClick() == org.bukkit.event.inventory.ClickType.NUMBER_KEY && event.getHotbarButton() >= 0) {
            ItemStack hotbarItem = player.getInventory().getItem(event.getHotbarButton());
            hotbarEmpty = hotbarItem == null || hotbarItem.getType().isAir();
        }
        int maxCrafts = 0;
        int space = 0;
        if (event.isShiftClick()) {
            maxCrafts = Integer.MAX_VALUE;
            for (ItemStack ing : event.getInventory().getMatrix()) {
                if (ing != null && !ing.getType().isAir()) {
                    maxCrafts = Math.min(maxCrafts, ing.getAmount());
                }
            }
            if (maxCrafts == Integer.MAX_VALUE) maxCrafts = 0;
            for (ItemStack slot : player.getInventory().getStorageContents()) {
                if (slot == null || slot.getType().isAir()) space += maxStack;
                else if (slot.isSimilar(result)) space += Math.max(0, maxStack - slot.getAmount());
            }
        }
        return QuestRules.computeCraftedAmount(
            event.isShiftClick(),
            event.getClick().name(),
            event.getAction().name(),
            perCraft,
            maxStack,
            cursorEmpty,
            cursorMatches,
            cursorAmt,
            hotbarEmpty,
            maxCrafts,
            space
        );
    }
    @EventHandler(priority=EventPriority.MONITOR,ignoreCancelled=true)
    public void onQuestCraft(CraftItemEvent event) {
        if (!(event.getWhoClicked() instanceof Player player)) return;
        ItemStack result = event.getRecipe().getResult();
        if (result == null || result.getType().isAir()) return;
        int amt = craftedAmount(event, player);
        if (amt <= 0) return;
        if (plugin.isAuthenticated(player)) plugin.lastActive.put(player.getUniqueId(), System.currentTimeMillis());
        Material mat = result.getType();
        String name = mat.name();
        if (mat == Material.TORCH || mat == Material.SOUL_TORCH) plugin.questLog.questProgress(player, "starter_06", 11, amt);
        else if (mat == Material.CHEST || mat == Material.TRAPPED_CHEST) plugin.questLog.questProgress(player, "starter_07", 11, amt);
        else if (mat == Material.FURNACE || mat == Material.BLAST_FURNACE || mat == Material.SMOKER) plugin.questLog.questProgress(player, "starter_08", 11, amt);
        else if (mat == Material.BREAD) plugin.questLog.questProgress(player, "starter_10", 11, amt);
        else if (mat == Material.SHIELD) plugin.questLog.questProgress(player, "starter_14", 11, amt);
        else if (QuestRules.ironArmor(name)) plugin.questLog.questProgress(player, "starter_15", 11, amt);
        else if (mat == Material.ARROW) plugin.questLog.questProgress(player, "starter_23", 11, amt);
        else if (QuestRules.diamondTool(name)) plugin.questLog.questProgress(player, "starter_30", 11, amt);
    }
    @EventHandler(priority=EventPriority.MONITOR,ignoreCancelled=true)
    public void onQuestBreed(EntityBreedEvent event) {
        if (!(event.getBreeder() instanceof Player player)) return;
        if (plugin.isAuthenticated(player)) plugin.lastActive.put(player.getUniqueId(), System.currentTimeMillis());
        plugin.questLog.questProgress(player, "ranching", 10, 1);
        plugin.questLog.questProgress(player, "starter_21", 11, 1);
    }
    @EventHandler(priority=EventPriority.MONITOR,ignoreCancelled=true)
    public void onQuestShear(org.bukkit.event.player.PlayerShearEntityEvent event) {
        Player player = event.getPlayer();
        if (plugin.isAuthenticated(player)) plugin.lastActive.put(player.getUniqueId(), System.currentTimeMillis());
        plugin.questLog.questProgress(player, "ranching", 10, 1);
        plugin.questLog.questProgress(player, "starter_20", 11, 1);
    }
    @EventHandler(priority=EventPriority.MONITOR,ignoreCancelled=true)
    public void onQuestTame(org.bukkit.event.entity.EntityTameEvent event) {
        if (!(event.getOwner() instanceof Player player)) return;
        if (plugin.isAuthenticated(player)) plugin.lastActive.put(player.getUniqueId(), System.currentTimeMillis());
        plugin.questLog.questProgress(player, "ranching", 10, 1);
        plugin.questLog.questProgress(player, "starter_24", 11, 1);
    }
    @EventHandler(priority=EventPriority.MONITOR,ignoreCancelled=true)
    public void onQuestEnchant(EnchantItemEvent event) {
        Player player = event.getEnchanter();
        if (plugin.isAuthenticated(player)) plugin.lastActive.put(player.getUniqueId(), System.currentTimeMillis());
        plugin.questLog.questProgress(player, "starter_31", 11, 1);
    }
    boolean flushEconomy(Duration timeout) {
        synchronized (economyFlushLock) {
            if (economyPending!=null && !sendEconomyPending(timeout)) return false;
            // One immutable player batch at a time. Batches include zero activity
            // after authentication, so an idle newcomer still receives their grant.
            while (true) {
                com.google.gson.JsonObject body=new com.google.gson.JsonObject();
                Map<EconomyKey,long[]> snapshot=new LinkedHashMap<>();
                synchronized (plugin.economyLock) {
                    if (plugin.economyCounts.isEmpty()) return true;
                    UUID uuid=plugin.economyCounts.keySet().iterator().next().uuid();
                    String username=plugin.names.get(uuid); if (username==null) return false;
                    body.addProperty("id",UUID.randomUUID().toString()); body.addProperty("uuid",uuid.toString()); body.addProperty("username",username);
                    var days=new com.google.gson.JsonArray();
                    for (var entry:plugin.economyCounts.entrySet()) {
                        if (!entry.getKey().uuid().equals(uuid) || snapshot.size()>=1000) continue;
                        var key=entry.getKey(); var count=entry.getValue();
                        long[] captured=count.snapshot();
                        long seconds=captured[0],kills=captured[1],fish=captured[2],crops=captured[3],mined=captured[4],smelted=captured[5],wood=captured[6],beds=captured[7],privates=captured[8],smeltedAny=captured[9],ranching=captured[10],starterProg=captured[11];
                        var day=new com.google.gson.JsonObject(); day.addProperty("day",key.day()); day.addProperty("active_seconds",seconds); day.addProperty("kills",kills);
                        if (!key.contract().isEmpty()) day.addProperty("contract_id",key.contract());
                        day.addProperty("fish_caught",fish);day.addProperty("crops_harvested",crops);day.addProperty("iron_mined",mined);day.addProperty("iron_smelted",smelted);
                        if(wood>0) day.addProperty("wood_collected",wood);
                        if(beds>0) day.addProperty("bed_used",beds);
                        if(privates>0) day.addProperty("private_placed",privates);
                        if(smeltedAny>0) day.addProperty("smelted_any",smeltedAny);
                        if(ranching>0) day.addProperty("ranching_actions",ranching);
                        if(starterProg>0) day.addProperty("starter_progress",starterProg);
                        days.add(day); snapshot.put(key,captured);
                    }
                    body.add("days",days);
                }
                try {
                    Path temporary=economyOutbox.resolveSibling("pending-economy.tmp");
                    Files.writeString(temporary,body.toString());
                    Files.move(temporary,economyOutbox,StandardCopyOption.ATOMIC_MOVE,StandardCopyOption.REPLACE_EXISTING);
                    economyPending=body.toString(); economyPendingCounts=snapshot;
                } catch(IOException error) {plugin.getLogger().warning("Cannot persist economy report: "+error);return false;}
                if (!sendEconomyPending(timeout)) return false;
            }
        }
    }
    private boolean sendEconomyPending(Duration timeout) {
        String payload = economyPending;
        var response = plugin.post(plugin.economyBase + "/report", payload, timeout);
        if (response == null || response.statusCode() != 200) return false;
        try { Files.deleteIfExists(economyOutbox); } catch (IOException error) { return false; }
        reportVersion.incrementAndGet();
        try {
            return settleReport(payload, response);
        } finally {
            reportVersion.incrementAndGet();
        }
    }
    private boolean settleReport(String payload, java.net.http.HttpResponse<String> response) {
        synchronized (plugin.economyLock) {
            for (var entry : economyPendingCounts.entrySet()) {
                var count = plugin.economyCounts.get(entry.getKey()); if (count == null) continue;
                count.subtract(entry.getValue());
                if (count.empty()) plugin.economyCounts.remove(entry.getKey());
            }
        }
        economyPending = null; economyPendingCounts = Map.of();
        try {
            if (payload != null && response.body() != null && !response.body().isBlank()) {
                var sentJson = com.google.gson.JsonParser.parseString(payload).getAsJsonObject();
                var respJson = com.google.gson.JsonParser.parseString(response.body()).getAsJsonObject();
                if (sentJson.has("uuid") && !respJson.has("replayed")) {
                    UUID uuid = UUID.fromString(sentJson.get("uuid").getAsString());
                    if (respJson.has("coins") && !respJson.get("coins").isJsonNull()) {
                        plugin.cachedBalances.put(uuid, respJson.get("coins").getAsLong());
                    }
                    com.google.gson.JsonObject nextActive = null;
                    if (respJson.has("active_contract") && !respJson.get("active_contract").isJsonNull()) {
                        var candidate = respJson.getAsJsonObject("active_contract");
                        if (candidate.has("status") && "active".equals(candidate.get("status").getAsString())) {
                            plugin.questLog.remember(uuid, candidate);
                            nextActive = candidate;
                        } else {
                            plugin.contracts.remove(uuid);
                        }
                    } else if (respJson.has("active_contract")) {
                        plugin.contracts.remove(uuid);
                    }
                    if (respJson.has("completed") && respJson.get("completed").isJsonArray()) {
                        var completedArr = respJson.getAsJsonArray("completed");
                        if (completedArr.size() > 0) {
                            com.google.gson.JsonObject finalNext = nextActive;
                            plugin.getServer().getScheduler().runTask(plugin, () -> {
                                Player p = plugin.getServer().getPlayer(uuid);
                                if (p == null || !p.isOnline() || !plugin.isAuthenticated(p)) return;
                                boolean en = plugin.languages.isEnglish(p);
                                boolean finishedAllStarters = false;
                                for (var el : completedArr) {
                                    var c = el.getAsJsonObject();
                                    String cKind = c.has("kind") ? c.get("kind").getAsString() : "hunting";
                                    long cReward = c.has("reward") ? c.get("reward").getAsLong() : 0L;
                                    String cTitle = plugin.questLog.formatQuestDisplayName(cKind, en);
                                    if (QuestRules.STARTER_QUESTS.getLast().kind().equals(cKind)) finishedAllStarters = true;
                                    p.sendMessage(en
                                        ? "§8[§6Quests§8] §a✔ Quest completed: §f" + cTitle + " §8(§6+" + cReward + " coins§8)"
                                        : "§8[§6Квесты§8] §a✔ Квест выполнен: §f" + cTitle + " §8(§6+" + cReward + " монет§8)");
                                }
                                p.playSound(p.getLocation(), Sound.UI_TOAST_CHALLENGE_COMPLETE, 0.9f, 1.2f);
                                if (finalNext != null) {
                                    String nextKind = finalNext.has("kind") ? finalNext.get("kind").getAsString() : "";
                                    var nextStarter = QuestRules.starterByKind(nextKind);
                                    if (nextStarter != null) {
                                        p.sendMessage(en
                                            ? "§8[§6Quests§8] §b▶ Next Stage #" + nextStarter.stage() + ": §e" + nextStarter.title(true) + " §7(" + nextStarter.desc(true) + ", §6" + nextStarter.reward() + " coins§7)"
                                            : "§8[§6Квесты§8] §b▶ Следующий этап #" + nextStarter.stage() + ": §e" + nextStarter.title(false) + " §7(" + nextStarter.desc(false) + ", §6" + nextStarter.reward() + " монет§7)");
                                        plugin.hud.notice(p, en
                                            ? "§b▶ Stage #" + nextStarter.stage() + ": §e" + nextStarter.title(true)
                                            : "§b▶ Этап #" + nextStarter.stage() + ": §e" + nextStarter.title(false));
                                    }
                                } else if (finishedAllStarters) {
                                    p.sendMessage(en
                                        ? "§8[§6Quests§8] §6★ All 36 Starter Stages complete! §aDaily Contracts are now unlocked in §f/quests§a!"
                                        : "§8[§6Квесты§8] §6★ Все 36 стартовых этапов пройдены! §aЕжедневные контракты теперь открыты в §f/quests§a!");
                                }
                            });
                        }
                    }
                }
            }
        } catch (Exception ignored) {}
        return true;
    }

    void initializeEconomyServices() {
        repairDirectory = plugin.getDataFolder().toPath().resolve("pending-repairs");
        try {
            Files.createDirectories(repairDirectory);
            try (var files=Files.list(repairDirectory)) {
                for (Path file:files.filter(p -> p.getFileName().toString().endsWith(".json")).toList()) {
                    var body=com.google.gson.JsonParser.parseString(Files.readString(file)).getAsJsonObject();
                    UUID uuid=UUID.fromString(body.get("uuid").getAsString());
                    if(!file.getFileName().toString().equals(uuid+".json")) throw new IOException("Invalid repair receipt path");
                    pendingRepairs.put(uuid,body.toString());
                }
            }
        } catch(Exception error) {throw new IllegalStateException("Cannot recover repair requests",error);}
        if(plugin.getCommand("services")!=null) {
            plugin.getCommand("services").setExecutor(plugin);
            plugin.getCommand("services").setTabCompleter((sender,command,alias,args) -> {
                if(!(sender instanceof Player p)||!plugin.isAuthenticated(p))return List.of();
                if(args.length==1)return List.of("repair","travel").stream().filter(v->v.startsWith(args[0].toLowerCase(Locale.ROOT))).toList();
                if(args.length==2 && args[0].equalsIgnoreCase("repair") && "confirm".startsWith(args[1].toLowerCase(Locale.ROOT)))return List.of("confirm");
                return List.of();
            });
        }
        plugin.getServer().getScheduler().runTaskTimerAsynchronously(plugin,this::syncEconomyServices,100L,100L);
    }
    private void economyMessage(UUID uuid, String text) {
        economyMessage(uuid, text, text);
    }

    private void economyMessage(UUID uuid, String ru, String en) {
        try {plugin.getServer().getScheduler().runTask(plugin,()->{
            Player p=plugin.getServer().getPlayer(uuid);
            if(p!=null&&p.isOnline()&&plugin.isAuthenticated(p)) {
                p.sendMessage(plugin.languages.tr(p, "§b[Услуги] §7" + ru, "[Economy] " + en));
            }
        });}catch(Exception ignored){}
    }
    private static String repairPrices(boolean en) {
        ServerRules rules = ServerRules.current();
        return ServerRules.numbers(new long[] {rules.repairIron(), rules.repairGold(), rules.repairDiamond(), rules.repairNetherite()}, en);
    }
    void serviceCommand(Player player,String[] args) {
        if(args.length==0) {
            player.sendMessage(plugin.languages.tr(player,
                "§b[Услуги] §7/services repair оценивает починку железной экипировки или золотой/алмазной/незеритовой брони (" + repairPrices(false) + " монет за 25% прочности, до " + ServerRules.current().repairUnitsPerDay() + " единиц в сутки UTC; резерв " + ServerRules.reserve(false) + " монет).",
                "[Economy] /services repair shows a quote for the held iron equipment or golden/diamond/netherite armor. Repairs cost " + repairPrices(true) + " coins (iron / gold / diamond / netherite) per quarter durability, at most " + ServerRules.current().repairUnitsPerDay() + " units per UTC day; keep " + ServerRules.reserve(true) + " coins."));
            return;
        }
        if(args.length==1 && args[0].equalsIgnoreCase("travel")) {
            player.sendMessage(plugin.languages.tr(player,
                "§b[Услуги] §7Телепортация к приватам доступна через §f/home [1-3]§7 или §f/ps tp <1-3>§7.",
                "[Economy] Use /home [1-3] or /ps tp <1-3> for private-block fast travel."));
            return;
        }
        if(!args[0].equalsIgnoreCase("repair")||args.length>2||(args.length==2&&!args[1].equalsIgnoreCase("confirm"))) {
            player.sendMessage(plugin.languages.tr(player,
                "§e[Услуги] Использование: /services repair [confirm]",
                "[Economy] Usage: /services repair [confirm] or /services travel"));
            return;
        }
        UUID uuid=player.getUniqueId();
        if(pendingRepairs.containsKey(uuid)) {
            plugin.hud.notice(player, plugin.languages.tr(player,
                "§e[Услуги] Заявка на починку уже ожидает подтверждения от сайта.",
                "[Economy] Your repair request is still waiting for the website."));
            return;
        }
        if(args.length==2) {
            var body=plugin.repairQuotes.remove(uuid);
            if(body==null || body.get("quote_expires").getAsLong()<System.currentTimeMillis()/1000) {
                player.sendMessage(plugin.languages.tr(player,
                    "§e[Услуги] Расчёт истёк. Введите §f/services repair §eещё раз.",
                    "[Economy] Quote expired. Use /services repair again."));
                return;
            }
            try {
                Path file=repairDirectory.resolve(uuid+".json"),temporary=repairDirectory.resolve(uuid+".tmp");
                Files.writeString(temporary,body.toString());Files.move(temporary,file,StandardCopyOption.ATOMIC_MOVE,StandardCopyOption.REPLACE_EXISTING);
                pendingRepairs.put(uuid,body.toString());
                long price = body.get("expected_price").getAsLong();
                player.sendMessage(plugin.languages.tr(player,
                    "§a[Услуги] Починка запрошена за " + price + " монет. Не убирайте предмет из слота — при подмене монеты вернутся.",
                    "[Economy] Repair requested for "+price+" coins. Keep the item in its slot; a changed item will be refunded."));
            }catch(IOException error) {
                plugin.hud.notice(player, plugin.languages.tr(player,
                    "§c[Услуги] Не удалось сохранить заявку на починку.",
                    "[Economy] Cannot save your repair request. No request was sent."));
            }
            return;
        }
        ItemStack item=player.getInventory().getItemInMainHand();
        if(item.isEmpty()||item.getAmount()!=1||!RepairRules.isRepairableMaterial(item.getType().name())||!(item.getItemMeta() instanceof org.bukkit.inventory.meta.Damageable damage)||damage.getDamage()<=0) {
            plugin.hud.notice(player, plugin.languages.tr(player,
                "§e[Услуги] Возьмите в руку повреждённую железную вещь или броню.",
                "[Economy] Hold a damaged iron item or piece of armor."));
            return;
        }
        int max=damage.hasMaxDamage()?damage.getMaxDamage():item.getType().getMaxDurability();
        var body=new com.google.gson.JsonObject();body.addProperty("uuid",uuid.toString());body.addProperty("username",player.getName());body.addProperty("id",UUID.randomUUID().toString());body.addProperty("slot",player.getInventory().getHeldItemSlot());
        try {body.addProperty("fingerprint",InventoryNbt.fingerprint(item.serializeAsBytes()));}
        catch(Exception error){
            plugin.hud.notice(player, plugin.languages.tr(player,
                "§c[Услуги] Не удалось прочитать этот предмет.",
                "[Economy] Cannot read this item. No repair request was sent."));
            return;
        }
        body.addProperty("key",item.getType().getKey().toString());body.addProperty("damage",damage.getDamage());body.addProperty("max_damage",max);
        plugin.getServer().getScheduler().runTaskAsynchronously(plugin,()->{
            var response=plugin.post(plugin.economyBase+"/repair/quote",body.toString(),plugin.requestTimeout);
            if(response==null||response.statusCode()!=200) {
                if (response!=null&&response.statusCode()==429) {
                    economyMessage(uuid, "Лимит на сегодня исчерпан (все 3 единицы починки использованы).", "All three repair units are used today.");
                } else {
                    economyMessage(uuid, "Не удалось оценить починку. Монеты не списаны.", "Cannot quote this repair. No coins were charged.");
                }
                return;
            }
            try {
                var quote=com.google.gson.JsonParser.parseString(response.body()).getAsJsonObject();
                body.addProperty("expected_price",quote.get("price").getAsLong());body.addProperty("expected_units",quote.get("units").getAsInt());body.addProperty("quote_expires",quote.get("quote_expires").getAsLong());
                plugin.repairQuotes.put(uuid,body);
                long qPrice = quote.get("price").getAsLong();
                int qUnits = quote.get("units").getAsInt();
                economyMessage(uuid,
                    "Стоимость починки: " + qPrice + " монет за " + qUnits + " ед. (по 25% прочности). На счету должно остаться не менее " + ServerRules.reserve(false) + " монет. Подтвердите в течение 60 с: /services repair confirm.",
                    "Repair quote: "+qPrice+" coins for "+qUnits+" quarter-durability units. Keep at least " + ServerRules.reserve(true) + " coins after payment. Use /services repair confirm within 60 seconds.");
            }catch(Exception error){
                economyMessage(uuid, "Не удалось прочитать ответ оценки. Монеты не списаны.", "Cannot read the repair quote. No coins were charged.");
            }
        });
    }
    private void syncEconomyServices() {
        if(!economyTasksRunning.compareAndSet(false,true))return;
        try {
            int sent=0;
            for(var entry:pendingRepairs.entrySet()) {
                if(sent++>=25)break;
                var response=plugin.post(plugin.economyBase+"/repair",entry.getValue(),plugin.requestTimeout);
                if(response==null||response.statusCode()>=500)break;
                int code=response.statusCode();
                String msgRu;
                String msgEn;
                if(code==200) {
                    String status=com.google.gson.JsonParser.parseString(response.body()).getAsJsonObject().get("status").getAsString();
                    switch(status) {
                        case "done" -> {
                            msgRu = "Эта починка уже выполнена. Повторного списания не было.";
                            msgEn = "This repair was already delivered. Your request was recovered without another charge.";
                        }
                        case "conflict" -> {
                            msgRu = "Предмет изменился — монеты за починку возвращены.";
                            msgEn = "This repair was refunded because the item changed. Your request was recovered without another charge.";
                        }
                        case "pending" -> {
                            msgRu = "Починка поставлена в очередь. Не убирайте предмет из слота.";
                            msgEn = "Repair is queued. Keep the original item in its slot until delivery.";
                        }
                        default -> throw new IOException("Unknown repair receipt status");
                    }
                }
                else if(code==402) { msgRu = "Недостаточно монет: после оплаты должен оставаться резерв " + ServerRules.reserve(false) + " монет."; msgEn = "Repair was not purchased: it must leave " + ServerRules.reserve(true) + " coins in your wallet."; }
                else if(code==412) { msgRu = "Расчёт починки изменился или истёк. Запросите /services repair заново."; msgEn = "Repair quote changed or expired. Use /services repair for a new quote."; }
                else if(code==409) { msgRu = "Другая починка уже выполняется или возник конфликт."; msgEn = "A repair is already pending, or this request conflicts. Check the original request."; }
                else if(code==429) { msgRu = "Лимит 3 единицы починки на сегодня исчерпан."; msgEn = "All three repair units are used today."; }
                else { msgRu = "Запрос починки отклонён. Повторите /services repair."; msgEn = "Repair request rejected. Use /services repair again."; }
                // Remove only after a definitive result. A lost response retains
                // the exact immutable ID, fields and quote for receipt recovery.
                Files.deleteIfExists(repairDirectory.resolve(entry.getKey()+".json"));
                pendingRepairs.remove(entry.getKey(),entry.getValue());economyMessage(entry.getKey(), msgRu, msgEn);
            }
            var response=plugin.post(plugin.economyBase+"/tasks/sync","{}",plugin.requestTimeout);
            if(response==null||response.statusCode()!=200||response.body().length()>1_000_000)return;
            for(var element:com.google.gson.JsonParser.parseString(response.body()).getAsJsonArray()) {
                String report=plugin.getServer().getScheduler().callSyncMethod(plugin,()->applyEconomyTask(element.getAsJsonObject())).get();
                if(report!=null) {
                    var accepted=plugin.post(plugin.economyBase+"/tasks/report",report,plugin.requestTimeout);
                    if(accepted==null||accepted.statusCode()!=200)break;
                }
            }
        }catch(Exception error){plugin.getLogger().warning("Economy delivery deferred: "+error.getClass().getSimpleName());}
        finally{economyTasksRunning.set(false);}
    }
    private String applyEconomyTask(com.google.gson.JsonObject task)throws Exception {
        UUID uuid=UUID.fromString(task.get("uuid").getAsString());
        String id=UUID.fromString(task.get("id").getAsString()).toString();
        Player player=plugin.getServer().getPlayer(uuid);
        if(player==null||!player.isOnline()||!plugin.isAuthenticated(player))return null;
        var key=new NamespacedKey(plugin,"economy_task");
        String saved=player.getPersistentDataContainer().getOrDefault(key,org.bukkit.persistence.PersistentDataType.STRING,"");
        com.google.gson.JsonObject result;
        boolean fresh=saved.isEmpty()||!com.google.gson.JsonParser.parseString(saved).getAsJsonObject().get("id").getAsString().equals(id);
        if(!fresh) result=com.google.gson.JsonParser.parseString(saved).getAsJsonObject();
        else {
            result=new com.google.gson.JsonObject();result.addProperty("id",id);result.addProperty("uuid",uuid.toString());result.addProperty("status","done");
            String kind=task.get("kind").getAsString();
            if(kind.equals("reward")) {
                int iron=task.get("iron").getAsInt(),bread=task.get("bread").getAsInt(),xp=task.get("xp").getAsInt();
                if(iron<0||iron>8||bread<0||bread>16||xp<0||xp>5)throw new IOException("Invalid economy reward");
                var empty=new ArrayList<Integer>();
                for(int i=0;i<36;i++){ItemStack existing=player.getInventory().getItem(i);if(existing==null||existing.isEmpty())empty.add(i);}
                if(empty.size()<(iron>0?1:0)+(bread>0?1:0))return null;
                int index=0;
                if(iron>0)player.getInventory().setItem(empty.get(index++),new ItemStack(org.bukkit.Material.IRON_INGOT,iron));
                if(bread>0)player.getInventory().setItem(empty.get(index),new ItemStack(org.bukkit.Material.BREAD,bread));
                if(xp>0)player.giveExp(xp);
            } else if(kind.equals("repair")) {
                int slot=task.get("slot").getAsInt(),before=task.get("damage").getAsInt(),max=task.get("max_damage").getAsInt(),units=task.get("units").getAsInt();
                if(slot<0||slot>40||max<1||max>10000||units<1||units>3)throw new IOException("Invalid repair task");
                ItemStack current=player.getInventory().getItem(slot);
                boolean matches=current!=null&&!current.isEmpty()&&current.getAmount()==1
                    &&current.getType().getKey().toString().equals(task.get("key").getAsString())
                    &&InventoryNbt.fingerprint(current.serializeAsBytes()).equals(task.get("fingerprint").getAsString());
                if(matches && current.getItemMeta() instanceof org.bukkit.inventory.meta.Damageable damage
                    &&damage.getDamage()==before && (damage.hasMaxDamage()?damage.getMaxDamage():current.getType().getMaxDurability())==max) {
                    ItemStack repaired=current.clone();var meta=(org.bukkit.inventory.meta.Damageable)repaired.getItemMeta();
                    meta.setDamage(Math.max(0,before-units*((max+3)/4)));repaired.setItemMeta(meta);player.getInventory().setItem(slot,repaired);
                }else result.addProperty("status","conflict");
            }else throw new IOException("Unknown economy task");
            player.getPersistentDataContainer().set(key,org.bukkit.persistence.PersistentDataType.STRING,result.toString());
        }
        player.saveData();
        Path file=plugin.getServer().getLevelDirectory().resolve("players/data").resolve(uuid+".dat");
        if(!result.toString().equals(InventoryNbt.read(Files.readAllBytes(file)).economyReceipt()))throw new IOException("Economy receipt not saved");
        plugin.inventoryPending.remove(uuid);plugin.inventoryAccepted.remove(uuid);plugin.inventoryAcceptedAt.remove(uuid);
        if(fresh) {
            boolean ok = result.get("status").getAsString().equals("done");
            player.sendMessage(ok
                ? plugin.languages.tr(player, "§a[Экономика] Награда за квест или починка доставлена!", "[Economy] Your quest rewards or repair were delivered.")
                : plugin.languages.tr(player, "§e[Экономика] Предмет для починки изменился — оплата будет возвращена.", "[Economy] The repair item changed. Your payment will be refunded."));
            plugin.hud.refreshPlayerBalanceNow(player.getUniqueId());
        }
        return result.toString();
    }
}
