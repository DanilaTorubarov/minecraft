package dev.mcpanel.linkbridge;

import java.nio.file.Files;
import java.nio.file.Path;
import java.io.IOException;
import java.util.List;
import java.util.Locale;
import java.util.UUID;
import org.bukkit.Sound;
import org.bukkit.NamespacedKey;
import org.bukkit.block.Block;
import org.bukkit.entity.Player;
import org.bukkit.inventory.ItemStack;

/** The one delivery queue: takes items for the panel and hands them over. */
final class Deliveries {

    private final LinkBridgePlugin plugin;

    private final Object marketSyncLock = new Object();

    Deliveries(LinkBridgePlugin plugin) {
        this.plugin = plugin;
    }


    /** Escrow and delivery use a saved receipt containing the withdrawn item.
     * A lost HTTP acknowledgement therefore cannot remove or deliver it twice.
     *
     * Never run this on the server thread: it waits for `callSyncMethod` below,
     * and only the server thread can execute that task. A caller on the server
     * thread (for example a purchase callback) would deadlock the tick loop until
     * the watchdog kills the server, so such a call just hands the work over. */
    void syncMarketplace() {
        if (plugin.getServer().isPrimaryThread()) {
            plugin.getServer().getScheduler().runTaskAsynchronously(plugin, this::syncMarketplace);
            return;
        }
        syncMarketplaceOnce(null);
    }

    /** One pass over the queue, for everyone or for one player. Passes must not
     * overlap: the player keeps only the latest receipt, so a second pass holding
     * an already finished task would not recognise it and deliver it again. */
    private Pass syncMarketplaceOnce(UUID only) {
        synchronized (marketSyncLock) { return runMarketplacePass(only); }
    }

    /** Hands a waiting player everything queued for them now, not on the next timed
     * pass. False while something still waits, for example for a free slot. */
    boolean deliverNow(UUID uuid) {
        Pass pass = Pass.EMPTY;
        for (int i = 0; i < 45; i++) {
            pass = syncMarketplaceOnce(uuid);
            if (pass != Pass.APPLIED) break;
        }
        return pass != Pass.WAITING;
    }

    private Pass runMarketplacePass(UUID only) {
        Pass pass = Pass.EMPTY;
        try {
            var response = plugin.post(plugin.marketplaceUrl + "/sync",
                only == null ? "{}" : "{\"uuid\":\"" + only + "\"}", plugin.requestTimeout);
            if(response == null || response.statusCode()!=200 || response.body().length()>40_000_000) return Pass.WAITING;
            for(var element:com.google.gson.JsonParser.parseString(response.body()).getAsJsonArray()) {
                try {
                    var result = plugin.getServer().getScheduler().callSyncMethod(plugin, () -> applyMarketTask(element.getAsJsonObject())).get();
                    if(result == null) {
                        if(pass == Pass.EMPTY) pass = Pass.WAITING;
                    } else {
                        var accepted = plugin.post(plugin.marketplaceUrl + "/report", result, plugin.requestTimeout);
                        if(accepted == null || accepted.statusCode()!=200) return Pass.WAITING;
                        pass = Pass.APPLIED;
                    }
                } catch(Exception error) {
                    if(pass == Pass.EMPTY) pass = Pass.WAITING;
                    Throwable cause = (error instanceof java.util.concurrent.ExecutionException && error.getCause() != null)
                        ? error.getCause() : error;
                    plugin.getLogger().warning("Marketplace synchronization deferred: " + cause.getClass().getSimpleName()
                        + (cause.getMessage() != null ? " (" + cause.getMessage() + ")" : ""));
                }
            }
        } catch(Exception error) {
            plugin.getLogger().warning("Marketplace unavailable: " + error.getClass().getSimpleName());
            return Pass.WAITING;
        }
        return pass;
    }

    /** Before the shared queue, fuel and purchases kept receipts of their own. A delivery
     * that moved over while only its confirmation was missing must not be repeated. */
    private boolean handedOverBefore(Player player, com.google.gson.JsonObject spec) {
        var data = player.getPersistentDataContainer();
        var string = org.bukkit.persistence.PersistentDataType.STRING;
        if (spec.has("purchase") && spec.get("purchase").getAsString().equals(
            data.get(new NamespacedKey(plugin, "last_purchase"), string))) return true;
        return spec.has("fuel_delivery") && List.of(data.getOrDefault(
            new NamespacedKey(plugin, "fuel_deliveries"), string, "").split(",")).contains(spec.get("fuel_delivery").getAsString());
    }

