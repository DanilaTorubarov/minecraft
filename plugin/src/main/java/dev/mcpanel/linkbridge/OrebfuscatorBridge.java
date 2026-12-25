package dev.mcpanel.linkbridge;

import java.lang.reflect.Method;
import java.util.Collection;
import org.bukkit.block.Block;
import org.bukkit.plugin.RegisteredServiceProvider;
import org.bukkit.plugin.ServicesManager;

/**
 * Asks Orebfuscator to show the real blocks around ones LinkBridge removed itself.
 *
 * <p>Orebfuscator follows Bukkit block events, so it never learns about blocks a raid clears with
 * {@code setType}. Its public service covers that case. The lookup is by name, so the plugin still
 * compiles and runs without Orebfuscator installed.
 */
final class OrebfuscatorBridge {
    static final String SERVICE = "net.imprex.orebfuscator.api.OrebfuscatorService";

    private OrebfuscatorBridge() {}

    /**
     * Call on the server thread, after the blocks changed. All blocks must share one world.
     *
     * @return false when Orebfuscator is not installed
     */
    static boolean reveal(ServicesManager services, Collection<Block> blocks) throws ReflectiveOperationException {
        if (blocks.isEmpty()) return false;
        for (Class<?> service : services.getKnownServices()) {
            if (!SERVICE.equals(service.getName())) continue;
            RegisteredServiceProvider<?> registration = services.getRegistration(service);
            if (registration == null) return false;
            Method deobfuscate = service.getMethod("deobfuscate", Collection.class);
            deobfuscate.invoke(registration.getProvider(), blocks);
            return true;
        }
        return false;
    }
}
