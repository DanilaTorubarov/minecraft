package dev.mcpanel.linkbridge;

import java.nio.file.Files;
import java.io.IOException;
import java.util.ArrayList;
import java.util.List;
import java.util.Set;
import org.bukkit.Material;
import org.bukkit.World;
import org.bukkit.block.Block;

/** Builds the winter village at the spawn once. */
final class WinterVillage {

    private final LinkBridgePlugin plugin;


    WinterVillage(LinkBridgePlugin plugin) {
        this.plugin = plugin;
    }


    void buildWinterVillageSpawnIfNeeded() {
        plugin.getServer().getScheduler().runTaskLater(plugin, () -> {
            java.io.File marker = new java.io.File(plugin.getDataFolder(), ".winter_spawn_v4");
            if (marker.exists()) {
                return;
            }
            org.bukkit.World world = null;
            for (org.bukkit.World w : plugin.getServer().getWorlds()) {
                if (w.getEnvironment() == org.bukkit.World.Environment.NORMAL && !w.getName().contains("mine")) {
                    world = w;
                    break;
                }
            }
            if (world == null) {
                return;
            }

            java.io.File legacyMarker = new java.io.File(plugin.getDataFolder(), ".winter_spawn_v3");
            if (legacyMarker.exists()) {
                lowerExistingWinterVillage(world);
                try {
                    if (!plugin.getDataFolder().exists()) {
                        plugin.getDataFolder().mkdirs();
                    }
                    java.nio.file.Files.writeString(marker.toPath(), "v4\n");
                } catch (IOException ignored) {
                }
                return;
            }

            int baseY = Math.min(240, Math.max(64, Math.min(108, world.getHighestBlockYAt(0, 0))) + 70);

            // 1. Central Nordic plaza (r <= 16)
            for (int dx = -16; dx <= 16; dx++) {
                for (int dz = -16; dz <= 16; dz++) {
                    double dist = Math.hypot(dx, dz);
                    if (dist > 16.5) continue;
                    for (int y = baseY + 1; y <= baseY + 24; y++) {
                        world.getBlockAt(dx, y, dz).setType(Material.AIR, false);
                    }
                    for (int y = baseY - 6; y < baseY; y++) {
                        Block b = world.getBlockAt(dx, y, dz);
                        if (b.isEmpty() || b.isLiquid()) {
                            b.setType(Material.STONE, false);
                        }
                    }
                    Material floor;
                    if (dist <= 4.0) {
                        floor = Material.STONE_BRICKS;
                    } else if (dist <= 12.0) {
                        int h = Math.abs((dx * 31 + dz * 17) % 5);
                        floor = h == 0 ? Material.ANDESITE : (h % 2 == 0 ? Material.COBBLESTONE : Material.STONE_BRICKS);
                    } else {
                        floor = ((dx * dx + dz * dz) % 3 == 0) ? Material.SNOW_BLOCK : Material.COBBLESTONE;
                    }
                    world.getBlockAt(dx, baseY, dz).setType(floor, false);
                }
            }

            // 2. Central Winter Spruce Tree & Nordic Stone Ring
            for (int y = baseY + 1; y <= baseY + 14; y++) {
                world.getBlockAt(0, y, 0).setType(Material.SPRUCE_LOG, false);
            }
            for (int dy = 3; dy <= 14; dy++) {
                int r = dy <= 5 ? 4 : dy <= 8 ? 3 : dy <= 11 ? 2 : dy <= 13 ? 1 : 0;
                for (int dx = -r; dx <= r; dx++) {
                    for (int dz = -r; dz <= r; dz++) {
                        if (dx == 0 && dz == 0 && dy < 14) continue;
                        if (Math.abs(dx) + Math.abs(dz) > r + 1) continue;
                        Block leaf = world.getBlockAt(dx, baseY + dy, dz);
                        if (leaf.isEmpty()) {
                            leaf.setType(Material.SPRUCE_LEAVES, false);
                        }
                        if ((dx + dz + dy) % 6 == 0 && dy < 12) {
                            world.getBlockAt(dx, baseY + dy - 1, dz).setType(
                                    ((dx + dy) & 1) == 0 ? Material.LANTERN : Material.GLOWSTONE, false);
                        }
                    }
                }
            }
            world.getBlockAt(0, baseY + 15, 0).setType(Material.GLOWSTONE, false);
            world.getBlockAt(0, baseY + 16, 0).setType(Material.SNOW, false);

            // 4 Nordic brazier pillars around central plaza
            int[][] plazaPosts = { { -10, -10 }, { 10, -10 }, { -10, 10 }, { 10, 10 } };
            for (int[] p : plazaPosts) {
                placeNordicBrazier(world, p[0], baseY, p[1]);
            }

            // 3. Four wide Nordic roads (width 5, out to ±92) with braziers & grand gates
            for (int i = -92; i <= 92; i++) {
                for (int w = -2; w <= 2; w++) {
                    if (Math.abs(i) > 15) {
                        placeRoadTile(world, i, baseY, w);
                        placeRoadTile(world, w, baseY, i);
                    }
                }
                if (Math.abs(i) >= 24 && Math.abs(i) <= 84 && Math.abs(i) % 14 == 0) {
                    placeNordicBrazier(world, i, baseY, -3);
                    placeNordicBrazier(world, i, baseY, 3);
                    placeNordicBrazier(world, -3, baseY, i);
                    placeNordicBrazier(world, 3, baseY, i);
                }
            }
            placeArchway(world, 0, baseY, -92, true);
            placeArchway(world, 0, baseY, 92, true);
            placeArchway(world, -92, baseY, 0, false);
            placeArchway(world, 92, baseY, 0, false);

            // 4. Nordic Jarl's Longhouse (north centerpiece)
            buildNordicLonghouse(world, 0, baseY, -46);

            // 5. Nordic Watchtower (west) & Blacksmith Forge / Utility Hall (east)
            buildNordicWatchtower(world, -42, baseY, -18);
            buildUtilityStall(world, 36, baseY, -16);

            // 6. Ten Skyrim-style Nordic timber houses
            int[][] cottages = {
                { -56, -44 }, { 56, -44 },
                { -26, -24 }, { 26, -24 },
                { -54, 18 },  { 54, 18 },
                { -24, 24 },  { 24, 24 },
                { -58, 52 },  { 58, 52 },
            };
            for (int[] c : cottages) {
                buildWinterCottage(world, c[0], baseY, c[1]);
            }

            // 7. Two fenced Nordic wheat farms with hay bales
            buildNordicFarm(world, -34, baseY, 44);
            buildNordicFarm(world, 34, baseY, 44);

            // 8. Tall 2x2 snowy taiga pines framing the outer perimeter
            int[][] pines = {
                { -76, -72 }, { -42, -78 }, { 42, -78 }, { 76, -72 },
                { -82, -28 }, { 82, -28 },  { -82, 28 }, { 82, 28 },
                { -76, 74 },  { -36, 80 },  { 36, 80 },  { 76, 74 },
            };
            for (int[] p : pines) {
                placeGiantTaigaPine(world, p[0], baseY, p[1]);
            }

            // 9. Set world spawn at central plaza facing the Jarl's Longhouse
            world.setSpawnLocation(0, baseY + 1, 10);

            try {
                if (!plugin.getDataFolder().exists()) {
                    plugin.getDataFolder().mkdirs();
                }
                java.nio.file.Files.writeString(marker.toPath(), "v4\n");
            } catch (IOException ignored) {
            }
            plugin.getLogger().info("[Spawn] Built 200x200 Skyrim-style Nordic winter village spawn at (0, " + baseY + ", 0).");
        }, 40L);
    }