    /** Builds one piece of what the panel described; null when the player already has it. */
    private ItemStack buildDelivery(Player player, com.google.gson.JsonObject spec) throws IOException {
        String lang = plugin.languages.getPlayerLang(player);
        UUID uuid = player.getUniqueId();
        return switch (spec.get("kind").getAsString()) {
            case "fuel" -> plugin.customItems.createFuelCrystalItem(spec.get("tier").getAsInt(), lang);
            case "pickaxe" -> plugin.customItems.createProspectorPickaxeItem(spec.get("tier").getAsInt(), lang, uuid);
            case "tnt" -> plugin.customItems.createRaidTntItem(1, lang);
            case "breach" -> plugin.customItems.createBreachChargeItem(1, lang);
            case "core" -> {
                int index = spec.get("block_index").getAsInt();
                var owned = plugin.ownedPrivateBlocks.putIfAbsent(uuid + ":" + index, new OwnedPrivateMeta(
                    spec.get("private_id").getAsString(), uuid, player.getName(), index, false,
                    "", 0, 0, 0, 8, 1, 0L, 0L, 0L, 0L, List.of()));
                plugin.privateOwnershipLoaded = true;
                // "/ps claim" may already have handed over this core.
                yield (owned != null && owned.placed()) || plugin.privateBlocks.hasCoreItemInInventory(player, index) ? null
                    : plugin.customItems.createProtectionCoreItem(index, uuid, player.getName(), lang);
            }
            default -> throw new IOException("Unknown delivery kind");
        };
    }

    private void announceDelivery(Player player, com.google.gson.JsonObject spec, int quantity) {
        boolean en = plugin.languages.isEnglish(player);
        long price = spec.has("price") ? spec.get("price").getAsLong() : 0;
        int tier = spec.has("tier") ? spec.get("tier").getAsInt() : 0;
        String message;
        Sound sound;
        switch (spec.get("kind").getAsString()) {
            case "fuel" -> {
                sound = Sound.ENTITY_ITEM_PICKUP;
                message = en
                    ? String.format(Locale.ROOT, "§a[Private] Received %dx Tier %d Fuel Crystal(s) withdrawn from the web panel!", quantity, tier)
                    : String.format(Locale.ROOT, "§a[Приват] Получен кристалл топлива %d ур. (%dx) с сайта!", tier, quantity);
            }
            case "core" -> {
                sound = Sound.ENTITY_PLAYER_LEVELUP;
                message = String.format(Locale.ROOT, en
                    ? "§a[Private] Purchased Private Block #%d for %,d coins! Place it to establish your zone."
                    : "§a[Приват] Куплено Ядро привата №%d за %,d монет! Поставьте его на землю для создания зоны.",
                    spec.get("block_index").getAsInt(), price);
            }
            case "pickaxe" -> {
                sound = Sound.ITEM_ARMOR_EQUIP_NETHERITE;
                message = String.format(Locale.ROOT, en ? "§a[Miners] Purchased %s for %,d coins!" : "§a[Шахтёры] Куплено «%s» за %,d монет!",
                    PickaxeRules.pickaxeName(tier, en), price);
            }
            case "tnt" -> {
                sound = Sound.ENTITY_TNT_PRIMED;
                message = String.format(Locale.ROOT, en
                    ? "§a[Raid] Purchased %dx Raid TNT for %,d coins! Place against enemy walls during a raid to break the base further!"
                    : "§a[Рейд] Куплено %d шт. Рейдового динамита за %,d монет! Ставьте у вражеских стен во время рейда!", quantity, price);
            }
            default -> {
                sound = Sound.ITEM_ARMOR_EQUIP_NETHERITE;
                message = String.format(Locale.ROOT, en
                    ? "§a[Raid] Purchased Breach Charge for %,d coins! Right-click on an enemy private zone to arm."
                    : "§a[Рейд] Пробивной заряд куплен за %,d монет! Нажмите ПКМ на блок в чужом привате для активации.", price);
            }
        }
        player.playSound(player.getLocation(), sound, 1.0f, 1.0f);
        player.sendMessage(message);
    }

