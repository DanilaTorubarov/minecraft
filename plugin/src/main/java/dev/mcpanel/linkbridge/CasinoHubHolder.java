package dev.mcpanel.linkbridge;

import org.bukkit.inventory.Inventory;
import org.bukkit.inventory.InventoryHolder;

public final class CasinoHubHolder implements InventoryHolder {
    private final long balance;
    private Inventory inventory;

    public CasinoHubHolder(long balance) {
        this.balance = balance;
    }
    public long getBalance() { return balance; }
    public void setInventory(Inventory inventory) { this.inventory = inventory; }
    @Override public Inventory getInventory() { return inventory; }
}
