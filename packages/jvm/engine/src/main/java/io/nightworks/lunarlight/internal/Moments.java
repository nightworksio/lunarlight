package io.nightworks.lunarlight.internal;

import io.nightworks.lunarlight.LunarlightException;
import java.time.Duration;
import java.time.Instant;
import java.util.Collections;
import java.util.Map;
import org.jspecify.annotations.Nullable;

/**
 * An instant as the engine is handed one and as it answers one: the whole milliseconds since the
 * Unix epoch, from the year -9999 to the year 9999.
 *
 * <p>What is finer than a millisecond is cut one way in every language: an instant something is
 * asked at toward the past, and one something is kept until to the next millisecond, so that
 * nothing is forgotten early.
 */
public final class Moments {
    /** The first instant the engine holds. */
    static final long FIRST = -377_705_023_201_000L;

    /** The last instant the engine holds. */
    static final long LAST = 253_402_207_200_999L;

    private static final int MILLIS = 1000;
    private static final int NANOS_OF_A_MILLI = 1_000_000;
    private static final String MILLISECONDS = "milliseconds";

    private Moments() {}

    private static boolean isBefore(Instant at) {
        return at.getEpochSecond() < FIRST / MILLIS;
    }

    private static boolean isAfter(Instant at) {
        // The last second is held whole.
        return at.getEpochSecond() > LAST / MILLIS;
    }

    /**
     * The instant something is asked at, such as the one a clock tells. One the engine does not
     * hold is refused, of kind {@code request}.
     */
    public static long asked(Instant at) {
        if (isBefore(at) || isAfter(at)) {
            throw new LunarlightException(
                    LunarlightException.REQUEST,
                    "the instant is before the first the engine holds or after the last");
        }
        return at.toEpochMilli();
    }

    /**
     * The instant something is kept until, such as the one a secret expires at: the first the
     * engine holds for one before it, and the last for one after it.
     */
    static long kept(Instant until) {
        if (isBefore(until)) {
            return FIRST;
        }
        if (isAfter(until)) {
            return LAST;
        }
        long past = until.getNano() % NANOS_OF_A_MILLI == 0 ? 0 : 1;
        return Math.min(until.toEpochMilli() + past, LAST);
    }

    /** The instant {@code at}, which something is asked at, as a request writes it. */
    public static Map<String, Object> written(Instant at) {
        return Collections.singletonMap(MILLISECONDS, asked(at));
    }

    /** The instant {@code value} is, as the engine answers one. */
    public static Instant read(@Nullable Object value) {
        return Instant.ofEpochMilli(Json.whole(Json.object(value).get(MILLISECONDS)));
    }

    /**
     * The whole seconds that hold {@code length}: a part of one is cut up to the next, so that what
     * is kept for it is not let go early. A length below none is refused, of kind {@code request}.
     */
    public static long held(Duration length) {
        if (length.isNegative()) {
            throw new LunarlightException(
                    LunarlightException.REQUEST, "a length of time is below none");
        }
        long seconds = length.getSeconds();
        return length.getNano() == 0 || seconds == Long.MAX_VALUE ? seconds : seconds + 1;
    }
}
