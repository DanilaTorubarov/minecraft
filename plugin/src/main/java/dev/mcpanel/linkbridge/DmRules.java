package dev.mcpanel.linkbridge;



public final class DmRules {
    public static String sanitizeMessage(String raw) {
        if (raw == null) return "";
        return raw.replace("§", "").trim();
    }

    public static boolean isValidMessage(String sanitized) {
        return sanitized != null && !sanitized.isEmpty() && sanitized.length() <= 256;
    }

    public static boolean isValidTarget(String senderName, String targetName) {
        if (targetName == null) return false;
        String trimmed = targetName.trim();
        if (trimmed.isEmpty() || trimmed.length() > 64) return false;
        return senderName == null || !trimmed.equalsIgnoreCase(senderName.trim());
    }
}
