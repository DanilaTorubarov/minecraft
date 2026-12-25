package dev.mcpanel.linkbridge;

import java.util.Locale;
import java.util.Set;

public final class PvpCombatRules {
    public static final long DURATION_MS = 30_000L;
    public static final int ENDER_PEARL_COOLDOWN_TICKS = 12 * 20;

    private static final Set<String> BLOCKED_ROOT_COMMANDS = Set.of(
        "home", "sethome", "ps", "private", "protection",
        "mine", "minershop", "spawn", "tp", "tpa", "tpaccept",
        "tpahere", "warp", "warps", "back", "rtp", "logout",
        "market", "ah", "sell", "bank", "ebank", "webbank",
        "mail", "enderchest", "ec", "suicide", "kill"
    );

    public static boolean isBlockedCommand(String rawCommand) {
        if (rawCommand == null) return false;
        String normalized = rawCommand.trim().toLowerCase(Locale.ROOT);
        if (normalized.startsWith("/")) {
            normalized = normalized.substring(1).trim();
        }
        if (normalized.isEmpty()) return false;
        String[] parts = normalized.split("\\s+");
        String root = parts[0];
        int colon = root.indexOf(':');
        if (colon >= 0) {
            root = root.substring(colon + 1);
        }
        if (BLOCKED_ROOT_COMMANDS.contains(root)) {
            return true;
        }
        String sub = parts.length > 1 ? parts[1] : "";
        if ((root.equals("clan") || root.equals("f") || root.equals("faction") || root.equals("clans"))
            && (sub.equals("home") || sub.equals("sethome") || sub.equals("bank") || sub.equals("leave"))) {
            return true;
        }
        return root.equals("services") && sub.equals("travel");
    }

    /** Kick causes a player cannot bring about to get out of a fight. By name: they differ between versions. */
    private static final Set<String> SERVER_KICKS = Set.of(
        "PLUGIN", "KICKED", "KICK_COMMAND", "RESTART_COMMAND", "WHITELIST", "BANNED", "IP_BANNED", "FLYING_PLAYER", "FLYING_VEHICLE"
    );

    static boolean removedByServer(String kickCause) {
        return SERVER_KICKS.contains(kickCause);
    }

    public static long remainingMillis(long expiresAtMs, long nowMs) {
        return Math.max(0L, expiresAtMs - nowMs);
    }

    public static long remainingSecondsCeil(long expiresAtMs, long nowMs) {
        long rem = remainingMillis(expiresAtMs, nowMs);
        if (rem <= 0L) return 0L;
        return (rem + 999L) / 1000L;
    }

    public static float progressFraction(long expiresAtMs, long nowMs, long durationMs) {
        if (durationMs <= 0L) return 0.0f;
        long rem = remainingMillis(expiresAtMs, nowMs);
        return Math.max(0.0f, Math.min(1.0f, (float) rem / (float) durationMs));
    }
}