    private void lowerExistingWinterVillage(org.bukkit.World world) {
        int oldBaseY = world.getSpawnLocation().getBlockY() - 1;
        int newBaseY = oldBaseY - 30;
        record SavedBlock(int x, int y, int z, org.bukkit.block.data.BlockData data) {}
        List<SavedBlock> saved = new ArrayList<>();
        int minX = -96, maxX = 96, minZ = -96, maxZ = 96;
        int minY = oldBaseY - 6, maxY = oldBaseY + 19;
        for (int x = minX; x <= maxX; x++) {
            for (int z = minZ; z <= maxZ; z++) {
                for (int y = minY; y <= maxY; y++) {
                    Block block = world.getBlockAt(x, y, z);
                    if (!block.isEmpty()) {
                        saved.add(new SavedBlock(x, y, z, block.getBlockData().clone()));
                    }
                }
            }
        }
        for (SavedBlock block : saved) {
            world.getBlockAt(block.x, block.y, block.z).setType(Material.AIR, false);
        }
        for (SavedBlock block : saved) {
            if (block.y - 30 >= world.getMinHeight() && block.y - 30 < world.getMaxHeight()) {
                world.getBlockAt(block.x, block.y - 30, block.z).setBlockData(block.data, false);
            }
        }
        world.setSpawnLocation(0, newBaseY + 1, 10);
        plugin.getLogger().info("[Spawn] Lowered existing winter village from Y=" + oldBaseY + " to Y=" + newBaseY + " (" + saved.size() + " blocks).");
    }

