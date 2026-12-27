package io.nightworks.lunarlight.egress;

import io.nightworks.lunarlight.internal.Answer;
import java.util.List;
import org.jspecify.annotations.Nullable;

/** A connection the policy lets be made. */
public final class Passed {
    private final String host;
    private final @Nullable List<String> addresses;

    Passed(Answer read) {
        host = read.text("host");
        addresses = Opened.addresses(read);
    }

    /** The host as the connection is made to it, so every client reads the same one. */
    public String host() {
        return host;
    }

    /**
     * The addresses it may be made to and nothing else, or none where the policy holds it to none.
     * A client that looks the name up again may be led elsewhere.
     */
    public @Nullable List<String> addresses() {
        return addresses;
    }

    @Override
    public String toString() {
        return host + (addresses == null ? "" : " at " + addresses);
    }
}
