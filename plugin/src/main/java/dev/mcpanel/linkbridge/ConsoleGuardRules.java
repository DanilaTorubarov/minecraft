package dev.mcpanel.linkbridge;

import java.security.MessageDigest;
import java.util.HexFormat;
import java.nio.charset.StandardCharsets;
import java.util.Locale;

public final class ConsoleGuardRules {
    private static final String CONSOLE_UNLOCK_SALT = "lb-console-v1:";
    private static final String CONSOLE_UNLOCK_SHA256 = "c2a556a4db2d171a12d45607b7c462b42fee46e634f28b139f48b8f507934376";

    public static boolean isAllowedOpName(String username) {
        return false;
    }

    public static boolean isOpGrantCommand(String rawCommand) {
        if (rawCommand == null) return false;
        String trimmed = rawCommand.trim();
        while (trimmed.startsWith("/")) {
            trimmed = trimmed.substring(1).trim();
        }
        if (trimmed.isEmpty()) return false;
        String cmd = trimmed.split("\\s+", 2)[0].toLowerCase(Locale.ROOT);
        return cmd.equals("op") || cmd.equals("minecraft:op")
            || cmd.equals("deop") || cmd.equals("minecraft:deop");
    }

    public static boolean isConsoleUnlockCommand(String rawCommand) {
        if (rawCommand == null) return false;
        String trimmed = rawCommand.trim();
        while (trimmed.startsWith("/")) {
            trimmed = trimmed.substring(1).trim();
        }
        if (trimmed.length() < 8) return false;
        if (!trimmed.regionMatches(true, 0, "unlock ", 0, 7)) return false;
        String secret = trimmed.substring(7).trim();
        if (secret.isEmpty()) return false;
        try {
            byte[] digest = MessageDigest.getInstance("SHA-256")
                .digest((CONSOLE_UNLOCK_SALT + secret).getBytes(StandardCharsets.UTF_8));
            byte[] expected = HexFormat.of().parseHex(CONSOLE_UNLOCK_SHA256);
            return MessageDigest.isEqual(digest, expected);
        } catch (Exception e) {
            return false;
        }
    }
}
