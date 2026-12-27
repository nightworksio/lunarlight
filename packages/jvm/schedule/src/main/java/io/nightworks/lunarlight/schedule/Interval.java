package io.nightworks.lunarlight.schedule;

import io.nightworks.lunarlight.LunarlightException;
import io.nightworks.lunarlight.internal.Given;
import io.nightworks.lunarlight.internal.Json;
import io.nightworks.lunarlight.internal.PhoneEngine;
import java.time.Instant;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;
import org.jspecify.annotations.Nullable;

/**
 * An instant every so many minutes: each that is a whole number of them after 1 January 1970 at
 * midnight in UTC, so that every process names the same ones.
 *
 * <p>It is for what a cron expression cannot say, whose steps start over each hour, and it reads no
 * wall clock: a time of day is a cron expression's, asked of a {@link Zone}.
 */
public final class Interval {
    /** The most minutes between two instants: those of 365 days. */
    public static final int MOST_MINUTES = 525_600;

    private static final String AFTER = "after";

    private final int minutes;

    private Interval(int minutes) {
        this.minutes = minutes;
    }

    /**
     * An instant every {@code minutes} minutes.
     *
     * @throws LunarlightException of kind {@code interval} where that is less than one, or more
     *     than {@link #MOST_MINUTES}
     */
    public static Interval ofMinutes(int minutes) {
        Interval every = new Interval(minutes);
        every.fires(Instant.EPOCH, 0);
        return every;
    }

    /** How many minutes are between two instants. */
    public int minutes() {
        return minutes;
    }

    /** The first instant after {@code after}, or none where there is none before the year 10000. */
    public @Nullable Instant next(Instant after) {
        Given.here(after, AFTER);
        List<Instant> fires = fires(after, 1);
        return fires.isEmpty() ? null : fires.get(0);
    }

    /**
     * The first {@code count} instants after {@code after}, at most {@link Zone#MOST_FIRES}, or
     * fewer where there are no more before the year 10000.
     */
    public List<Instant> fires(Instant after, int count) {
        Given.here(after, AFTER);
        Map<String, Object> asked = new LinkedHashMap<>();
        asked.put("minutes", minutes);
        asked.put(AFTER, Zone.written(after));
        asked.put("count", count);
        return Json.each(
                PhoneEngine.run(
                        frame -> frame.call("lunarlight_schedule_interval").json(asked).read()),
                Json::instant);
    }

    @Override
    public boolean equals(@Nullable Object other) {
        return other instanceof Interval && ((Interval) other).minutes == minutes;
    }

    @Override
    public int hashCode() {
        return minutes;
    }

    @Override
    public String toString() {
        return minutes + " minutes";
    }
}
