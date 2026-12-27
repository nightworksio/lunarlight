package io.nightworks.lunarlight.trace;

import io.nightworks.lunarlight.internal.FullEngine;
import io.nightworks.lunarlight.internal.Given;
import io.nightworks.lunarlight.internal.Kept;

/** What is measured of each piece of work, in buckets, for each set of attributes. */
public final class Histogram implements AutoCloseable {
    private final String name;
    private final Kept kept;

    Histogram(String name, Kept kept) {
        this.name = name;
        this.kept = kept;
    }

    /** The bounds of the buckets where none are given, as OpenTelemetry has them. */
    public static double[] defaultBounds() {
        return new double[] {
            0, 5, 10, 25, 50, 75, 100, 250, 500, 750, 1000, 2500, 5000, 7500, 10000
        };
    }

    /** The bounds its conventions give a duration in seconds. */
    public static double[] secondsBounds() {
        return new double[] {
            0.005, 0.01, 0.025, 0.05, 0.075, 0.1, 0.25, 0.5, 0.75, 1, 2.5, 5, 7.5, 10
        };
    }

    /** Its name. */
    public String name() {
        return name;
    }

    /**
     * Counts {@code value} in the buckets of {@code attributes}, each text of them through the
     * redactor. A value that is no number or infinite is passed over.
     */
    public void measure(double value, Attributes attributes) {
        Given.here(attributes, "attributes");
        FullEngine.run(
                frame -> {
                    frame.call("lunarlight_trace_histogram_record")
                            .handle(kept.in(frame))
                            .fraction(value)
                            .json(attributes.written())
                            .done();
                    return null;
                });
    }

    /** Frees it. Its meter keeps what it measured. */
    @Override
    public void close() {
        kept.close();
    }

    @Override
    public String toString() {
        return "Histogram(" + name + ")";
    }
}
