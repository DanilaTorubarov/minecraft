package dev.mcpanel.linkbridge;

import org.bukkit.inventory.Inventory;
import org.bukkit.inventory.InventoryHolder;

public final class MinesweeperHolder implements InventoryHolder {
    long balance;
    int betIndex;
    int minesPresetIndex;
    boolean busy;
    com.google.gson.JsonObject round;
    private Inventory inventory;

    public MinesweeperHolder(long balance, int betIndex, int minesPresetIndex, com.google.gson.JsonObject round) {
        this.balance = balance;
        this.betIndex = betIndex;
        this.minesPresetIndex = minesPresetIndex;
        this.round = round;
    }
    public void setInventory(Inventory inventory) { this.inventory = inventory; }
    @Override public Inventory getInventory() { return inventory; }
}
