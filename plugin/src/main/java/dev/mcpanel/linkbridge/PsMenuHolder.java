package dev.mcpanel.linkbridge;

import org.bukkit.inventory.Inventory;
import org.bukkit.inventory.InventoryHolder;

public final class PsMenuHolder implements InventoryHolder {
    private final com.google.gson.JsonArray blocks;
    private final long coinBalance;
    private Inventory inventory;

    public PsMenuHolder(com.google.gson.JsonArray blocks, long coinBalance) {
        this.blocks = blocks;
        this.coinBalance = coinBalance;
    }

    public com.google.gson.JsonArray getBlocks() { return blocks; }
    public long getCoinBalance() { return coinBalance; }
    public void setInventory(Inventory inventory) { this.inventory = inventory; }
    @Override public Inventory getInventory() { return inventory; }
}
