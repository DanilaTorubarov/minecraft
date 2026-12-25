package dev.mcpanel.linkbridge;

import java.util.UUID;
import org.bukkit.Location;

public final class PrimedCharge {
    public final String zoneId;
    public final Location location;
    public final UUID planterUuid;
    public final String planterName;
    public int ticksRemaining;
    public PrimedCharge(String zoneId, Location location, UUID planterUuid, String planterName, int ticksRemaining) {
        this.zoneId = zoneId;
        this.location = location;
        this.planterUuid = planterUuid;
        this.planterName = planterName;
        this.ticksRemaining = ticksRemaining;
    }
}
