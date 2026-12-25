package dev.mcpanel.linkbridge;

/** Talking in short lines is fine, a flood is not. */
final class ChatLimitTest {
    static void run() {
        if (!PvpCombatRules.removedByServer("PLUGIN") || PvpCombatRules.removedByServer("SPAM")
            || PvpCombatRules.removedByServer("DUPLICATE_LOGIN")) {
            throw new AssertionError("which kicks end a fight without a penalty");
        }
        // CyclicOFF, 2026-12-25: these lines ended in a kick and a death.
        ChatLimit talk = new ChatLimit();
        long[] seconds = {9, 30, 34, 37, 38, 39, 41, 43, 45, 47, 49};
        for (int i = 0; i < seconds.length; i++) expect(talk, "line " + i, seconds[i] * 1000, ChatLimit.Verdict.SEND);

        ChatLimit burst = new ChatLimit();
        for (int i = 0; i < ChatLimit.AT_ONCE; i++) expect(burst, "b" + i, 1000, ChatLimit.Verdict.SEND);
        expect(burst, "more", 1000, ChatLimit.Verdict.TOO_FAST);
        expect(burst, "more", 1000 + ChatLimit.REFILL_MS, ChatLimit.Verdict.SEND);

        ChatLimit same = new ChatLimit();
        for (int i = 0; i < 3; i++) expect(same, "Buy!", i * 3000, ChatLimit.Verdict.SEND);
        expect(same, " buy! ", 9000, ChatLimit.Verdict.REPEATED);
        expect(same, "other", 9000, ChatLimit.Verdict.SEND);
        expect(same, "buy!", 40_000, ChatLimit.Verdict.SEND);

        ChatLimit flood = new ChatLimit();
        long first = floodUntilMuted(flood, 0), second = floodUntilMuted(flood, 120_000), later = floodUntilMuted(flood, 9_000_000);
        if (first != 60_000 || second != 300_000 || later != 60_000) {
            throw new AssertionError("mutes " + first + ", " + second + ", " + later);
        }
    }

    private static long floodUntilMuted(ChatLimit limit, long from) {
        for (int i = 0; i < 40; i++) {
            ChatLimit.Decision decision = limit.check("x" + i, from + i * 100L);
            if (decision.verdict() == ChatLimit.Verdict.MUTE) return decision.waitMs();
        }
        throw new AssertionError("a flood was never muted");
    }

    private static void expect(ChatLimit limit, String text, long at, ChatLimit.Verdict verdict) {
        ChatLimit.Decision decision = limit.check(text, at);
        if (decision.verdict() != verdict) throw new AssertionError(text + " at " + at + ": " + decision);
    }
}
