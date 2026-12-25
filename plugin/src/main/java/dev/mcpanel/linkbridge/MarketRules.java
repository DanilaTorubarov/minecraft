package dev.mcpanel.linkbridge;



public final class MarketRules {
    public static int parsePage(String input) {
        if (input == null || input.isBlank()) return 1;
        try {
            int page = Integer.parseInt(input.trim());
            return Math.max(1, page);
        } catch (NumberFormatException e) {
            return 1;
        }
    }

    public static long computePurchaseTotal(boolean buyLot, Long unitPrice, Long lotPrice, int quantity, int remaining) {
        if (buyLot) {
            if (lotPrice == null) throw new IllegalArgumentException("Lot purchase not available");
            return lotPrice;
        } else {
            if (unitPrice == null) throw new IllegalArgumentException("Unit purchase not available");
            return Math.multiplyExact(unitPrice, (long) quantity);
        }
    }

    public static int computePurchaseQuantity(boolean buyLot, Long unitPrice, Long lotPrice, int remaining) {
        if (buyLot || unitPrice == null) {
            return remaining;
        }
        return 1;
    }

    public static String formatInventoryTitle(int page, int totalPages, String query) {
        return formatInventoryTitle(page, totalPages, query, true);
    }

    public static String formatInventoryTitle(int page, int totalPages, String query, boolean en) {
        if (query != null && !query.isBlank()) {
            String q = query.length() > 16 ? query.substring(0, 16) + "…" : query;
            return en
                ? "Market (" + q + ") P." + page + "/" + totalPages
                : "Маркет («" + q + "») Стр." + page + "/" + totalPages;
        }
        return en
            ? "Marketplace (Page " + page + "/" + totalPages + ")"
            : "Маркетплейс (Стр. " + page + "/" + totalPages + ")";
    }
}
