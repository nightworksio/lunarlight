package io.nightworks.lunarlight.problem;

import io.nightworks.lunarlight.internal.Answer;
import io.nightworks.lunarlight.internal.FullEngine;
import io.nightworks.lunarlight.internal.Given;
import io.nightworks.lunarlight.internal.Json;
import java.time.Duration;
import java.util.LinkedHashMap;
import java.util.Map;
import org.jspecify.annotations.Nullable;

/** How often to try, and how long to wait in between. */
public final class Retry {
    private final Map<String, Object> written;

    private Retry(Map<String, Object> written) {
        this.written = written;
    }

    /** {@code attempts} tries, the waits between them from 200 ms on, each twice the one before. */
    public static Retry times(long attempts) {
        Map<String, Object> written = new LinkedHashMap<>();
        written.put("attempts", attempts);
        return new Retry(written);
    }

    /**
     * The same with waits from {@code first}, each twice the one before, to {@code longest} at the
     * most, and with {@code jitter} spread over the half below it.
     */
    public Retry waiting(Duration first, Duration longest, boolean jitter) {
        Given.here(first, "first");
        Given.here(longest, "longest");
        Map<String, Object> backoff = new LinkedHashMap<>();
        backoff.put("first_ms", Math.max(first.toMillis(), 0));
        backoff.put("longest_ms", Math.max(longest.toMillis(), 0));
        backoff.put("jitter", jitter);
        Map<String, Object> changed = new LinkedHashMap<>(written);
        changed.put("backoff", backoff);
        return new Retry(changed);
    }

    /**
     * What there is to do after {@code attempt} tries.
     *
     * @param draw two random bytes as a number, which a wait with jitter is spread by, or none
     * @throws io.nightworks.lunarlight.LunarlightException of kind {@code out_of_range} where
     *     {@code draw} is past 16 bits
     */
    public Wait after(long attempt, @Nullable Long draw) {
        Map<String, @Nullable Object> asked = new LinkedHashMap<>();
        asked.put("retry", written);
        asked.put("attempt", attempt);
        asked.put("draw", draw);
        Object answer =
                FullEngine.run(frame -> frame.call("lunarlight_problem_retry").json(asked).read());
        Answer read = Answer.of(answer);
        return new Wait(read.orNone("wait_ms", Json::whole), read.textOrNone("said"));
    }

    /** What there is to do after a try. */
    public static final class Wait {
        private final @Nullable Long millis;
        private final @Nullable String said;

        private Wait(@Nullable Long millis, @Nullable String said) {
            this.millis = millis;
            this.said = said;
        }

        /** How long to wait before the next try, or none where it is given up on. */
        public @Nullable Duration duration() {
            return millis == null ? null : Duration.ofMillis(millis);
        }

        /** How the failure reads where it is given up on, or none. */
        public @Nullable String said() {
            return said;
        }
    }
}
