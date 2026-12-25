package dev.mcpanel.linkbridge;



public final class RaidRules {
    public static final long BREACH_DURATION_SECONDS = 300L; // 5 minutes
    public static final int BREACH_RADIUS = 3; // 3 blocks
    public static final int FUSE_SECONDS = 10; // 10 seconds
    public static long chargePrice() { return ServerRules.current().breachPrice(); }
    public static long tntPrice() { return ServerRules.current().tntPrice(); }
}
