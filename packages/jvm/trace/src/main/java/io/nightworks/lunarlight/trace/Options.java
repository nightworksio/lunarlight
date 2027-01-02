package io.nightworks.lunarlight.trace;

import io.nightworks.lunarlight.internal.Given;
import java.security.SecureRandom;
import java.time.Clock;
import java.time.Duration;
import java.util.Collections;
import java.util.LinkedHashMap;
import java.util.Map;
import java.util.Random;
import org.jspecify.annotations.Nullable;

/** What a {@link Tracer}, a {@link Meter} and a {@link Logger} are made with. A setter copies. */
public final class Options {
    /** How many records go in one export unless another number is set. */
    public static final int DEFAULT_BATCH = 512;

    /** What ships. */
    public static final Options STANDARD =
            new Options(
                    Collections.emptyMap(),
                    Collections.emptyMap(),
                    Clock.systemUTC(),
                    new SecureRandom());

    private final Map<String, Object> described;
    private final Map<String, Object> limits;
    private final Clock clock;
    private final Random random;

    private Options(
            Map<String, Object> described,
            Map<String, Object> limits,
            Clock clock,
            Random random) {
        this.described = described;
        this.limits = limits;
        this.clock = clock;
        this.random = random;
    }

    private static Map<String, Object> more(Map<String, Object> than, String name, Object value) {
        Map<String, Object> more = new LinkedHashMap<>(than);
        more.put(name, value);
        return more;
    }

    private Options with(String name, Object value) {
        return new Options(more(described, name, value), limits, clock, random);
    }

    private Options limit(String name, Object value) {
        return new Options(described, more(limits, name, value), clock, random);
    }

    /** With what is said of the service beside its name. */
    public Options resource(Attributes resource) {
        Given.here(resource, "resource");
        return with("resource", resource.written());
    }

    /** With the library that writes what is kept, and its version or none. */
    public Options scope(String name, @Nullable String version) {
        Given.here(name, "name");
        Map<String, @Nullable Object> scope = new LinkedHashMap<>();
        scope.put("name", name);
        scope.put("version", version);
        return with("scope", scope);
    }

    /** With a trace of its own begun for each request, for a service strangers call. A tracer's. */
    public Options restarting() {
        return with("restarting", true);
    }

    /** With how many records are held, past which one more is dropped. */
    public Options records(int records) {
        return limit("records", records);
    }

    /** With how many records go in one export. */
    public Options batch(int batch) {
        return limit("batch", batch);
    }

    /** With how many attributes each record keeps. */
    public Options attributes(int attributes) {
        return limit("attributes", attributes);
    }

    /** With how many bytes are kept of a text. */
    public Options value(int bytes) {
        return limit("value", bytes);
    }

    /** With how long a record waits before it is due to be sent. */
    public Options waiting(Duration waiting) {
        Given.here(waiting, "waiting");
        return limit("wait_ms", waiting.toMillis());
    }

    /** With how many sets of attributes a metric keeps. */
    public Options series(int series) {
        return limit("series", series);
    }

    /** With how many bytes everything that is held counts for, past which one more is dropped. */
    public Options bytes(long bytes) {
        return limit("bytes", bytes);
    }

    /**
     * With the clock the time is read from. What reads it is refused, of kind {@code request},
     * where it tells an instant before the year -9999 or past the year 9999.
     */
    public Options clock(Clock clock) {
        Given.here(clock, "clock");
        return new Options(described, limits, clock, random);
    }

    /** With what the ids of a trace and a span are drawn from. */
    public Options random(Random random) {
        Given.here(random, "random");
        return new Options(described, limits, clock, random);
    }

    Map<String, Object> described(String service) {
        Map<String, Object> written = new LinkedHashMap<>(described);
        written.put("service", service);
        if (!limits.isEmpty()) {
            written.put("limits", limits);
        }
        return written;
    }

    int batch() {
        Object batch = limits.get("batch");
        return batch == null ? DEFAULT_BATCH : Math.max(1, (Integer) batch);
    }

    Clock clock() {
        return clock;
    }

    Random random() {
        return random;
    }
}
