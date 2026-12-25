package dev.mcpanel.linkbridge;

import org.bukkit.Color;
import org.bukkit.World;
import org.bukkit.entity.Player;

/** Players and zones on the web map. */
final class WebMap {

    private final LinkBridgePlugin plugin;

    private boolean blueMapVisibilityTaskStarted = false;

    WebMap(LinkBridgePlugin plugin) {
        this.plugin = plugin;
    }


    void updateBlueMapPlayerVisibility(Player player, boolean visible) {
        if (player == null) return;
        try {
            de.bluecolored.bluemap.api.BlueMapAPI.getInstance().ifPresent(api ->
                api.getWebApp().setPlayerVisibility(player.getUniqueId(), visible)
            );
        } catch (Throwable ignored) {}
    }

    void initBlueMapIntegration() {
        try {
            if (plugin.getServer().getPluginManager().getPlugin("BlueMap") != null) {
                de.bluecolored.bluemap.api.BlueMapAPI.onEnable(api -> {
                    plugin.getLogger().info("[BlueMap] BlueMap detected, initializing territory markers.");
                    updateBlueMapMarkers();
                    if (!blueMapVisibilityTaskStarted) {
                        blueMapVisibilityTaskStarted = true;
                        plugin.getServer().getScheduler().runTaskTimer(plugin, () -> {
                            try {
                                de.bluecolored.bluemap.api.BlueMapAPI.getInstance().ifPresent(bmApi -> {
                                    for (org.bukkit.entity.Player p : plugin.getServer().getOnlinePlayers()) {
                                        boolean inOverworld = p.getWorld().getEnvironment() == org.bukkit.World.Environment.NORMAL
                                                && !p.getWorld().getName().contains("mine");
                                        boolean inRenderBounds = Math.abs(p.getLocation().getX()) <= 1000.0
                                                && Math.abs(p.getLocation().getZ()) <= 1000.0;
                                        boolean onSurface = p.getLocation().getBlock().getLightFromSky() >= 4;
                                        bmApi.getWebApp().setPlayerVisibility(p.getUniqueId(), inOverworld && inRenderBounds && onSurface);
                                    }
                                });
                            } catch (Throwable ignored) {}
                        }, 20L, 20L);
                    }
                });
            }
        } catch (Throwable t) {
            plugin.getLogger().info("[BlueMap] BlueMap integration deferred: " + t.getMessage());
        }
    }

    public void updateBlueMapMarkers() {
        try {
            de.bluecolored.bluemap.api.BlueMapAPI.getInstance().ifPresent(api -> {
                de.bluecolored.bluemap.api.markers.MarkerSet markerSet = de.bluecolored.bluemap.api.markers.MarkerSet.builder()
                        .label("Приваты / Privates")
                        .toggleable(true)
                        .defaultHidden(false)
                        .build();

                // Joined cores work as one private in the game, so the map shows one zone and one pin.
                java.util.Map<PlacedPrivateBlock, java.util.List<PlacedPrivateBlock>> privates = new java.util.LinkedHashMap<>();
                for (PlacedPrivateBlock pb : plugin.placedPrivateBlocks.values()) {
                    if (!pb.placed || !FuelRules.isInsideRenderedMap(pb.world, pb.x, pb.z)) continue;
                    privates.computeIfAbsent(pb.effectivePrimary(), key -> new java.util.ArrayList<>()).add(pb);
                }
                privates.forEach((primary, cores) -> addPrivate(markerSet, primary, cores));

                for (de.bluecolored.bluemap.api.BlueMapMap map : api.getMaps()) {
                    if (map.getWorld().getId().endsWith("overworld") || map.getId().contains("world")) {
                        map.getMarkerSets().put("private-territories", markerSet);
                    }
                }
            });
        } catch (Throwable ignored) {
        }
    }

    /** Exactly the land the game protects: around every core of the private, or 3×3 around each without fuel. */
    static java.util.List<ZoneOutline.Box> protectedLand(PlacedPrivateBlock primary, java.util.List<PlacedPrivateBlock> cores) {
        int radius = Math.max(8, primary.radius);
        return cores.stream().map(core -> primary.fuelSeconds > 0
            ? new ZoneOutline.Box(PrivateRules.minCoord(core.x, radius), PrivateRules.minCoord(core.z, radius),
                PrivateRules.maxCoord(core.x, radius) + 1, PrivateRules.maxCoord(core.z, radius) + 1)
            : new ZoneOutline.Box(core.x - 1, core.z - 1, core.x + 2, core.z + 2)).toList();
    }

