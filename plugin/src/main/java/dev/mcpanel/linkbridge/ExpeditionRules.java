package dev.mcpanel.linkbridge;



public final class ExpeditionRules {
    public static long cooldownSeconds() { return ServerRules.current().mineCooldown(); }
    public static long minutes() { return ServerRules.current().mineDuration() / 60L; }
    public static long cooldownHours() { return cooldownSeconds() / 3600L; }

    public static boolean canEnter(long lastEnteredEpoch, long nowEpoch) {
        if (lastEnteredEpoch <= 0) return true;
        return nowEpoch - lastEnteredEpoch >= cooldownSeconds();
    }

    public static long remainingCooldown(long lastEnteredEpoch, long nowEpoch) {
        if (lastEnteredEpoch <= 0) return 0L;
        return Math.max(0L, cooldownSeconds() - (nowEpoch - lastEnteredEpoch));
    }

    public static String formatDuration(long seconds) {
        long s = Math.max(0L, seconds);
        return String.format("%02d:%02d", s / 60, s % 60);
    }
}
