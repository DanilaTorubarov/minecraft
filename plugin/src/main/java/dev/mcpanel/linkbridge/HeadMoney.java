package dev.mcpanel.linkbridge;

import java.util.Map;
import java.util.Set;
import java.util.UUID;
import java.util.concurrent.ConcurrentHashMap;
import net.kyori.adventure.text.Component;
import net.kyori.adventure.text.format.NamedTextColor;
import org.bukkit.Location;
import org.bukkit.Material;
import org.bukkit.NamespacedKey;
import org.bukkit.Sound;
import org.bukkit.entity.Item;
import org.bukkit.entity.Player;
import org.bukkit.event.EventHandler;
import org.bukkit.event.EventPriority;
import org.bukkit.event.Listener;
import org.bukkit.event.entity.EntityPickupItemEvent;
import org.bukkit.event.entity.PlayerDeathEvent;
import org.bukkit.event.inventory.InventoryPickupItemEvent;
import org.bukkit.inventory.ItemStack;
import org.bukkit.inventory.meta.SkullMeta;
import org.bukkit.persistence.PersistentDataType;

/**
 * A player killed by another player drops their head with their pocket coins. Whoever picks the
 * head up gets the coins; the web bank is not touched. The panel holds the coins in between, under
 * an id written on the head.
 */
final class HeadMoney implements Listener {

    private final LinkBridgePlugin plugin;
    private final NamespacedKey idKey;
    /** Who the player was fighting when they left the game: that death has no killer. */
    private final Map<UUID, UUID> leftFight = new ConcurrentHashMap<>();
    /** Drops the panel has not confirmed yet, by head id. */
    private final Map<String, String> unconfirmed = new ConcurrentHashMap<>();
    private final Set<String> claiming = ConcurrentHashMap.newKeySet();

    HeadMoney(LinkBridgePlugin plugin) {
        this.plugin = plugin;
        this.idKey = new NamespacedKey(plugin, "head_money");
    }

    void leftDuringFight(UUID victim, UUID opponent) {
        leftFight.put(victim, opponent);
    }

    /** Before Statistics clears the combat tag, after SpawnArea decided that nothing is lost. */
    @EventHandler(priority = EventPriority.NORMAL, ignoreCancelled = true)
    public void onDeath(PlayerDeathEvent event) {
        Player victim = event.getEntity();
        UUID left = leftFight.remove(victim.getUniqueId());
        if (event.getKeepInventory() || plugin.staffMode.isStaffCharacter(victim)) return;
        UUID killer = killerOf(victim, left);
        if (killer == null || killer.equals(victim.getUniqueId())) return;

        String id = UUID.randomUUID().toString();
        var head = new ItemStack(Material.PLAYER_HEAD);
        head.editMeta(SkullMeta.class, meta -> {
            meta.setPlayerProfile(victim.getPlayerProfile());
            meta.getPersistentDataContainer().set(idKey, PersistentDataType.STRING, id);
        });
        Location place = victim.getLocation();
        Player online = plugin.getServer().getPlayer(killer);
        if (place.getY() < place.getWorld().getMinHeight() && online != null) place = online.getLocation();
        Item item = place.getWorld().dropItem(place.add(0, 0.5, 0), head);
        item.setInvulnerable(true);
        item.setUnlimitedLifetime(true);
        item.setCanMobPickup(false);
        item.setGlowing(true);
        item.customName(Component.text("☠ " + victim.getName(), NamedTextColor.GOLD));
        item.setCustomNameVisible(true);

        unconfirmed.put(id, "{\"id\":\"" + id + "\",\"victim\":\"" + victim.getUniqueId() + "\",\"killer\":\"" + killer + "\"}");
        plugin.getServer().getScheduler().runTaskAsynchronously(plugin, () -> confirmDrop(id, victim.getUniqueId(), 0));
    }

    private UUID killerOf(Player victim, UUID left) {
        if (left != null) return left;
        if (victim.getKiller() != null) return victim.getKiller().getUniqueId();
        PvpCombatTag tag = plugin.pvpCombatTags.get(victim.getUniqueId());
        return tag != null && tag.expiresAtMs() > System.currentTimeMillis() ? tag.opponentUuid() : null;
    }