    private void addPrivate(de.bluecolored.bluemap.api.markers.MarkerSet markerSet, PlacedPrivateBlock primary,
                            java.util.List<PlacedPrivateBlock> cores) {
        cores.sort(java.util.Comparator.comparingInt(core -> core.blockIndex));
        PlacedPrivateBlock main = cores.contains(primary) ? primary : cores.getFirst();
        boolean fuelled = primary.fuelSeconds > 0;
        java.util.List<ZoneOutline.Box> land = protectedLand(primary, cores);
        String size;
        if (fuelled) {
            int width = land.stream().mapToInt(ZoneOutline.Box::maxX).max().orElse(0) - land.stream().mapToInt(ZoneOutline.Box::minX).min().orElse(0);
            int length = land.stream().mapToInt(ZoneOutline.Box::maxZ).max().orElse(0) - land.stream().mapToInt(ZoneOutline.Box::minZ).min().orElse(0);
            size = width + "×" + length;
        } else {
            size = "3×3";
        }
        String places = cores.stream().map(core -> core.x + ", " + core.y + ", " + core.z).collect(java.util.stream.Collectors.joining("<br>"));
        String detail = "<div style='font-family:sans-serif;padding:6px;min-width:180px;'>"
            + "<b style='color:#0284c7;font-size:1.1em;'>Приват / Private</b><br>"
            + "<b>Владелец / Owner:</b> " + primary.ownerName + "<br>"
            + "<b>Ядер вместе / Joined cores:</b> " + cores.size() + "<br>"
            + "<b>Размер / Size:</b> " + size + " блоков / blocks<br>"
            + "<b>Топлива хватит на / Fuel left:</b> " + (fuelled
                ? "<b style='color:#16a34a'>" + PrivateRules.timeLeft(primary.fuelSeconds, false) + " / " + PrivateRules.timeLeft(primary.fuelSeconds, true) + "</b>"
                : "<b style='color:#ef4444'>закончилось / ran out</b>") + "<br>"
            + "<b>Координаты / Coordinates:</b><br>" + places
            + "</div>";
        markerSet.getMarkers().put("core_" + main.id, de.bluecolored.bluemap.api.markers.POIMarker.builder()
            .label(primary.ownerName + " · " + size)
            .position(new com.flowpowered.math.vector.Vector3d(main.x + 0.5, main.y + 1.2, main.z + 0.5))
            .detail(detail)
            .build());

        int spawn = PrivateRules.SPAWN_RADIUS;
        boolean atSpawn = plugin.spawnArea.zoneTouchesSpawn(plugin.getServer().getWorld(main.world), main.x, main.z, Math.max(8, primary.radius))
            || cores.stream().anyMatch(core -> plugin.spawnArea.zoneTouchesSpawn(plugin.getServer().getWorld(core.world), core.x, core.z, Math.max(8, primary.radius)));
        int part = 0;
        for (ZoneOutline.Area area : ZoneOutline.of(land, atSpawn ? new ZoneOutline.Box(-spawn, -spawn, spawn + 1, spawn + 1) : null)) {
            var zone = de.bluecolored.bluemap.api.markers.ShapeMarker.builder()
                .label(primary.ownerName + " · " + size)
                .shape(shape(area.outer()), main.y)
                .lineColor(fuelled ? new de.bluecolored.bluemap.api.math.Color(2, 132, 199, 0.9f) : new de.bluecolored.bluemap.api.math.Color(239, 68, 68, 0.9f))
                .fillColor(fuelled ? new de.bluecolored.bluemap.api.math.Color(56, 189, 248, 0.25f) : new de.bluecolored.bluemap.api.math.Color(239, 68, 68, 0.2f))
                .lineWidth(2)
                .depthTestEnabled(false)
                .detail(detail)
                .build();
            for (java.util.List<ZoneOutline.Point> hole : area.holes()) zone.getHoles().add(shape(hole));
            markerSet.getMarkers().put("zone_" + main.id + (part == 0 ? "" : "_" + part), zone);
            part++;
        }
    }

    private static de.bluecolored.bluemap.api.math.Shape shape(java.util.List<ZoneOutline.Point> line) {
        return new de.bluecolored.bluemap.api.math.Shape(line.stream()
            .map(point -> new com.flowpowered.math.vector.Vector2d(point.x(), point.z())).toList());
    }
}
