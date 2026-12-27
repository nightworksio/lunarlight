package io.nightworks.lunarlight.trace;

import io.nightworks.lunarlight.internal.Answer;

/** What came of what was kept so far. */
public final class Counts {
    private final long ended;
    private final long dropped;
    private final long undrawn;
    private final long sent;
    private final long rejected;
    private final long failed;

    Counts(Answer read) {
        ended = read.whole("ended");
        dropped = read.whole("dropped");
        undrawn = read.whole("undrawn");
        sent = read.whole("sent");
        rejected = read.whole("rejected");
        failed = read.whole("failed");
    }

    /** How many ended and were kept. */
    public long ended() {
        return ended;
    }

    /** How many were let go, as there was no room for more. */
    public long dropped() {
        return dropped;
    }

    /** How many were not begun, as there were no random bytes for their ids. */
    public long undrawn() {
        return undrawn;
    }

    /** How many the collector took. */
    public long sent() {
        return sent;
    }

    /** How many it answered it did not take. */
    public long rejected() {
        return rejected;
    }

    /** How many were lost with a request that failed. */
    public long failed() {
        return failed;
    }

    @Override
    public String toString() {
        return "Counts(ended " + ended + ", dropped " + dropped + ", undrawn " + undrawn
                + ", sent " + sent + ", rejected " + rejected + ", failed " + failed + ")";
    }
}
