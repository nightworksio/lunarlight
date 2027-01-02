package io.nightworks.lunarlight.schedule;

import io.nightworks.lunarlight.internal.Answer;
import io.nightworks.lunarlight.internal.Json;
import io.nightworks.lunarlight.internal.Moments;
import java.time.Instant;
import org.jspecify.annotations.Nullable;

/** A stretch of a window: from the first instant in it to the first after it. */
public final class Stretch {
    private final boolean holds;
    private final @Nullable Instant start;
    private final @Nullable Instant end;

    Stretch(@Nullable Object item) {
        Answer read = Answer.of(item);
        holds = read.flag("holds");
        start = read.orNone("start", Moments::read);
        end = read.orNone("end", Moments::read);
        // There is one from both ends or there is none, and an instant is in none.
        if ((start == null) != (end == null) || holds && start == null) {
            throw Json.unread();
        }
    }

    /** Whether the instant it was asked for is in it. */
    public boolean holds() {
        return holds;
    }

    /** The first instant in it, or none where no stretch is to come. */
    public @Nullable Instant start() {
        return start;
    }

    /** The first instant after it, or none where no stretch is to come. */
    public @Nullable Instant end() {
        return end;
    }

    @Override
    public String toString() {
        return start + " to " + end;
    }
}
