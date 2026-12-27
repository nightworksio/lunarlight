package io.nightworks.lunarlight.trace;

import io.nightworks.lunarlight.LunarlightException;
import io.nightworks.lunarlight.internal.FullEngine;
import io.nightworks.lunarlight.internal.Given;
import io.nightworks.lunarlight.internal.Kept;

/** A sum that only ever grows, for each set of attributes. */
public final class Counter implements AutoCloseable {
    private final String name;
    private final Kept kept;

    Counter(String name, Kept kept) {
        this.name = name;
        this.kept = kept;
    }

    /** Its name. */
    public String name() {
        return name;
    }

    /**
     * Adds {@code value} to the sum of {@code attributes}, each text of them through the redactor.
     *
     * @throws LunarlightException of kind {@code request} where it is below nothing
     */
    public void add(long value, Attributes attributes) {
        Given.here(attributes, "attributes");
        if (value < 0) {
            throw new LunarlightException(
                    LunarlightException.REQUEST, "a counter only grows, and " + value + " is less");
        }
        FullEngine.run(
                frame -> {
                    frame.call("lunarlight_trace_counter_add")
                            .handle(kept.in(frame))
                            .whole(value)
                            .json(attributes.written())
                            .done();
                    return null;
                });
    }

    /** Frees it. Its meter keeps what it counted. */
    @Override
    public void close() {
        kept.close();
    }

    @Override
    public String toString() {
        return "Counter(" + name + ")";
    }
}
