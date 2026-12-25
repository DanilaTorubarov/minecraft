package dev.mcpanel.linkbridge;

import java.util.ArrayList;
import java.util.EnumSet;
import java.util.List;
import java.util.Map;
import java.util.Set;
import java.util.concurrent.ConcurrentHashMap;
import org.bukkit.Chunk;
import org.bukkit.ChunkSnapshot;
import org.bukkit.Location;
import org.bukkit.Material;
import org.bukkit.NamespacedKey;
import org.bukkit.Particle;
import org.bukkit.block.Block;
import org.bukkit.block.data.BlockData;
import org.bukkit.event.EventHandler;
import org.bukkit.event.Listener;
import org.bukkit.event.world.ChunkLoadEvent;
import org.bukkit.persistence.PersistentDataType;

/** Ores of the mine: fuel ores grow back, all others are turned into stone. */
final class MineOres implements Listener {

    /** A mined ore, as kept on its chunk: it is saved with the bedrock that stands in its place. */
    record Mined(int x, int y, int z, long backAtMs, String block) {
        String encode() { return x + "|" + y + "|" + z + "|" + backAtMs + "|" + block; }

        static List<Mined> decode(String text) {
            List<Mined> all = new ArrayList<>();
            if (text == null) return all;
            for (String line : text.split(";")) {
                String[] part = line.split("\\|");
                if (part.length != 5) continue;
                try {
                    all.add(new Mined(Integer.parseInt(part[0]), Integer.parseInt(part[1]), Integer.parseInt(part[2]),
                        Long.parseLong(part[3]), part[4]));
                } catch (NumberFormatException broken) {
                    // One unreadable ore must not cost the others.
                }
            }
            return all;
        }

        static String encode(List<Mined> all) {
            return String.join(";", all.stream().map(Mined::encode).toList());
        }
    }

    private static final Set<Material> OTHER_ORES = EnumSet.noneOf(Material.class);
    static {
        for (Material material : Material.values()) {
            if (!material.isLegacy() && material.isBlock() && FuelRules.isNonFuelOre(material.name())) OTHER_ORES.add(material);
        }
    }

    private final LinkBridgePlugin plugin;
    private final NamespacedKey minedKey;
    private final NamespacedKey cleanedKey;
    /** Ores of loaded chunks that are growing back. */
    private final Map<Location, Mined> growing = new ConcurrentHashMap<>();

    MineOres(LinkBridgePlugin plugin) {
        this.plugin = plugin;
        this.minedKey = new NamespacedKey(plugin, "mined_ores");
        this.cleanedKey = new NamespacedKey(plugin, "ores_sanitized");
    }

    void mined(Block block, long growMs) {
        Mined ore = new Mined(block.getX(), block.getY(), block.getZ(), System.currentTimeMillis() + growMs,
            block.getBlockData().getAsString());
        block.setType(Material.BEDROCK);
        List<Mined> all = read(block.getChunk());
        all.removeIf(other -> samePlace(other, ore));
        all.add(ore);
        write(block.getChunk(), all);
        growing.put(block.getLocation(), ore);
    }

    /** Every second. A chunk nobody is near is not loaded for this: its ores return when it is. */
    void tick(long now) {
        for (var entry : growing.entrySet()) {
            Location place = entry.getKey();
            Mined ore = entry.getValue();
            if (place.getWorld() == null || !place.getWorld().isChunkLoaded(place.getBlockX() >> 4, place.getBlockZ() >> 4)) {
                growing.remove(place);
                continue;
            }
            if (now < ore.backAtMs()) continue;
            growing.remove(place);
            Chunk chunk = place.getChunk();
            List<Mined> all = read(chunk);
            all.removeIf(other -> samePlace(other, ore));
            write(chunk, all);
            if (growBack(place.getBlock(), ore)) {
                place.getWorld().spawnParticle(Particle.HAPPY_VILLAGER, place.clone().add(0.5, 0.5, 0.5), 10);
                place.getWorld().playSound(place, org.bukkit.Sound.BLOCK_AMETHYST_BLOCK_CHIME, 1.0f, 1.2f);
            }
        }
    }

