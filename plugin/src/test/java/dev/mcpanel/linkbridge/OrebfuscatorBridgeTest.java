package dev.mcpanel.linkbridge;

import java.lang.reflect.Proxy;
import java.util.ArrayList;
import java.util.Collection;
import java.util.List;
import net.imprex.orebfuscator.api.OrebfuscatorService;
import org.bukkit.block.Block;
import org.bukkit.plugin.RegisteredServiceProvider;
import org.bukkit.plugin.ServicePriority;
import org.bukkit.plugin.ServicesManager;

/** The raid fix must reach Orebfuscator's service, and must be harmless without it. */
public final class OrebfuscatorBridgeTest {
    private static void check(boolean value, String message) {
        if (!value) throw new AssertionError(message);
    }

    private static ServicesManager services(OrebfuscatorService provider) {
        return (ServicesManager) Proxy.newProxyInstance(
            OrebfuscatorBridgeTest.class.getClassLoader(), new Class<?>[] { ServicesManager.class },
            (proxy, method, args) -> switch (method.getName()) {
                case "getKnownServices" -> provider == null
                    ? List.of(Runnable.class)
                    : List.of(Runnable.class, OrebfuscatorService.class);
                case "getRegistration" -> new RegisteredServiceProvider<>(
                    OrebfuscatorService.class, provider, ServicePriority.Normal, null);
                default -> throw new UnsupportedOperationException(method.getName());
            });
    }

    public static void runChecks() throws Exception {
        Block block = (Block) Proxy.newProxyInstance(
            OrebfuscatorBridgeTest.class.getClassLoader(), new Class<?>[] { Block.class },
            (proxy, method, args) -> null);
        List<Block> seen = new ArrayList<>();
        ServicesManager installed = services((Collection<? extends Block> blocks) -> seen.addAll(blocks));

        check(OrebfuscatorBridge.reveal(installed, List.of(block)), "the service must be found by name");
        check(seen.size() == 1 && seen.get(0) == block, "cleared blocks must reach Orebfuscator");
        check(!OrebfuscatorBridge.reveal(installed, List.of()), "an empty list must not call the service, which rejects it");
        check(!OrebfuscatorBridge.reveal(services(null), List.of(block)), "a server without Orebfuscator must be left alone");
    }
}
