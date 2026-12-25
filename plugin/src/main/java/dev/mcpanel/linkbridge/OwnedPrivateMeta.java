package dev.mcpanel.linkbridge;

import java.util.List;
import java.util.UUID;

record OwnedPrivateMeta(
    String id,
    UUID ownerUuid,
    String ownerName,
    int blockIndex,
    boolean placed,
    String world,
    int x,
    int y,
    int z,
    int radius,
    int fuelTier,
    long t1,
    long t2,
    long t3,
    long t4,
    List<UUID> members
) {}