    @EventHandler
    public void onChunkLoad(ChunkLoadEvent event) {
        if (event.getWorld().getName().equals("mine_world")) prepare(event.getChunk());
    }

    /** Ores mined before the chunk was unloaded or the server restarted, then the other ores. */
    void prepare(Chunk chunk) {
        List<Mined> all = read(chunk);
        if (!all.isEmpty()) {
            long now = System.currentTimeMillis();
            List<Mined> waiting = new ArrayList<>();
            for (Mined ore : all) {
                Block block = chunk.getWorld().getBlockAt(ore.x(), ore.y(), ore.z());
                if (ore.backAtMs() <= now) {
                    growBack(block, ore);
                } else {
                    waiting.add(ore);
                    growing.put(block.getLocation(), ore);
                }
            }
            write(chunk, waiting);
        }
        removeOtherOres(chunk);
    }

    private boolean growBack(Block block, Mined ore) {
        if (block.getType() != Material.BEDROCK) return false;
        try {
            BlockData data = org.bukkit.Bukkit.createBlockData(ore.block());
            block.setBlockData(data, false);
            return true;
        } catch (IllegalArgumentException unknownBlock) {
            return false;
        }
    }

    /** Looking through 37,000 blocks is done off the main thread; only the changes are made on it. */
    private void removeOtherOres(Chunk chunk) {
        if (chunk.getPersistentDataContainer().has(cleanedKey, PersistentDataType.BYTE)) return;
        int bottom = Math.max(chunk.getWorld().getMinHeight(), -64);
        int top = Math.min(chunk.getWorld().getMaxHeight() - 1, 80);
        ChunkSnapshot snapshot = chunk.getChunkSnapshot(false, false, false);
        plugin.getServer().getScheduler().runTaskAsynchronously(plugin, () -> {
            List<int[]> found = new ArrayList<>();
            for (int y = bottom; y <= top; y++) {
                if (snapshot.isSectionEmpty((y - chunk.getWorld().getMinHeight()) >> 4)) continue;
                for (int x = 0; x < 16; x++) {
                    for (int z = 0; z < 16; z++) {
                        if (OTHER_ORES.contains(snapshot.getBlockType(x, y, z))) found.add(new int[] {x, y, z});
                    }
                }
            }
            if (!plugin.isEnabled()) return;
            plugin.getServer().getScheduler().runTask(plugin, () -> {
                // Unloaded meanwhile: it is not marked, so the next load does it.
                if (!chunk.getWorld().isChunkLoaded(chunk.getX(), chunk.getZ())) return;
                for (int[] at : found) {
                    Block block = chunk.getBlock(at[0], at[1], at[2]);
                    if (!OTHER_ORES.contains(block.getType())) continue;
                    boolean deep = block.getType().name().contains("DEEPSLATE") || at[1] < 0;
                    block.setType(deep ? Material.DEEPSLATE : Material.STONE, false);
                }
                chunk.getPersistentDataContainer().set(cleanedKey, PersistentDataType.BYTE, (byte) 1);
            });
        });
    }

    private static boolean samePlace(Mined a, Mined b) {
        return a.x() == b.x() && a.y() == b.y() && a.z() == b.z();
    }

    private List<Mined> read(Chunk chunk) {
        return Mined.decode(chunk.getPersistentDataContainer().get(minedKey, PersistentDataType.STRING));
    }

    private void write(Chunk chunk, List<Mined> all) {
        if (all.isEmpty()) chunk.getPersistentDataContainer().remove(minedKey);
        else chunk.getPersistentDataContainer().set(minedKey, PersistentDataType.STRING, Mined.encode(all));
    }
}
