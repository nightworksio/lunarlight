package io.nightworks.lunarlight.redact;

import io.nightworks.lunarlight.internal.FullEngine;
import io.nightworks.lunarlight.internal.Given;
import io.nightworks.lunarlight.internal.Json;
import io.nightworks.lunarlight.internal.Kept;
import java.util.List;
import org.jspecify.annotations.Nullable;

/**
 * Tells whether a recorded value still holds what is taken again, where a service makes some values
 * afresh on every run.
 */
public final class Alike implements AutoCloseable {
    private final Kept kept;

    /** The comparison that holds the values {@code fresh} names to their shape alone. */
    public Alike(Fresh fresh) {
        Given.here(fresh, "fresh");
        kept =
                FullEngine.keep(
                        frame ->
                                frame.call("lunarlight_alike_new")
                                        .flag(fresh.uuids)
                                        .numbers(fresh.hex)
                                        .flag(fresh.moments)
                                        .made("lunarlight_alike_free"));
    }

    /**
     * The JSON Pointers of the first difference of the JSON {@code taken} from the JSON {@code
     * held}, or none where they are alike.
     */
    public @Nullable List<String> difference(String held, String taken) {
        Given.here(held, "held");
        Given.here(taken, "taken");
        Object pointers =
                FullEngine.run(
                        frame ->
                                frame.call("lunarlight_alike_difference")
                                        .handle(kept.in(frame))
                                        .text(held)
                                        .text(taken)
                                        .read());
        return pointers == null ? null : Json.texts(pointers);
    }

    /** Frees what the engine holds of it. */
    @Override
    public void close() {
        kept.close();
    }
}
