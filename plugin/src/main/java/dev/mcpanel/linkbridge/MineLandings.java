package dev.mcpanel.linkbridge;

import java.util.ArrayDeque;
import java.util.Deque;
import java.util.concurrent.ThreadLocalRandom;
import java.util.function.Consumer;
import org.bukkit.Location;
import org.bukkit.Material;
import org.bukkit.World;
import org.bukkit.block.Block;

/**
 * Places where a mine trip starts. New land takes the server up to a second to make, so a few
 * places are found ahead of time, in the background, and nobody has to wait for it.
 */
final class MineLandings {

    private static final int STOCK = 5;
    private static final int TRIES = 12;

    private final LinkBridgePlugin plugin;
    /** Main thread only. */
    private final Deque<Location> ready = new ArrayDeque<>();
    private boolean searching;

    MineLandings(LinkBridgePlugin plugin) {
        this.plugin = plugin;
    }

    /** Every second: looks for one more place while there are too few. */
    void refill() {
        World world = plugin.getServer().getWorld("mine_world");
        if (world == null || searching || ready.size() >= STOCK) return;
        searching = true;
        search(world, TRIES, place -> {
            searching = false;
            ready.addLast(place);
        });
    }

    /** Gives a place whose land is loaded, on the main thread. */
    void take(World world, Consumer<Location> then) {
        Location place = ready.pollFirst();
        if (place == null) {
            search(world, TRIES, then);
            return;
        }
        load(world, place.getBlockX() >> 4, place.getBlockZ() >> 4, () -> {
            if (isSafeCaveSpot(place)) then.accept(place);
            else search(world, TRIES, then);
        });
    }

    /** Puts back a place nobody used. */
    void giveBack(Location place) {
        ready.addFirst(place);
    }

    int stock() { return ready.size(); }

    private void load(World world, int chunkX, int chunkZ, Runnable then) {
        world.getChunksAtAsync(chunkX - 1, chunkZ - 1, chunkX + 1, chunkZ + 1, false, then);
    }

    private void search(World world, int triesLeft, Consumer<Location> then) {
        ThreadLocalRandom rng = ThreadLocalRandom.current();
        // A random direction, 250 to 4,000 blocks from the centre.
        double angle = rng.nextDouble() * 2.0 * Math.PI;
        double distance = 250.0 + rng.nextDouble() * 3750.0;
        int chunkX = (int) (distance * Math.cos(angle)) >> 4;
        int chunkZ = (int) (distance * Math.sin(angle)) >> 4;
        load(world, chunkX, chunkZ, () -> {
            Location found = findCave(world, chunkX, chunkZ);
            if (found != null) then.accept(found);
            else if (triesLeft > 1) search(world, triesLeft - 1, then);
            else then.accept(carve(world, (chunkX << 4) + 8, (chunkZ << 4) + 8));
        });
    }

    private Location findCave(World world, int chunkX, int chunkZ) {
        ThreadLocalRandom rng = ThreadLocalRandom.current();
        int bottom = Math.max(world.getMinHeight() + 8, -55);
        for (int sample = 0; sample < 24; sample++) {
            int x = (chunkX << 4) + rng.nextInt(16);
            int z = (chunkZ << 4) + rng.nextInt(16);
            for (int y = Math.min(world.getHighestBlockYAt(x, z) - 14, 45); y >= bottom; y--) {
                Location candidate = new Location(world, x + 0.5, y, z + 0.5);
                if (isSafeCaveSpot(candidate)) return candidate;
            }
        }
        return null;
    }

    /** No cave anywhere: a small lit room. */
    private Location carve(World world, int cx, int cz) {
        int cy = 12;
        for (int dx = -3; dx <= 3; dx++) {
            for (int dz = -3; dz <= 3; dz++) {
                world.getBlockAt(cx + dx, cy - 1, cz + dz).setType(Material.DEEPSLATE);
                for (int dy = 0; dy <= 3; dy++) world.getBlockAt(cx + dx, cy + dy, cz + dz).setType(Material.CAVE_AIR);
                world.getBlockAt(cx + dx, cy + 4, cz + dz).setType(Material.STONE);
            }
        }
        return new Location(world, cx + 0.5, cy, cz + 0.5);
    }

    private static boolean isSafeCaveSpot(Location loc) {
        World w = loc.getWorld();
        int x = loc.getBlockX();
        int y = loc.getBlockY();
        int z = loc.getBlockZ();
        if (w == null || y <= w.getMinHeight() + 5 || y >= w.getMaxHeight() - 10) return false;
        if (!w.getBlockAt(x, y, z).getType().isAir() || !w.getBlockAt(x, y + 1, z).getType().isAir()) return false;
        Material ground = w.getBlockAt(x, y - 1, z).getType();
        if (!ground.isSolid() || ground == Material.BEDROCK) return false;
        for (int dx = -1; dx <= 1; dx++) {
            for (int dz = -1; dz <= 1; dz++) {
                Material beside = w.getBlockAt(x + dx, y, z + dz).getType();
                Material below = w.getBlockAt(x + dx, y - 1, z + dz).getType();
                if (beside == Material.LAVA || below == Material.LAVA || beside == Material.FIRE) return false;
            }
        }
        return true;
    }

    /** Torches around the place and no monsters next to it. */
    void makeSafe(Location place) {
        World world = place.getWorld();
        for (int dx = -5; dx <= 5; dx += 2) {
            for (int dz = -5; dz <= 5; dz += 2) {
                for (int y = place.getBlockY() - 2; y <= place.getBlockY() + 4; y++) {
                    Block block = world.getBlockAt(place.getBlockX() + dx, y, place.getBlockZ() + dz);
                    Material below = block.getRelative(org.bukkit.block.BlockFace.DOWN).getType();
                    if (block.getType().isAir() && below.isSolid() && below != Material.LANTERN) {
                        block.setType(Material.TORCH);
                        break;
                    }
                }
            }
        }
        for (var entity : world.getNearbyEntities(place, 30, 30, 30)) {
            if (entity instanceof org.bukkit.entity.Monster || entity instanceof org.bukkit.entity.Slime
                    || entity instanceof org.bukkit.entity.Phantom) {
                entity.remove();
            }
        }
    }
}
