package dev.mcpanel.linkbridge;

import java.util.HashMap;
import java.util.Map;
import org.bukkit.inventory.Inventory;
import org.bukkit.inventory.InventoryHolder;

public final class MarketHolder implements InventoryHolder {
    private final int page;
    private final int totalPages;
    private final String query;
    private final long buyerCoins;
    private final Map<Integer, MarketListingEntry> listings = new HashMap<>();
    private Inventory inventory;

    public MarketHolder(int page, int totalPages, String query, long buyerCoins) {
        this.page = page;
        this.totalPages = totalPages;
        this.query = query;
        this.buyerCoins = buyerCoins;
    }

    public int getPage() { return page; }
    public int getTotalPages() { return totalPages; }
    public String getQuery() { return query; }
    public long getBuyerCoins() { return buyerCoins; }

    public void putListing(int slot, MarketListingEntry entry) {
        listings.put(slot, entry);
    }

    public MarketListingEntry getListing(int slot) {
        return listings.get(slot);
    }

    public void setInventory(Inventory inventory) {
        this.inventory = inventory;
    }

    @Override
    public Inventory getInventory() {
        return inventory;
    }
}