    private String applyMarketTask(com.google.gson.JsonObject task) throws Exception {
        UUID uuid=UUID.fromString(task.get("uuid").getAsString());
        String id=task.get("id").getAsString(), kind=task.get("kind").getAsString();
        int quantity=task.get("quantity").getAsInt();
        if(!id.matches("[0-9a-f]{64}") || quantity<1 || quantity>230 || !(kind.equals("withdraw") || kind.equals("deliver"))) throw new IOException("Invalid market task");
        Player player=plugin.getServer().getPlayer(uuid);
        if(player!=null && (!player.isOnline() || !plugin.isAuthenticated(player))) return null;
        Path file=plugin.getServer().getLevelDirectory().resolve("players/data").resolve(uuid+".dat");
        InventoryNbt nbt=null;
        String receipt;
        var key=new NamespacedKey(plugin,"marketplace");
        if(player!=null) receipt=player.getPersistentDataContainer().getOrDefault(key,org.bukkit.persistence.PersistentDataType.STRING,"");
        else {
            if(!Files.isRegularFile(file)) return null;
            nbt=InventoryNbt.read(Files.readAllBytes(file));
            receipt=nbt.marketReceipt();
        }
        com.google.gson.JsonObject result, delivered=null;
        if(!receipt.isEmpty() && com.google.gson.JsonParser.parseString(receipt).getAsJsonObject().get("id").getAsString().equals(id)) {
            result=com.google.gson.JsonParser.parseString(receipt).getAsJsonObject();
        } else {
            // On the death screen the inventory is thrown away at respawn: wait for it.
            if(player!=null ? player.isDead() : nbt.dead()) return null;
            result=new com.google.gson.JsonObject(); result.addProperty("id",id); result.addProperty("uuid",uuid.toString());
            result.addProperty("status","done");
            int slot;
            if(kind.equals("withdraw")) {
                slot=task.get("slot").getAsInt();
                if(slot<0 || slot>40) throw new IOException("Invalid market slot");
                ItemStack current=player!=null ? player.getInventory().getItem(slot) : nbt.slots().containsKey(slot) ? ItemStack.deserializeBytes(nbt.itemBytes(nbt.slots().get(slot))) : null;
                String expected=task.get("fingerprint").getAsString();
                if(current==null || current.isEmpty() || current.getAmount()<quantity || !expected.equals(InventoryNbt.fingerprint(current.serializeAsBytes()))) {
                    result.addProperty("status","conflict");
                } else {
                    ItemStack escrow=current.clone(); escrow.setAmount(quantity);
                    String bytes=java.util.Base64.getEncoder().encodeToString(escrow.serializeAsBytes());
                    // NBT strings have a 65535-byte encoding limit, including
                    // our receipt. Fail before changing an oversized stack.
                    if(bytes.length()>60000) result.addProperty("status","conflict");
                    else {
                        result.addProperty("item_bytes",bytes);
                        ItemStack left=current.clone(); left.setAmount(current.getAmount()-quantity);
                        if(player!=null) player.getInventory().setItem(slot,left.isEmpty()?null:left);
                        else nbt.replaceMarketItem(slot,left.isEmpty()?null:InventoryNbt.read(left.serializeAsBytes()).root);
                    }
                }
            } else {
                final ItemStack current;
                com.google.gson.JsonObject spec=task.has("spec") && task.get("spec").isJsonObject() ? task.getAsJsonObject("spec") : null;
                if(spec!=null) {
                    // Only built for someone who is there: names and lore follow their language.
                    if(player==null) return null;
                    current=handedOverBefore(player,spec) ? null : buildDelivery(player,spec);
                } else {
                    String bytes=task.get("item_bytes").getAsString();
                    if(bytes.length()>60000) throw new IOException("Market item too large");
                    current=ItemStack.deserializeBytes(java.util.Base64.getDecoder().decode(bytes));
                    if(current.isEmpty() || current.getMaxStackSize()<1) throw new IOException("Invalid market stack");
                }
                if(current!=null) {
                    var offlineSlots=nbt==null?null:nbt.slots();
                    var stored=new ItemStack[36];
                    for(int i=0;i<36;i++) {
                        stored[i]=player!=null ? player.getInventory().getItem(i)
                            : offlineSlots.containsKey(i) ? ItemStack.deserializeBytes(nbt.itemBytes(offlineSlots.get(i))) : null;
                    }
                    // Never drop or overwrite items. Find room for all of it before
                    // making the first change, then save one receipt.
                    int max=current.getMaxStackSize();
                    int[] added=DeliveryRules.place(quantity,max,i -> stored[i]==null || stored[i].isEmpty() ? 0
                        : max>1 && stored[i].isSimilar(current) ? stored[i].getAmount() : -1);
                    if(added==null) return null;
                    for(int i=0;i<36;i++) {
                        if(added[i]==0) continue;
                        boolean empty=stored[i]==null || stored[i].isEmpty();
                        ItemStack part=empty ? current.clone() : stored[i].clone();
                        part.setAmount(added[i]+(empty ? 0 : stored[i].getAmount()));
                        if(player!=null) player.getInventory().setItem(i,part);
                        else nbt.replaceMarketItem(i,InventoryNbt.read(part.serializeAsBytes()).root);
                    }
                }
                if(spec!=null) delivered=spec;
            }
            if(player!=null) player.getPersistentDataContainer().set(key,org.bukkit.persistence.PersistentDataType.STRING,result.toString());
            else { nbt.marketReceipt(result.toString()); nbt.save(file); }
        }
        String snapshot;
        if(player!=null) {
            player.saveData();
            if(!result.toString().equals(InventoryNbt.read(Files.readAllBytes(file)).marketReceipt())) throw new IOException("Market receipt not saved");
            snapshot=plugin.inventories.inventorySnapshot(player);
            if(delivered!=null) announceDelivery(player,delivered,quantity);
        } else {
            String[] slots=new String[41]; java.util.Arrays.fill(slots,"null");
            // Build from the committed file, retaining every unrelated item.
            for(var entry:nbt.slots().entrySet()) slots[entry.getKey()]=plugin.inventories.slotJson(ItemStack.deserializeBytes(nbt.itemBytes(entry.getValue())));
            snapshot="{\"slots\":["+String.join(",",slots)+"]}";
        }
        plugin.inventoryPending.remove(uuid); plugin.inventoryAccepted.remove(uuid); plugin.inventoryAcceptedAt.remove(uuid);
        result.add("slots",com.google.gson.JsonParser.parseString(snapshot).getAsJsonObject().get("slots"));
        return result.toString();
    }
}
