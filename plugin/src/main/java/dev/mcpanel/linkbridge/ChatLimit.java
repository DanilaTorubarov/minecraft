package dev.mcpanel.linkbridge;

import java.util.ArrayDeque;
import java.util.Deque;
import java.util.Locale;

/**
 * How fast one player may write. People write a thought as several short lines, so a few
 * at once are fine; beyond that a message is only held back. A flood ends in a short mute.
 * Never a kick: a kick takes a player out of the game for something the chat can solve.
 */
final class ChatLimit {

    enum Verdict { SEND, TOO_FAST, REPEATED, MUTE }

    /** waitMs: until the next message may be sent, or how long the mute lasts. */
    record Decision(Verdict verdict, long waitMs) {}

    static final int AT_ONCE = 6;
    static final long REFILL_MS = 1_500L;
    static final int SAME_TEXT = 3;
    static final long SAME_TEXT_MS = 30_000L;
    static final int REFUSED_BEFORE_MUTE = 8;
    static final long REFUSED_MS = 20_000L;
    static final long[] MUTES_MS = {60_000L, 5 * 60_000L, 15 * 60_000L, 60 * 60_000L};
    static final long FORGET_MS = 60 * 60_000L;

    private record Sent(String text, long at) {}

    private double left = AT_ONCE;
    private long refilledAt;
    private final Deque<Sent> sent = new ArrayDeque<>();
    private final Deque<Long> refused = new ArrayDeque<>();
    private int mutes;
    private long mutedAt;

    synchronized Decision check(String message, long now) {
        left = Math.min(AT_ONCE, left + Math.max(0L, now - refilledAt) / (double) REFILL_MS);
        refilledAt = now;
        while (!sent.isEmpty() && now - sent.peekFirst().at() > SAME_TEXT_MS) sent.pollFirst();
        while (!refused.isEmpty() && now - refused.peekFirst() > REFUSED_MS) refused.pollFirst();

        String text = message.strip().toLowerCase(Locale.ROOT);
        boolean repeated = sent.stream().filter(s -> s.text().equals(text)).count() >= SAME_TEXT;
        if (!repeated && left >= 1) {
            left -= 1;
            sent.addLast(new Sent(text, now));
            return new Decision(Verdict.SEND, 0L);
        }
        refused.addLast(now);
        if (refused.size() >= REFUSED_BEFORE_MUTE) {
            refused.clear();
            if (now - mutedAt > FORGET_MS) mutes = 0;
            mutedAt = now;
            return new Decision(Verdict.MUTE, MUTES_MS[Math.min(mutes++, MUTES_MS.length - 1)]);
        }
        return repeated
            ? new Decision(Verdict.REPEATED, 0L)
            : new Decision(Verdict.TOO_FAST, (long) Math.ceil((1 - left) * REFILL_MS));
    }
}
