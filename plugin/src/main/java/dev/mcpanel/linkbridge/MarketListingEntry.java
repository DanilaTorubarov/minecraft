package dev.mcpanel.linkbridge;

import org.bukkit.inventory.ItemStack;

public final class MarketListingEntry {
    private final String id;
    private final String seller;
    private final String sellerUuid;
    private final boolean isMine;
    private final int remaining;
    private final Long unitPrice;
    private final Long lotPrice;
    private final String displayName;
    private final ItemStack rawItem;

    public MarketListingEntry(String id, String seller, String sellerUuid, boolean isMine, int remaining, Long unitPrice, Long lotPrice, String displayName, ItemStack rawItem) {
        this.id = id;
        this.seller = seller;
        this.sellerUuid = sellerUuid;
        this.isMine = isMine;
        this.remaining = remaining;
        this.unitPrice = unitPrice;
        this.lotPrice = lotPrice;
        this.displayName = displayName;
        this.rawItem = rawItem;
    }

    public String id() { return id; }
    public String seller() { return seller; }
    public String sellerUuid() { return sellerUuid; }
    public boolean isMine() { return isMine; }
    public int remaining() { return remaining; }
    public Long unitPrice() { return unitPrice; }
    public Long lotPrice() { return lotPrice; }
    public String displayName() { return displayName; }
    public ItemStack rawItem() { return rawItem; }
}
