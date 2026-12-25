package dev.mcpanel.linkbridge;

import org.bukkit.inventory.Inventory;
import org.bukkit.inventory.InventoryHolder;

final class BankGuiHolder implements org.bukkit.inventory.InventoryHolder {
    private org.bukkit.inventory.Inventory inventory;
    private final long pocketCoins;
    private final long bankCoins;
    private final boolean linked;
    private final String webAccount;

    BankGuiHolder(long pocketCoins, long bankCoins, boolean linked, String webAccount) {
        this.pocketCoins = pocketCoins;
        this.bankCoins = bankCoins;
        this.linked = linked;
        this.webAccount = webAccount;
    }

    public void setInventory(org.bukkit.inventory.Inventory inventory) { this.inventory = inventory; }
    @Override public org.bukkit.inventory.Inventory getInventory() { return inventory; }
    public long getPocketCoins() { return pocketCoins; }
    public long getBankCoins() { return bankCoins; }
    public boolean isLinked() { return linked; }
    public String getWebAccount() { return webAccount; }
}
