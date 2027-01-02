package io.nightworks.lunarlight.internal;

import java.time.Clock;
import java.util.function.Function;
import org.jspecify.annotations.Nullable;

/**
 * A clock the engine reads, which is told the time at the start of each operation, as the engine
 * cannot ask. The application's clock is read before the engine is taken, so it may call the engine
 * itself.
 */
public final class Told {
    private final Clock clock;

    // Read and written while the engine runs an operation, which one does at a time.
    private @Nullable Handle handle;

    /** The clock that is told what {@code clock} tells. */
    public Told(Clock clock) {
        this.clock = clock;
    }

    /** Its handle, for a call of {@code frame}. */
    public Handle in(Frame frame) {
        Handle made = handle;
        if (made == null || frame.lost(made)) {
            made = frame.call("lunarlight_told_new").made("lunarlight_told_free");
            handle = made;
        }
        return made;
    }

    /**
     * {@code work}, as an operation that starts by telling the time it is now. It is refused, of
     * kind {@code request}, where the clock tells an instant the engine does not hold.
     */
    public <T extends @Nullable Object> Function<Frame, T> telling(Function<Frame, T> work) {
        long now = Moments.asked(clock.instant());
        return frame -> {
            frame.call("lunarlight_told_set_ms").handle(in(frame)).whole(now).done();
            return work.apply(frame);
        };
    }
}
