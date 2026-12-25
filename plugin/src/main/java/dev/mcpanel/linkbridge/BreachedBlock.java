package dev.mcpanel.linkbridge;

import org.bukkit.Location;

public final class BreachedBlock {
    public final Location location;
    public final org.bukkit.block.data.BlockData blockData;
    public final SignSnapshot signSnapshot;
    public BreachedBlock(Location location, org.bukkit.block.data.BlockData blockData) {
        this(location, blockData, null);
    }
    public BreachedBlock(Location location, org.bukkit.block.data.BlockData blockData, SignSnapshot signSnapshot) {
        this.location = location;
        this.blockData = blockData;
        this.signSnapshot = signSnapshot;
    }
}
