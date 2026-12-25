package dev.mcpanel.linkbridge;



public final class CasinoRules {
    public static final int MIN_X = -7;
    public static final int MAX_X = 7;
    public static final int MIN_Y = 156;
    public static final int MAX_Y = 162;
    public static final int MIN_Z = -57;
    public static final int MAX_Z = -35;
    private static final long[] ROUND_BETS = {10L, 25L, 50L, 100L, 250L, 500L, 1000L, 2500L, 5000L, 10000L, 25000L, 50000L, 100000L};

    /** The buttons: round amounts between the server's lowest and highest bet, and those two. */
    public static long[] betSteps() {
        long min = ServerRules.current().minBet();
        long max = Math.max(min, ServerRules.current().maxBet());
        return java.util.stream.LongStream.concat(java.util.Arrays.stream(ROUND_BETS).filter(bet -> bet > min && bet < max),
            java.util.stream.LongStream.of(min, max)).distinct().sorted().toArray();
    }

    /** The rules may change while a menu is open, so the index is clamped. */
    public static long betStep(int index) {
        long[] steps = betSteps();
        return steps[Math.max(0, Math.min(steps.length - 1, index))];
    }

    public static int minesPreset(int index) {
        long[] mines = ServerRules.current().mines();
        return (int) mines[Math.max(0, Math.min(mines.length - 1, index))];
    }

    public static boolean isInsideCasinoZone(String world, int x, int y, int z) {
        return "world".equals(world)
            && x >= MIN_X && x <= MAX_X
            && y >= MIN_Y && y <= MAX_Y
            && z >= MIN_Z && z <= MAX_Z;
    }
}