    private void placeNordicBrazier(org.bukkit.World world, int x, int baseY, int z) {
        world.getBlockAt(x, baseY, z).setType(Material.STONE_BRICKS, false);
        world.getBlockAt(x, baseY + 1, z).setType(Material.STONE_BRICK_WALL, false);
        world.getBlockAt(x, baseY + 2, z).setType(Material.SPRUCE_FENCE, false);
        world.getBlockAt(x, baseY + 3, z).setType(Material.COBBLESTONE, false);
        world.getBlockAt(x, baseY + 4, z).setType(Material.CAMPFIRE, false);
    }

    private void buildNordicLonghouse(org.bukkit.World world, int cx, int baseY, int cz) {
        int halfW = 8;
        int halfL = 12;
        for (int dx = -halfW - 1; dx <= halfW + 1; dx++) {
            for (int dz = -halfL - 1; dz <= halfL + 1; dz++) {
                for (int y = baseY + 1; y <= baseY + 18; y++) {
                    world.getBlockAt(cx + dx, y, cz + dz).setType(Material.AIR, false);
                }
                for (int y = baseY - 6; y < baseY; y++) {
                    Block b = world.getBlockAt(cx + dx, y, cz + dz);
                    if (b.isEmpty() || b.isLiquid()) {
                        b.setType(Material.STONE_BRICKS, false);
                    }
                }
                world.getBlockAt(cx + dx, baseY, cz + dz).setType(
                        (Math.abs(dx) <= halfW && Math.abs(dz) <= halfL) ? Material.SPRUCE_PLANKS : Material.STONE_BRICKS, false);
            }
        }
        for (int dx = -halfW; dx <= halfW; dx++) {
            for (int dz = -halfL; dz <= halfL; dz++) {
                boolean edgeX = Math.abs(dx) == halfW;
                boolean edgeZ = Math.abs(dz) == halfL;
                if (!edgeX && !edgeZ) continue;
                boolean beam = (edgeX && Math.abs(dz) % 4 == 0) || (edgeZ && Math.abs(dx) % 4 == 0);
                for (int dy = 1; dy <= 5; dy++) {
                    Material m;
                    if (dy == 1) {
                        m = Material.STONE_BRICKS;
                    } else if (beam) {
                        m = Material.SPRUCE_LOG;
                    } else if (dy == 3 && (dz % 4 == 2 || Math.abs(dx) == 4) && !(dz == halfL && Math.abs(dx) <= 1)) {
                        m = Material.GLASS_PANE;
                    } else {
                        m = Material.DARK_OAK_PLANKS;
                    }
                    world.getBlockAt(cx + dx, baseY + dy, cz + dz).setType(m, false);
                }
            }
        }
        // Grand front entrance (south)
        for (int dx = -1; dx <= 1; dx++) {
            for (int dy = 1; dy <= 3; dy++) {
                world.getBlockAt(cx + dx, baseY + dy, cz + halfL).setType(Material.AIR, false);
            }
        }
        placeNordicBrazier(world, cx - 3, baseY, cz + halfL + 2);
        placeNordicBrazier(world, cx + 3, baseY, cz + halfL + 2);
        // Steep A-frame Nordic roof with snow ridge
        for (int layer = 0; layer <= halfW; layer++) {
            int span = halfW - layer;
            for (int dx = -span; dx <= span; dx++) {
                for (int dz = -halfL - 1; dz <= halfL + 1; dz++) {
                    Material roofMat = (Math.abs(dx) == span) ? Material.DARK_OAK_PLANKS : Material.SPRUCE_PLANKS;
                    world.getBlockAt(cx + dx, baseY + 6 + layer, cz + dz).setType(roofMat, false);
                    if (Math.abs(dx) == span && ((dx + dz) & 1) == 0) {
                        world.getBlockAt(cx + dx, baseY + 7 + layer, cz + dz).setType(Material.SNOW, false);
                    }
                }
            }
        }
        // Interior central hearth & Jarl's throne
        world.getBlockAt(cx, baseY + 1, cz).setType(Material.CAMPFIRE, false);
        world.getBlockAt(cx, baseY + 1, cz - 9).setType(Material.STONE_BRICKS, false);
        world.getBlockAt(cx, baseY + 2, cz - 9).setType(Material.DARK_OAK_STAIRS, false);
        world.getBlockAt(cx - 2, baseY + 2, cz - 8).setType(Material.LANTERN, false);
        world.getBlockAt(cx + 2, baseY + 2, cz - 8).setType(Material.LANTERN, false);
    }

