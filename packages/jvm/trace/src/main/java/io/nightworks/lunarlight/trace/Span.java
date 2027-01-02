package io.nightworks.lunarlight.trace;

import io.nightworks.lunarlight.internal.Frame;
import io.nightworks.lunarlight.internal.Given;
import io.nightworks.lunarlight.internal.Handle;
import io.nightworks.lunarlight.internal.Kept;
import java.time.Clock;
import java.time.Duration;
import java.time.Instant;
import java.util.Arrays;
import java.util.Collections;
import java.util.concurrent.atomic.AtomicBoolean;
import java.util.function.UnaryOperator;

/**
 * One piece of work, from when a {@link Tracer} began it until it ends. {@link #close} ends it, so
 * a {@code try} over the work is all it takes.
 */
public final class Span implements AutoCloseable {
    /** The longest a span is told it lasted, which is 292 years. */
    private static final Duration LONGEST = Duration.ofNanos(Long.MAX_VALUE);

    private final Kept kept;
    private final SpanContext context;
    private final Instant began;
    private final Clock clock;
    private final AtomicBoolean closed = new AtomicBoolean();

    Span(Handle handle, SpanContext context, Instant began, Clock clock) {
        this.kept = PackageEngine.ENGINE.held(handle);
        this.context = context;
        this.began = began;
        this.clock = clock;
    }

    /** Where it stands in its trace: what a request carries on, and a child is begun with. */
    public SpanContext context() {
        return context;
    }

    private Frame.Call call(Frame frame, String function) {
        return frame.call("lunarlight_trace_span_" + function).handle(kept.in(frame));
    }

    private void tell(String function, UnaryOperator<Frame.Call> what) {
        PackageEngine.ENGINE.run(
                frame -> {
                    what.apply(call(frame, function)).done();
                    return null;
                });
    }

    /** Whether what it is told is kept: it has not ended, and its trace is sampled. */
    public boolean recording() {
        return PackageEngine.ENGINE.run(frame -> call(frame, "recording").holds());
    }

    /** Names it otherwise than it was begun. */
    public void rename(String name) {
        Given.here(name, "name");
        tell("name", call -> call.text(name));
    }

    /** Says {@code attributes} of it, through the redactor. */
    public void set(Attributes attributes) {
        Given.here(attributes, "attributes");
        tell("set", call -> call.json(attributes.written()));
    }

    /** Says how it went. */
    public void status(Status status) {
        Given.here(status, "status");
        tell("status", call -> call.json(status.written()));
    }

    /**
     * Ends it now, and keeps it where its trace is sampled. What it is told after is not kept. It
     * lasted for as long as the clock went on since it was begun, and for no time where the clock
     * was set back.
     */
    public void end() {
        long lasted = nanoseconds(Duration.between(began, clock.instant()));
        tell("end_ns", call -> call.whole(lasted));
    }

    /** The nanoseconds of {@code length}, none below none and the most a {@code long} holds. */
    private static long nanoseconds(Duration length) {
        Duration lasted = Collections.max(Arrays.asList(length, Duration.ZERO));
        return Collections.min(Arrays.asList(lasted, LONGEST)).toNanos();
    }

    /** Ends it, unless it has ended, and frees what the engine holds of it. */
    @Override
    public void close() {
        if (closed.getAndSet(true)) {
            return;
        }
        try {
            end();
        } finally {
            kept.close();
        }
    }

    @Override
    public String toString() {
        return "Span(" + context + ")";
    }
}
