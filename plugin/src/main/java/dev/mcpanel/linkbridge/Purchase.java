package dev.mcpanel.linkbridge;

import java.util.UUID;
import org.bukkit.Location;

/** One purchase from the first request until the panel's final word. The panel puts
 *  the item into the delivery queue in the transaction that takes the coins, so
 *  nothing here has to survive a restart. {@code receipt} is only kept for travel. */
final class Purchase {
    final String id;
    final UUID uuid;
    final String kind;
    final int param;
    final Location destination;
    volatile String receipt;
    volatile boolean busy;
    volatile boolean delayed;

    Purchase(String id, UUID uuid, String kind, int param, Location destination) {
        this.id = id;
        this.uuid = uuid;
        this.kind = kind;
        this.param = param;
        this.destination = destination;
    }
}
