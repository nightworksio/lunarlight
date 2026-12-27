package io.nightworks.lunarlight;

import io.nightworks.lunarlight.internal.Given;
import java.io.IOException;

/**
 * A request that went unanswered. It is an {@link IOException}, as that is what every client of
 * Java's throws, and code that is handed a client catches.
 */
public final class UnansweredException extends IOException {
    private static final long serialVersionUID = 1L;

    private final Unanswered why;

    /** A request that went unanswered the way {@code why} says. */
    public UnansweredException(Unanswered why) {
        this(why, "the request went unanswered: " + why);
    }

    /** The same, said as {@code message}, which holds no part of the request that is a secret. */
    public UnansweredException(Unanswered why, String message) {
        super(message);
        Given.here(why, "why");
        Given.here(message, "message");
        this.why = why;
    }

    /** The way it went unanswered. */
    public Unanswered why() {
        return why;
    }
}
