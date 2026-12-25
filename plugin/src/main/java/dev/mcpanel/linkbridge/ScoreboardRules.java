package dev.mcpanel.linkbridge;

import java.util.Locale;

public final class ScoreboardRules {
    public static String formatCoins(long coins) {
        return String.format(Locale.US, "%,d", coins).replace(',', ' ');
    }

    public static String formatCooldown(long seconds) {
        if (seconds <= 0L) return "Готово";
        if (seconds < 60L) return seconds + "s";
        long mins = seconds / 60L;
        long secs = seconds % 60L;
        return String.format(Locale.ROOT, "%dm %02ds", mins, secs);
    }

    public static String truncateOwner(String ownerName, int maxLen) {
        if (ownerName == null) return "";
        if (maxLen <= 0 || ownerName.length() <= maxLen) return ownerName;
        return ownerName.substring(0, maxLen);
    }
}
