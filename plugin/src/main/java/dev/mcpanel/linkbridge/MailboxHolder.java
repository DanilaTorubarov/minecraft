package dev.mcpanel.linkbridge;

import org.bukkit.inventory.Inventory;
import org.bukkit.inventory.InventoryHolder;

public final class MailboxHolder implements InventoryHolder {
    private final com.google.gson.JsonArray pendingList;
    private Inventory inventory;

    public MailboxHolder(com.google.gson.JsonArray pendingList) {
        this.pendingList = pendingList;
    }

    public com.google.gson.JsonArray getPendingList() { return pendingList; }
    public void setInventory(Inventory inventory) { this.inventory = inventory; }
    @Override public Inventory getInventory() { return inventory; }
}
