package dev.mcpanel.linkbridge;

import org.bukkit.inventory.Inventory;
import org.bukkit.inventory.InventoryHolder;

public final class LuckyChestHolder implements InventoryHolder {
    long balance;
    int betIndex;
    boolean spinning;
    /** Id of a spin the panel has not answered yet. */
    String unansweredSpin;
    String[] lastReels = new String[]{"diamond", "heart_of_the_sea", "trident"};
    long lastPayout = -1L;
    long lastMultX100 = 0L;
    private Inventory inventory;

    public LuckyChestHolder(long balance, int betIndex) {
        this.balance = balance;
        this.betIndex = betIndex;
    }
    public void setInventory(Inventory inventory) { this.inventory = inventory; }
    @Override public Inventory getInventory() { return inventory; }
}