    /** Safe to repeat: the panel takes the coins once per id. */
    private boolean confirmDrop(String id, UUID victim, int attempt) {
        String body = unconfirmed.get(id);
        if (body == null) return true;
        var response = plugin.post(plugin.internalBase + "/heads/drop", body, plugin.requestTimeout);
        if (response == null || response.statusCode() != 200) {
            if (attempt >= 0 && attempt < 60 && plugin.isEnabled()) {
                plugin.getServer().getScheduler().runTaskLaterAsynchronously(plugin, () -> confirmDrop(id, victim, attempt + 1), 100L);
            }
            return false;
        }
        if (unconfirmed.remove(id) == null) return true;
        long amount = com.google.gson.JsonParser.parseString(response.body()).getAsJsonObject().get("amount").getAsLong();
        if (amount <= 0 || !plugin.isEnabled()) return true;
        plugin.cachedBalances.remove(victim);
        plugin.getServer().getScheduler().runTask(plugin, () -> {
            Player player = plugin.getServer().getPlayer(victim);
            if (player == null) return;
            player.sendMessage(plugin.languages.tr(player,
                "§c☠ Вместе с вашей головой выпало §6" + ServerRules.number(amount, false) + " монет§c. Их получит тот, кто её подберёт.",
                "§c☠ Your head dropped with §6" + ServerRules.number(amount, true) + " coins§c. Whoever picks it up gets them."));
        });
        return true;
    }

    private String idOf(ItemStack stack) {
        return stack.getType() == Material.PLAYER_HEAD && stack.hasItemMeta()
            ? stack.getItemMeta().getPersistentDataContainer().get(idKey, PersistentDataType.STRING) : null;
    }

    @EventHandler(ignoreCancelled = true)
    public void onHopper(InventoryPickupItemEvent event) {
        if (idOf(event.getItem().getItemStack()) != null) event.setCancelled(true);
    }

    /** The head stays on the ground until the panel has paid, so no coins are lost on the way. */
    @EventHandler(priority = EventPriority.LOW, ignoreCancelled = true)
    public void onPickup(EntityPickupItemEvent event) {
        Item item = event.getItem();
        String id = idOf(item.getItemStack());
        if (id == null) return;
        event.setCancelled(true);
        if (!(event.getEntity() instanceof Player player) || !plugin.isAuthenticated(player)) return;
        item.setPickupDelay(40);
        if (plugin.staffMode.isStaffCharacter(player)) {
            plugin.hud.notice(player, plugin.languages.tr(player,
                "§cСлужебный персонаж не может забирать монеты игроков.",
                "§cA staff character cannot take players' coins."));
            return;
        }
        if (!claiming.add(id)) return;
        UUID uuid = player.getUniqueId();
        plugin.getServer().getScheduler().runTaskAsynchronously(plugin, () -> {
            java.net.http.HttpResponse<String> response = null;
            String unsent = unconfirmed.get(id);
            UUID victim = unsent == null ? null
                : UUID.fromString(com.google.gson.JsonParser.parseString(unsent).getAsJsonObject().get("victim").getAsString());
            if (victim == null || confirmDrop(id, victim, -1)) {
                response = plugin.post(plugin.internalBase + "/heads/claim", "{\"id\":\"" + id + "\",\"uuid\":\"" + uuid + "\"}", plugin.requestTimeout);
            }
            var answer = response;
            if (!plugin.isEnabled()) return;
            plugin.getServer().getScheduler().runTask(plugin, () -> {
                claiming.remove(id);
                finishClaim(player, item, answer);
            });
        });
    }

    private void finishClaim(Player player, Item item, java.net.http.HttpResponse<String> response) {
        int status = response == null ? 0 : response.statusCode();
        // 404 and 409: the coins are gone, but the head is still a head.
        if (status != 200 && status != 404 && status != 409) {
            if (player.isOnline()) plugin.hud.notice(player, plugin.languages.tr(player,
                "§cСейчас не получается забрать голову. Попробуйте ещё раз.",
                "§cThe head cannot be taken right now. Try again."));
            return;
        }
        if (item.isValid()) {
            ItemStack head = item.getItemStack();
            head.editMeta(meta -> meta.getPersistentDataContainer().remove(idKey));
            Location place = item.getLocation();
            item.remove();
            var rest = player.isOnline() && !player.isDead() ? player.getInventory().addItem(head) : Map.of(0, head);
            rest.values().forEach(left -> place.getWorld().dropItem(place, left));
        }
        if (status != 200) return;
        var json = com.google.gson.JsonParser.parseString(response.body()).getAsJsonObject();
        long amount = json.get("amount").getAsLong();
        plugin.cachedBalances.put(player.getUniqueId(), json.get("coins").getAsLong());
        if (amount <= 0 || !player.isOnline()) return;
        player.playSound(player.getLocation(), Sound.ENTITY_EXPERIENCE_ORB_PICKUP, 1.0f, 0.8f);
        player.sendMessage(plugin.languages.tr(player,
            "§a☠ Вы подобрали голову и получили §6" + ServerRules.number(amount, false) + " монет§a.",
            "§a☠ You picked up the head and got §6" + ServerRules.number(amount, true) + " coins§a."));
    }
}
