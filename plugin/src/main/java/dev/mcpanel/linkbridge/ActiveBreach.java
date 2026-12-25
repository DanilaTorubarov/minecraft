package dev.mcpanel.linkbridge;

import java.util.List;
import java.util.Map;
import java.util.Set;
import java.util.UUID;
import java.util.concurrent.ConcurrentHashMap;
import java.util.concurrent.CopyOnWriteArrayList;
import net.kyori.adventure.text.Component;
import org.bukkit.Color;
import org.bukkit.Location;

public final class ActiveBreach {
    public final String coreKey;
    public volatile long expiresAtMs;
    public final Map<String, BreachedBlock> restoredBlocksByKey = new ConcurrentHashMap<>();
    public final Map<String, Location> raiderPlacedBlocks = new ConcurrentHashMap<>();
    public final Map<String, UUID> raiderPlacedBy = new ConcurrentHashMap<>();
    public final List<TrackedRaidDrop> trackedDrops = new java.util.concurrent.CopyOnWriteArrayList<>();
    public final Map<String, Location> explodedContainerLocations = new ConcurrentHashMap<>();
    public final net.kyori.adventure.bossbar.BossBar raidBossBar;
    public final net.kyori.adventure.bossbar.BossBar raidBossBarEn;
    public final Set<UUID> bossBarViewers = ConcurrentHashMap.newKeySet();
    public final Map<UUID, Boolean> bossBarViewerEn = new ConcurrentHashMap<>();
    public ActiveBreach(String coreKey, long expiresAtMs) {
        this.coreKey = coreKey;
        this.expiresAtMs = expiresAtMs;
        this.raidBossBar = net.kyori.adventure.bossbar.BossBar.bossBar(
            Component.text("§c§l⚔ РЕЙД ПРИВАТА"),
            1.0f,
            net.kyori.adventure.bossbar.BossBar.Color.RED,
            net.kyori.adventure.bossbar.BossBar.Overlay.PROGRESS
        );
        this.raidBossBarEn = net.kyori.adventure.bossbar.BossBar.bossBar(
            Component.text("§c§l⚔ BASE RAID"),
            1.0f,
            net.kyori.adventure.bossbar.BossBar.Color.RED,
            net.kyori.adventure.bossbar.BossBar.Overlay.PROGRESS
        );
    }
    public boolean recordIfAbsent(String key, BreachedBlock block) {
        if (key == null || block == null) return false;
        // What a raider put here, their water above all, is not part of the base.
        if (raiderPlacedBlocks.containsKey(key)) return false;
        return restoredBlocksByKey.putIfAbsent(key, block) == null;
    }
}