    private void buildNordicWatchtower(org.bukkit.World world, int cx, int baseY, int cz) {
        int r = 4;
        for (int dx = -r - 1; dx <= r + 1; dx++) {
            for (int dz = -r - 1; dz <= r + 1; dz++) {
                for (int y = baseY + 1; y <= baseY + 20; y++) {
                    world.getBlockAt(cx + dx, y, cz + dz).setType(Material.AIR, false);
                }
                for (int y = baseY - 5; y < baseY; y++) {
                    Block b = world.getBlockAt(cx + dx, y, cz + dz);
                    if (b.isEmpty() || b.isLiquid()) {
                        b.setType(Material.COBBLESTONE, false);
                    }
                }
                world.getBlockAt(cx + dx, baseY, cz + dz).setType(Material.STONE_BRICKS, false);
            }
        }
        for (int dy = 1; dy <= 11; dy++) {
            for (int dx = -r; dx <= r; dx++) {
                for (int dz = -r; dz <= r; dz++) {
                    boolean edgeX = Math.abs(dx) == r;
                    boolean edgeZ = Math.abs(dz) == r;
                    if (!edgeX && !edgeZ) continue;
                    boolean corner = edgeX && edgeZ;
                    Material m = corner ? Material.SPRUCE_LOG : (dy <= 5 ? Material.STONE_BRICKS : Material.SPRUCE_PLANKS);
                    if (dy == 9 && (dx == 0 || dz == 0)) m = Material.AIR;
                    world.getBlockAt(cx + dx, baseY + dy, cz + dz).setType(m, false);
                }
            }
        }
        world.getBlockAt(cx, baseY + 1, cz + r).setType(Material.AIR, false);
        world.getBlockAt(cx, baseY + 2, cz + r).setType(Material.AIR, false);
        for (int layer = 0; layer <= r + 1; layer++) {
            int span = r + 1 - layer;
            for (int dx = -span; dx <= span; dx++) {
                for (int dz = -span; dz <= span; dz++) {
                    world.getBlockAt(cx + dx, baseY + 12 + layer, cz + dz).setType(Material.DARK_OAK_PLANKS, false);
                    if (Math.abs(dx) == span || Math.abs(dz) == span) {
                        world.getBlockAt(cx + dx, baseY + 13 + layer, cz + dz).setType(Material.SNOW, false);
                    }
                }
            }
        }
        world.getBlockAt(cx, baseY + 11, cz).setType(Material.LANTERN, false);
        world.getBlockAt(cx, baseY + 18, cz).setType(Material.LANTERN, false);
    }

