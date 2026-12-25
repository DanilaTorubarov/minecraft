package dev.mcpanel.linkbridge;



/** Where a delivery goes. */
final class DeliveryRules {
    /** How many items each of the 36 storage slots receives: stacks of the same item
     * are filled up first, then empty slots. {@code stored} gives 0 for an empty slot,
     * the amount for the same item and -1 for anything else. Null when not everything
     * fits, because a delivery is never split. */
    static int[] place(int quantity, int max, java.util.function.IntUnaryOperator stored) {
        int[] added = new int[36];
        int left = quantity;
        for (int round = 0; round < 2; round++) {
            for (int i = 0; i < 36 && left > 0; i++) {
                int has = stored.applyAsInt(i);
                if (round == 0 ? has <= 0 || has >= max : has != 0) continue;
                added[i] = Math.min(left, max - has);
                left -= added[i];
            }
        }
        return left == 0 ? added : null;
    }
}
