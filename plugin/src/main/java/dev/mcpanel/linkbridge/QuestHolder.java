package dev.mcpanel.linkbridge;

import net.kyori.adventure.text.Component;
import org.bukkit.inventory.Inventory;
import org.bukkit.inventory.InventoryHolder;

final class QuestHolder implements org.bukkit.inventory.InventoryHolder {
    private final org.bukkit.inventory.Inventory inventory;
    private final com.google.gson.JsonObject overview;
    private final int chapter;
    QuestHolder(int size, String title, com.google.gson.JsonObject overview, int chapter) {
        this.inventory = org.bukkit.Bukkit.createInventory(this, size, net.kyori.adventure.text.Component.text(title));
        this.overview = overview;
        this.chapter = chapter;
    }
    @Override public org.bukkit.inventory.Inventory getInventory() { return inventory; }
    com.google.gson.JsonObject getOverview() { return overview; }
    int getChapter() { return chapter; }
}
