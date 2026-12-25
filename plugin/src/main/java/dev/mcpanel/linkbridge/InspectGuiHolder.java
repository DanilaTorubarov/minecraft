package dev.mcpanel.linkbridge;

import java.util.UUID;
import org.bukkit.inventory.Inventory;
import org.bukkit.inventory.InventoryHolder;

final class InspectGuiHolder implements InventoryHolder {
    final UUID targetUuid;
    final String targetName;
    final String mode; // "inv" or "ec"
    boolean offline;
    private Inventory inventory;

    InspectGuiHolder(UUID targetUuid, String targetName, String mode, boolean offline) {
        this.targetUuid = targetUuid;
        this.targetName = targetName;
        this.mode = mode;
        this.offline = offline;
    }

    public void setInventory(Inventory inventory) { this.inventory = inventory; }
    @Override public Inventory getInventory() { return inventory; }
}
