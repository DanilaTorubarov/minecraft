package dev.mcpanel.linkbridge;

import net.kyori.adventure.text.Component;
import org.bukkit.Sound;
import org.bukkit.entity.Player;
import org.bukkit.event.EventHandler;
import org.bukkit.event.EventPriority;
import org.bukkit.event.Listener;
import org.bukkit.event.inventory.InventoryClickEvent;
import org.bukkit.event.inventory.InventoryDragEvent;
import org.bukkit.event.inventory.InventoryType;
import org.bukkit.event.player.PlayerDropItemEvent;
import org.bukkit.inventory.InventoryHolder;
import org.bukkit.inventory.ItemStack;

/** Clicks in the menus and the guard for protection cores in containers. */
final class Menus implements Listener {

    private final LinkBridgePlugin plugin;


    Menus(LinkBridgePlugin plugin) {
        this.plugin = plugin;
    }


    @EventHandler
    public void onDynamicGuiClick(InventoryClickEvent event) {
        if (!(event.getWhoClicked() instanceof Player player)) return;
        InventoryHolder holder = event.getInventory().getHolder();

        if (holder instanceof InspectGuiHolder inspectHolder) {
            // Strict read-only: cancel every click in both top and bottom inventories.
            event.setCancelled(true);
            if (event.getClickedInventory() != event.getInventory()) return;
            int slot = event.getSlot();
            if ("inv".equals(inspectHolder.mode) && slot == 49) {
                player.playSound(player.getLocation(), Sound.UI_BUTTON_CLICK, 0.7f, 1.2f);
                plugin.inventories.openInspectByUuid(player, inspectHolder.targetUuid, inspectHolder.targetName, "ec");
            } else if ("ec".equals(inspectHolder.mode) && slot == 31) {
                player.playSound(player.getLocation(), Sound.UI_BUTTON_CLICK, 0.7f, 1.2f);
                plugin.inventories.openInspectByUuid(player, inspectHolder.targetUuid, inspectHolder.targetName, "inv");
            }
            return;
        }

        if (holder instanceof ServerMenuHolder) {
            event.setCancelled(true);
            if (event.getClickedInventory() != event.getInventory()) return;
            plugin.serverMenu.handleClick(player, event.getSlot());
            return;
        }
        if (holder instanceof PsMenuHolder psHolder) {
            event.setCancelled(true);
            if (event.getClickedInventory() != event.getInventory()) return;
            plugin.privateCommands.handlePsMenuClick(player, psHolder, event.getSlot());
            return;
        }
        if (holder instanceof MinerShopHolder shopHolder) {
            event.setCancelled(true);
            if (event.getClickedInventory() != event.getInventory()) return;
            plugin.mining.handleMinerShopClick(player, shopHolder, event.getSlot());
            return;
        }
        if (holder instanceof MineConfirmHolder) {
            event.setCancelled(true);
            if (event.getClickedInventory() != event.getInventory()) return;
            int slot = event.getSlot();
            if (slot == 11) {
                player.closeInventory();
                plugin.mining.executeMineEnter(player);
            } else if (slot == 15) {
                player.closeInventory();
                player.playSound(player.getLocation(), Sound.UI_BUTTON_CLICK, 0.7f, 0.8f);
            }
            return;
        }
        if (holder instanceof RaidShopHolder raidHolder) {
            event.setCancelled(true);
            if (event.getClickedInventory() != event.getInventory()) return;
            plugin.raidShop.handleRaidShopClick(player, raidHolder, event.getSlot());
            return;
        }
        if (holder instanceof MailboxHolder mailHolder) {
            event.setCancelled(true);
            if (event.getClickedInventory() != event.getInventory()) return;
            plugin.mailbox.handleMailboxClick(player, mailHolder, event.getSlot());
            return;
        }
        if (holder instanceof CasinoHubHolder hubHolder) {
            event.setCancelled(true);
            if (event.getClickedInventory() != event.getInventory()) return;
            plugin.casino.handleCasinoHubClick(player, hubHolder, event.getSlot());
            return;
        }
        if (holder instanceof LuckyChestHolder chestHolder) {
            event.setCancelled(true);
            if (event.getClickedInventory() != event.getInventory()) return;
            plugin.casino.handleLuckyChestClick(player, chestHolder, event.getSlot());
            return;
        }
        if (holder instanceof MinesweeperHolder minesHolder) {
            event.setCancelled(true);
            if (event.getClickedInventory() != event.getInventory()) return;
            plugin.casino.handleMinesweeperClick(player, minesHolder, event.getSlot());
            return;
        }
    }

    @EventHandler
    public void onDynamicGuiDrag(InventoryDragEvent event) {
        InventoryHolder holder = event.getInventory().getHolder();
        if (holder instanceof ServerMenuHolder || holder instanceof PsMenuHolder || holder instanceof MinerShopHolder
                || holder instanceof MineConfirmHolder
                || holder instanceof RaidShopHolder || holder instanceof MailboxHolder
                || holder instanceof InspectGuiHolder || holder instanceof CasinoHubHolder
                || holder instanceof LuckyChestHolder || holder instanceof MinesweeperHolder) {
            event.setCancelled(true);
            return;
        }
        if (event.getView().getTopInventory().getType() != InventoryType.CRAFTING) {
            for (ItemStack moved : event.getNewItems().values()) {
                if (plugin.customItems.isProtectionCoreItem(moved)) {
                    event.setCancelled(true);
                    return;
                }
            }
            if (plugin.customItems.isProtectionCoreItem(event.getOldCursor())) {
                event.setCancelled(true);
            }
        }
    }

    @EventHandler(priority = EventPriority.HIGHEST, ignoreCancelled = true)
    public void onProtectionCoreInventoryGuard(InventoryClickEvent event) {
        if (!(event.getWhoClicked() instanceof Player player)) return;
        if (event.getView().getTopInventory().getType() == InventoryType.CRAFTING) return;
        ItemStack current = event.getCurrentItem();
        ItemStack cursor = event.getCursor();
        ItemStack hotbar = (event.getClick() == org.bukkit.event.inventory.ClickType.NUMBER_KEY && event.getHotbarButton() >= 0)
            ? player.getInventory().getItem(event.getHotbarButton())
            : null;
        if (plugin.customItems.isProtectionCoreItem(current) || plugin.customItems.isProtectionCoreItem(cursor) || plugin.customItems.isProtectionCoreItem(hotbar)) {
            event.setCancelled(true);
            player.sendActionBar(Component.text(plugin.languages.tr(player,
                "§c[Приват] Ядро привата нельзя перекладывать в контейнеры!",
                "§c[Private] Protection Cores cannot be stored in containers!")));
        }
    }

    @EventHandler(priority = EventPriority.HIGHEST, ignoreCancelled = true)
    public void onProtectionCoreDropGuard(PlayerDropItemEvent event) {
        ItemStack dropped = event.getItemDrop().getItemStack();
        if (plugin.customItems.isProtectionCoreItem(dropped)) {
            event.setCancelled(true);
            event.getPlayer().sendActionBar(Component.text(plugin.languages.tr(event.getPlayer(),
                "§c[Приват] Ядро привата нельзя выбросить — оно привязано к вашему аккаунту.",
                "§c[Private] Protection Cores are soulbound and cannot be dropped.")));
        }
    }
}
