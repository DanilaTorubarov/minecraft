package dev.mcpanel.linkbridge;

import org.bukkit.inventory.Inventory;
import org.bukkit.inventory.InventoryHolder;

public final class RaidShopHolder implements InventoryHolder {
    private final long coinBalance;
    private Inventory inventory;

    public RaidShopHolder(long coinBalance) {
        this.coinBalance = coinBalance;
    }

    public long getCoinBalance() { return coinBalance; }
    public void setInventory(Inventory inventory) { this.inventory = inventory; }
    @Override public Inventory getInventory() { return inventory; }
}