    private void buildNordicFarm(org.bukkit.World world, int cx, int baseY, int cz) {
        int halfW = 6;
        int halfL = 5;
        for (int dx = -halfW; dx <= halfW; dx++) {
            for (int dz = -halfL; dz <= halfL; dz++) {
                for (int y = baseY + 1; y <= baseY + 6; y++) {
                    world.getBlockAt(cx + dx, y, cz + dz).setType(Material.AIR, false);
                }
                for (int y = baseY - 4; y < baseY; y++) {
                    Block b = world.getBlockAt(cx + dx, y, cz + dz);
                    if (b.isEmpty() || b.isLiquid()) {
                        b.setType(Material.DIRT, false);
                    }
                }
                boolean fence = Math.abs(dx) == halfW || Math.abs(dz) == halfL;
                if (fence) {
                    world.getBlockAt(cx + dx, baseY, cz + dz).setType(Material.COBBLESTONE, false);
                    if (!(dx == 0 && dz == halfL)) {
                        world.getBlockAt(cx + dx, baseY + 1, cz + dz).setType(Material.SPRUCE_FENCE, false);
                    }
                } else if (dx == 0) {
                    world.getBlockAt(cx + dx, baseY, cz + dz).setType(Material.WATER, false);
                } else {
                    world.getBlockAt(cx + dx, baseY, cz + dz).setType(Material.FARMLAND, false);
                    world.getBlockAt(cx + dx, baseY + 1, cz + dz).setType(Material.WHEAT, false);
                }
            }
        }
        world.getBlockAt(cx - halfW + 1, baseY + 1, cz - halfL + 1).setType(Material.HAY_BLOCK, false);
        world.getBlockAt(cx - halfW + 1, baseY + 2, cz - halfL + 1).setType(Material.HAY_BLOCK, false);
        world.getBlockAt(cx + halfW - 1, baseY + 1, cz - halfL + 1).setType(Material.COMPOSTER, false);
        placeLanternPost(world, cx - halfW, baseY, cz + halfL);
        placeLanternPost(world, cx + halfW, baseY, cz + halfL);
    }

    private void placeGiantTaigaPine(org.bukkit.World world, int x, int baseY, int z) {
        int height = 16;
        for (int y = baseY; y <= baseY + height; y++) {
            world.getBlockAt(x, y, z).setType(Material.SPRUCE_LOG, false);
            world.getBlockAt(x + 1, y, z).setType(Material.SPRUCE_LOG, false);
            world.getBlockAt(x, y, z + 1).setType(Material.SPRUCE_LOG, false);
            world.getBlockAt(x + 1, y, z + 1).setType(Material.SPRUCE_LOG, false);
        }
        for (int dy = 7; dy <= height + 2; dy++) {
            int r = dy <= 10 ? 3 : dy <= 14 ? 2 : 1;
            for (int dx = -r; dx <= r + 1; dx++) {
                for (int dz = -r; dz <= r + 1; dz++) {
                    if (dx >= 0 && dx <= 1 && dz >= 0 && dz <= 1 && dy <= height) continue;
                    Block leaf = world.getBlockAt(x + dx, baseY + dy, z + dz);
                    if (leaf.isEmpty()) {
                        leaf.setType(Material.SPRUCE_LEAVES, false);
                    }
                    Block above = world.getBlockAt(x + dx, baseY + dy + 1, z + dz);
                    if (above.isEmpty() && dy >= 12 && ((dx + dz) & 1) == 0) {
                        above.setType(Material.SNOW, false);
                    }
                }
            }
        }
    }

