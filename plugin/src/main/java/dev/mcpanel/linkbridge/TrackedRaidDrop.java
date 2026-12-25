package dev.mcpanel.linkbridge;

import java.util.UUID;
import org.bukkit.Location;

public final class TrackedRaidDrop {
    public final String containerKey;
    public final UUID entityUuid;
    public final Location dropLocation;
    public TrackedRaidDrop(String containerKey, UUID entityUuid, Location dropLocation) {
        this.containerKey = containerKey;
        this.entityUuid = entityUuid;
        this.dropLocation = dropLocation;
    }
}
