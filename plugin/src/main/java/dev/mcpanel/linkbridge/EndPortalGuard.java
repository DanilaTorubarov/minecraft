package dev.mcpanel.linkbridge;

import org.bukkit.GameMode;
import org.bukkit.Material;
import org.bukkit.block.Block;
import org.bukkit.block.BlockState;
import org.bukkit.block.data.Directional;
import org.bukkit.entity.Player;
import org.bukkit.event.EventHandler;
import org.bukkit.event.EventPriority;
import org.bukkit.event.Listener;
import org.bukkit.event.block.BlockBreakEvent;
import org.bukkit.event.block.BlockDispenseEvent;
import org.bukkit.event.block.BlockExplodeEvent;
import org.bukkit.event.block.BlockFromToEvent;
import org.bukkit.event.block.BlockPistonExtendEvent;
import org.bukkit.event.block.BlockPistonRetractEvent;
import org.bukkit.event.entity.EntityChangeBlockEvent;
import org.bukkit.event.entity.EntityExplodeEvent;
import org.bukkit.event.player.PlayerBucketEmptyEvent;
import org.bukkit.event.world.StructureGrowEvent;

/**
 * Prevents every End portal and End portal frame from being broken or overwritten
 * by players, buckets, dispensers, fluids, mushrooms/trees, pistons, explosions, or entities.
 * Activating a frame with an Eye of Ender is unaffected.
 */
final class EndPortalGuard implements Listener {
    private final LinkBridgePlugin plugin;

    EndPortalGuard(LinkBridgePlugin plugin) {
        this.plugin = plugin;
    }

    static boolean isProtectedPortal(Material m) {
        return m == Material.END_PORTAL || m == Material.END_PORTAL_FRAME;
    }

    private static boolean isFluidBucket(Material m) {
        return m == Material.WATER_BUCKET
                || m == Material.LAVA_BUCKET
                || m == Material.POWDER_SNOW_BUCKET;
    }

    private void notifyProtected(Player player) {
        plugin.hud.notice(player, plugin.languages.tr(
                player,
                "§c[Портал] §7Порталы в Энд защищены от разрушения.",
                "§c[Portal] §7End portals are protected from destruction."));
    }

    @EventHandler(priority = EventPriority.HIGHEST, ignoreCancelled = true)
    public void onBreak(BlockBreakEvent event) {
        if (!isProtectedPortal(event.getBlock().getType())) return;
        Player player = event.getPlayer();
        if (player.getGameMode() == GameMode.CREATIVE && player.isOp()) return;
        event.setCancelled(true);
        notifyProtected(player);
    }

    @EventHandler(priority = EventPriority.HIGHEST, ignoreCancelled = true)
    public void onEntityExplode(EntityExplodeEvent event) {
        event.blockList().removeIf(b -> isProtectedPortal(b.getType()));
    }

    @EventHandler(priority = EventPriority.HIGHEST, ignoreCancelled = true)
    public void onBlockExplode(BlockExplodeEvent event) {
        event.blockList().removeIf(b -> isProtectedPortal(b.getType()));
    }

    @EventHandler(priority = EventPriority.HIGHEST, ignoreCancelled = true)
    public void onBucketEmpty(PlayerBucketEmptyEvent event) {
        if (isProtectedPortal(event.getBlock().getType())
                || isProtectedPortal(event.getBlockClicked().getType())) {
            event.setCancelled(true);
            notifyProtected(event.getPlayer());
        }
    }

    @EventHandler(priority = EventPriority.HIGHEST, ignoreCancelled = true)
    public void onDispense(BlockDispenseEvent event) {
        if (!isFluidBucket(event.getItem().getType())) return;
        Block source = event.getBlock();
        if (source.getBlockData() instanceof Directional dir) {
            Block target = source.getRelative(dir.getFacing());
            if (isProtectedPortal(target.getType())) {
                event.setCancelled(true);
            }
        }
    }

    @EventHandler(priority = EventPriority.HIGHEST, ignoreCancelled = true)
    public void onStructureGrow(StructureGrowEvent event) {
        for (BlockState state : event.getBlocks()) {
            if (isProtectedPortal(state.getBlock().getType())) {
                event.setCancelled(true);
                return;
            }
        }
    }

    @EventHandler(priority = EventPriority.HIGHEST, ignoreCancelled = true)
    public void onFluidFlow(BlockFromToEvent event) {
        if (isProtectedPortal(event.getToBlock().getType())) {
            event.setCancelled(true);
        }
    }

    @EventHandler(priority = EventPriority.HIGHEST, ignoreCancelled = true)
    public void onPistonExtend(BlockPistonExtendEvent event) {
        for (Block block : event.getBlocks()) {
            if (isProtectedPortal(block.getType())
                    || isProtectedPortal(block.getRelative(event.getDirection()).getType())) {
                event.setCancelled(true);
                return;
            }
        }
    }

    @EventHandler(priority = EventPriority.HIGHEST, ignoreCancelled = true)
    public void onPistonRetract(BlockPistonRetractEvent event) {
        for (Block block : event.getBlocks()) {
            if (isProtectedPortal(block.getType())
                    || isProtectedPortal(block.getRelative(event.getDirection()).getType())) {
                event.setCancelled(true);
                return;
            }
        }
    }

    @EventHandler(priority = EventPriority.HIGHEST, ignoreCancelled = true)
    public void onEntityChangeBlock(EntityChangeBlockEvent event) {
        if (isProtectedPortal(event.getBlock().getType())) {
            event.setCancelled(true);
        }
    }
}
