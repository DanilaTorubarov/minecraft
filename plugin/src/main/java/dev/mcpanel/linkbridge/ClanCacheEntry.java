package dev.mcpanel.linkbridge;

import java.util.Set;
import java.util.UUID;

public record ClanCacheEntry(
    UUID id,
    String tag,
    String name,
    UUID leaderUuid,
    long coins,
    ClanHome home,
    Set<UUID> members,
    Set<String> allies,
    Set<String> truces,
    Set<String> wars,
    boolean friendlyFire
) {
    public ClanCacheEntry(
        UUID id,
        String tag,
        String name,
        UUID leaderUuid,
        long coins,
        ClanHome home,
        Set<UUID> members,
        Set<String> allies,
        Set<String> truces,
        Set<String> wars
    ) {
        this(id, tag, name, leaderUuid, coins, home, members, allies, truces, wars, false);
    }
}
