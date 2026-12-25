package dev.mcpanel.proxy;

import com.google.inject.Inject;
import com.velocitypowered.api.event.EventTask;
import com.velocitypowered.api.event.Subscribe;
import com.velocitypowered.api.event.proxy.ProxyPingEvent;
import com.velocitypowered.api.proxy.ProxyServer;
import com.velocitypowered.api.proxy.server.RegisteredServer;
import com.velocitypowered.api.proxy.server.ServerPing;
import java.util.concurrent.CompletableFuture;
import java.util.concurrent.TimeUnit;

/**
 * The proxy counts every connection, hidden staff too. The game server knows who is
 * hidden (LinkBridge, StaffMode.onPaperServerListPing), so the server list, for Java and
 * for Bedrock, shows its number.
 */
public final class VisibleOnline {

    /** Many list refreshes share one question to the game server. */
    private static final long KEEP_NANOS = TimeUnit.SECONDS.toNanos(3);

    private final ProxyServer proxy;
    private CompletableFuture<Integer> answer;
    private long askedAt;

    @Inject
    public VisibleOnline(ProxyServer proxy) {
        this.proxy = proxy;
    }

    @Subscribe
    public EventTask onPing(ProxyPingEvent event) {
        return EventTask.resumeWhenComplete(visible().thenAccept(online -> {
            ServerPing ping = event.getPing();
            // No answer: nobody can play then, and a guess could give a hidden admin away.
            event.setPing(ping.asBuilder().onlinePlayers(online).clearSamplePlayers().build());
        }));
    }

    private synchronized CompletableFuture<Integer> visible() {
        long now = System.nanoTime();
        if (answer == null || now - askedAt > KEEP_NANOS) {
            askedAt = now;
            answer = proxy.getAllServers().stream().findFirst().map(RegisteredServer::ping)
                .orElseGet(() -> CompletableFuture.failedFuture(new IllegalStateException("no server")))
                .thenApply(ping -> ping.getPlayers().map(ServerPing.Players::getOnline).orElse(0))
                .completeOnTimeout(0, 2, TimeUnit.SECONDS)
                .exceptionally(failure -> 0);
        }
        return answer;
    }
}