    private void placeRoadTile(org.bukkit.World world, int x, int baseY, int z) {
        for (int y = baseY + 1; y <= baseY + 8; y++) {
            world.getBlockAt(x, y, z).setType(Material.AIR, false);
        }
        for (int y = baseY - 4; y < baseY; y++) {
            Block b = world.getBlockAt(x, y, z);
            if (b.isEmpty() || b.isLiquid()) {
                b.setType(Material.STONE, false);
            }
        }
        int hash = Math.abs((x * 31 + z * 17) % 5);
        Material m = hash == 0 ? Material.SNOW_BLOCK : (hash % 2 == 0 ? Material.COBBLESTONE : Material.GRAVEL);
        world.getBlockAt(x, baseY, z).setType(m, false);
    }

    private void placeLanternPost(org.bukkit.World world, int x, int baseY, int z) {
        world.getBlockAt(x, baseY, z).setType(Material.COBBLESTONE, false);
        world.getBlockAt(x, baseY + 1, z).setType(Material.SPRUCE_FENCE, false);
        world.getBlockAt(x, baseY + 2, z).setType(Material.SPRUCE_FENCE, false);
        world.getBlockAt(x, baseY + 3, z).setType(Material.SPRUCE_FENCE, false);
        world.getBlockAt(x, baseY + 4, z).setType(Material.LANTERN, false);
    }

    private void placeArchway(org.bukkit.World world, int x, int baseY, int z, boolean alongX) {
        for (int side = -2; side <= 2; side += 4) {
            int px = alongX ? x + side : x;
            int pz = alongX ? z : z + side;
            for (int y = baseY; y <= baseY + 5; y++) {
                world.getBlockAt(px, y, pz).setType(Material.SPRUCE_LOG, false);
            }
        }
        for (int span = -2; span <= 2; span++) {
            int px = alongX ? x + span : x;
            int pz = alongX ? z : z + span;
            world.getBlockAt(px, baseY + 5, pz).setType(Material.SPRUCE_PLANKS, false);
            world.getBlockAt(px, baseY + 6, pz).setType(Material.SNOW, false);
        }
        world.getBlockAt(x, baseY + 4, z).setType(Material.LANTERN, false);
    }

