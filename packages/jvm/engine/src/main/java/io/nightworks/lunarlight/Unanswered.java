package io.nightworks.lunarlight;

import io.nightworks.lunarlight.internal.Given;
import java.io.IOException;
import java.io.InterruptedIOException;
import java.net.ConnectException;
import java.net.NoRouteToHostException;
import java.net.UnknownHostException;

/** The way a request went unanswered. */
public enum Unanswered {
    /** It is a request no client sends. */
    UNSENDABLE,
    /** It was not let through. */
    REFUSED,
    /** No connection was made. */
    UNCONNECTED,
    /** The connection broke before the whole answer was there. */
    BROKEN,
    /** The answer took too long. */
    TIMED_OUT;

    // Named and not referred to, as Android has no such class.
    private static final String TIMEOUT = "java.net.http.HttpTimeoutException";

    /**
     * The way {@code failure} of a client's says: that of an {@link UnansweredException}, what the
     * platform's own say of a time that ran out and of a connection that was not made, and {@link
     * #BROKEN} for every other.
     */
    public static Unanswered of(IOException failure) {
        Given.here(failure, "failure");
        if (failure instanceof UnansweredException) {
            return ((UnansweredException) failure).why();
        }
        if (failure instanceof InterruptedIOException) {
            return TIMED_OUT;
        }
        for (Class<?> each = failure.getClass(); each != null; each = each.getSuperclass()) {
            if (each.getName().equals(TIMEOUT)) {
                return TIMED_OUT;
            }
        }
        boolean unconnected =
                failure instanceof ConnectException
                        || failure instanceof NoRouteToHostException
                        || failure instanceof UnknownHostException;
        return unconnected ? UNCONNECTED : BROKEN;
    }
}
