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

                for (PlacedPrivateBlock pb : plugin.placedPrivateBlocks.values()) {
                    if (!pb.placed) continue;
                    if (!FuelRules.isInsideRenderedMap(pb.world, pb.x, pb.z)) continue;
                    PlacedPrivateBlock primary = pb.effectivePrimary();
                    int effRadius = Math.max(8, primary.radius);
                    long effFuel = primary.fuelSeconds;
                    String markerId = "core_" + pb.id;
                    String shapeId = "zone_" + pb.id;

                    int size = PrivateRules.radiusToSize(effRadius);
                    int chunks = PrivateRules.radiusToChunks(effRadius);
                    String fuelText = effFuel > 0
                            ? "<b style='color:#16a34a'>" + PrivateRules.timeLeft(effFuel, false) + " / " + PrivateRules.timeLeft(effFuel, true) + "</b>"
                            : "<b style='color:#ef4444'>закончилось / ran out</b>";

                    String detail = "<div style='font-family:sans-serif;padding:6px;min-width:180px;'>"
                            + "<b style='color:#0284c7;font-size:1.1em;'>Приват / Private #" + pb.blockIndex + "</b><br>"
                            + "<b>Владелец / Owner:</b> " + pb.ownerName + "<br>"
                            + "<b>Размер / Size:</b> " + size + "×" + size + " (" + chunks + "×" + chunks + " чанков / chunks)<br>"
                            + "<b>Топлива хватит на / Fuel left:</b> " + fuelText + "<br>"
                            + "<b>Координаты / Coordinates:</b> " + pb.x + ", " + pb.y + ", " + pb.z
                            + "</div>";

                    de.bluecolored.bluemap.api.markers.POIMarker poi = de.bluecolored.bluemap.api.markers.POIMarker.builder()
                            .label(pb.ownerName + " · #" + pb.blockIndex)
                            .position(new com.flowpowered.math.vector.Vector3d(pb.x + 0.5, pb.y + 1.2, pb.z + 0.5))
                            .detail(detail)
                            .build();
                    markerSet.getMarkers().put(markerId, poi);

                    if (effRadius > 0) {
                        de.bluecolored.bluemap.api.math.Shape shape = de.bluecolored.bluemap.api.math.Shape.createRect(
                                PrivateRules.minCoord(pb.x, effRadius), PrivateRules.minCoord(pb.z, effRadius),
                                PrivateRules.maxCoord(pb.x, effRadius) + 1, PrivateRules.maxCoord(pb.z, effRadius) + 1
                        );
                        de.bluecolored.bluemap.api.math.Color lineColor = effFuel > 0
                                ? new de.bluecolored.bluemap.api.math.Color(2, 132, 199, 0.9f)
                                : new de.bluecolored.bluemap.api.math.Color(239, 68, 68, 0.9f);
                        de.bluecolored.bluemap.api.math.Color fillColor = effFuel > 0
                                ? new de.bluecolored.bluemap.api.math.Color(56, 189, 248, 0.25f)
                                : new de.bluecolored.bluemap.api.math.Color(239, 68, 68, 0.2f);

                        de.bluecolored.bluemap.api.markers.ShapeMarker zone = de.bluecolored.bluemap.api.markers.ShapeMarker.builder()
                                .label(pb.ownerName + " · " + size + "×" + size)
                                .shape(shape, pb.y)
                                .lineColor(lineColor)
                                .fillColor(fillColor)
                                .lineWidth(2)
                                .depthTestEnabled(false)
                                .detail(detail)
                                .build();
                        if (plugin.spawnArea.zoneTouchesSpawn(plugin.getServer().getWorld(pb.world), pb.x, pb.z, effRadius)) {
                            int spawn = PrivateRules.SPAWN_RADIUS;
                            zone.getHoles().add(de.bluecolored.bluemap.api.math.Shape.createRect(
                                Math.max(-spawn, PrivateRules.minCoord(pb.x, effRadius)), Math.max(-spawn, PrivateRules.minCoord(pb.z, effRadius)),
                                Math.min(spawn, PrivateRules.maxCoord(pb.x, effRadius)) + 1, Math.min(spawn, PrivateRules.maxCoord(pb.z, effRadius)) + 1));
                            // The outline would still run around the part that was cut away.
                            zone.setLineColor(new de.bluecolored.bluemap.api.math.Color(0, 0, 0, 0f));
                        }
                        markerSet.getMarkers().put(shapeId, zone);
                    }
                }

                for (de.bluecolored.bluemap.api.BlueMapMap map : api.getMaps()) {
                    if (map.getWorld().getId().endsWith("overworld") || map.getId().contains("world")) {
                        map.getMarkerSets().put("private-territories", markerSet);
                    }
                }
            });
        } catch (Throwable ignored) {
        }
    }
}