    private void buildWinterCottage(org.bukkit.World world, int cx, int baseY, int cz) {
        for (int dx = -4; dx <= 4; dx++) {
            for (int dz = -4; dz <= 4; dz++) {
                for (int y = baseY + 1; y <= baseY + 10; y++) {
                    world.getBlockAt(cx + dx, y, cz + dz).setType(Material.AIR, false);
                }
                for (int y = baseY - 5; y < baseY; y++) {
                    Block b = world.getBlockAt(cx + dx, y, cz + dz);
                    if (b.isEmpty() || b.isLiquid()) {
                        b.setType(Material.COBBLESTONE, false);
                    }
                }
                world.getBlockAt(cx + dx, baseY, cz + dz).setType(
                        (Math.abs(dx) <= 3 && Math.abs(dz) <= 3) ? Material.SPRUCE_PLANKS : Material.SNOW_BLOCK, false);
            }
        }
        for (int dx = -3; dx <= 3; dx++) {
            for (int dz = -3; dz <= 3; dz++) {
                boolean edgeX = Math.abs(dx) == 3;
                boolean edgeZ = Math.abs(dz) == 3;
                if (!edgeX && !edgeZ) continue;
                boolean corner = edgeX && edgeZ;
                for (int dy = 1; dy <= 3; dy++) {
                    Material m;
                    if (corner) {
                        m = Material.SPRUCE_LOG;
                    } else if (dy == 2 && (dx == 0 || dz == 0) && !(dx == 0 && dz == 3)) {
                        m = Material.GLASS_PANE;
                    } else {
                        m = Material.SPRUCE_PLANKS;
                    }
                    world.getBlockAt(cx + dx, baseY + dy, cz + dz).setType(m, false);
                }
            }
        }
        // Doorway on south side
        world.getBlockAt(cx, baseY + 1, cz + 3).setType(Material.AIR, false);
        world.getBlockAt(cx, baseY + 2, cz + 3).setType(Material.AIR, false);
        // Pitched snow-covered roof
        for (int layer = 0; layer <= 3; layer++) {
            int span = 3 - layer;
            for (int dx = -span; dx <= span; dx++) {
                for (int dz = -3; dz <= 3; dz++) {
                    world.getBlockAt(cx + dx, baseY + 4 + layer, cz + dz).setType(Material.SPRUCE_PLANKS, false);
                    world.getBlockAt(cx + dx, baseY + 5 + layer, cz + dz).setType(Material.SNOW, false);
                }
            }
        }
        // Cozy interior utilities
        world.getBlockAt(cx - 2, baseY + 1, cz - 2).setType(Material.CRAFTING_TABLE, false);
        world.getBlockAt(cx - 1, baseY + 1, cz - 2).setType(Material.FURNACE, false);
        world.getBlockAt(cx + 2, baseY + 1, cz - 2).setType(Material.TORCH, false);
        world.getBlockAt(cx, baseY + 3, cz).setType(Material.LANTERN, false);
    }

    private void buildUtilityStall(org.bukkit.World world, int sx, int baseY, int sz) {
        for (int dx = -2; dx <= 2; dx++) {
            for (int dz = -1; dz <= 1; dz++) {
                for (int y = baseY + 1; y <= baseY + 5; y++) {
                    world.getBlockAt(sx + dx, y, sz + dz).setType(Material.AIR, false);
                }
                world.getBlockAt(sx + dx, baseY, sz + dz).setType(Material.STONE_BRICKS, false);
                world.getBlockAt(sx + dx, baseY + 4, sz + dz).setType(Material.SPRUCE_PLANKS, false);
                world.getBlockAt(sx + dx, baseY + 5, sz + dz).setType(Material.SNOW, false);
            }
        }
        world.getBlockAt(sx - 2, baseY + 1, sz - 1).setType(Material.SPRUCE_FENCE, false);
        world.getBlockAt(sx - 2, baseY + 2, sz - 1).setType(Material.SPRUCE_FENCE, false);
        world.getBlockAt(sx - 2, baseY + 3, sz - 1).setType(Material.SPRUCE_FENCE, false);
        world.getBlockAt(sx + 2, baseY + 1, sz - 1).setType(Material.SPRUCE_FENCE, false);
        world.getBlockAt(sx + 2, baseY + 2, sz - 1).setType(Material.SPRUCE_FENCE, false);
        world.getBlockAt(sx + 2, baseY + 3, sz - 1).setType(Material.SPRUCE_FENCE, false);
        world.getBlockAt(sx - 2, baseY + 1, sz + 1).setType(Material.CRAFTING_TABLE, false);
        world.getBlockAt(sx - 1, baseY + 1, sz + 1).setType(Material.FURNACE, false);
        world.getBlockAt(sx, baseY + 1, sz + 1).setType(Material.ANVIL, false);
        world.getBlockAt(sx + 1, baseY + 1, sz + 1).setType(Material.ENCHANTING_TABLE, false);
        world.getBlockAt(sx + 2, baseY + 1, sz + 1).setType(Material.ENDER_CHEST, false);
        world.getBlockAt(sx, baseY + 3, sz).setType(Material.LANTERN, false);
    }
}
