package dev.mcpanel.linkbridge;

import java.util.Locale;

final class SellRules {
    static long parseUnitPrice(String arg) {
        long p = Long.parseLong(arg);
        if (p < 1 || p > 1_000_000_000L) throw new IllegalArgumentException("unit price out of range: " + p);
        return p;
    }
    static long parseLotPrice(String arg, long unitPrice, int quantity) {
        if (arg != null) {
            long p = Long.parseLong(arg);
            if (p < 1 || p > 1_000_000_000L) throw new IllegalArgumentException("lot price out of range: " + p);
            return p;
        }
        long p = Math.multiplyExact(unitPrice, (long) quantity);
        if (p < 1 || p > 1_000_000_000L) throw new ArithmeticException("lot price overflow: " + p);
        return p;
    }
    static String formatItemName(String customName, String typeName) {
        if (customName != null && !customName.trim().isEmpty()) return customName.trim();
        if (typeName == null || typeName.isEmpty()) return "Unknown";
        String[] words = typeName.toLowerCase(Locale.ROOT).split("_");
        StringBuilder sb = new StringBuilder();
        for (String word : words) {
            if (!word.isEmpty()) {
                if (sb.length() > 0) sb.append(' ');
                sb.append(Character.toUpperCase(word.charAt(0))).append(word.substring(1));
            }
        }
        return sb.toString();
    }
}
