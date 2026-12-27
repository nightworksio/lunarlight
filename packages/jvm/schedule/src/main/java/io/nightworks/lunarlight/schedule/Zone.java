package io.nightworks.lunarlight.schedule;

import io.nightworks.lunarlight.LunarlightException;
import io.nightworks.lunarlight.internal.Answer;
import io.nightworks.lunarlight.internal.Frame;
import io.nightworks.lunarlight.internal.Given;
import io.nightworks.lunarlight.internal.Json;
import io.nightworks.lunarlight.internal.Kept;
import io.nightworks.lunarlight.internal.PhoneEngine;
import java.time.Instant;
import java.time.LocalDateTime;
import java.time.ZoneId;
import java.util.ArrayList;
import java.util.Collection;
import java.util.Collections;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;
import org.jspecify.annotations.Nullable;

/**
 * A time zone, and what is asked of its wall clock: when a cron expression fires and whether a
 * quiet window holds.
 *
 * <p>One is made of the zone the platform itself has, so the kit carries no time zone database, and
 * the rules are those of the device's last update. It is made once and kept; {@link #close()} frees
 * what the engine holds of it, and so does letting go of it. Any number of threads may use one.
 */
public final class Zone implements AutoCloseable {
    private static final String WINDOW = "window";

    /** The most instants one call answers. A caller that wants more asks again after the last. */
    public static final int MOST_FIRES = 1000;

    private final Kept kept;

    private Zone(byte[] file) {
        kept =
                PhoneEngine.keep(
                        frame ->
                                frame.call("lunarlight_zone_tzif")
                                        .bytes(file)
                                        .made("lunarlight_zone_free"));
    }

    /** The zone the platform has as {@code id}. */
    public static Zone of(ZoneId id) {
        Given.here(id, "id");
        return new Zone(ZoneFile.of(id.getRules()));
    }

    /**
     * The zone whose file in the time zone database (RFC 9636) is {@code file}.
     *
     * @throws LunarlightException of kind {@code request} where it is no such file
     */
    public static Zone ofFile(byte[] file) {
        Given.here(file, "file");
        return new Zone(file.clone());
    }

    /**
     * The first {@code count} instants {@code cron} fires at after {@code after}, or fewer where
     * there are no more before the year 10000.
     *
     * @throws LunarlightException of the expression's kind, such as {@code out_of_bounds}, with the
     *     {@code field} it is about
     */
    public List<Instant> fires(String cron, Instant after, int count) {
        Given.here(cron, "cron");
        Given.here(after, "after");
        Map<String, Object> firing = new LinkedHashMap<>();
        firing.put("cron", cron);
        firing.put("after", written(after));
        firing.put("count", count);
        return Json.each(asked("lunarlight_schedule_fires", firing), Json::instant);
    }

    /**
     * The stretch of a window of every day, {@code 22:00-07:00}, that each instant is in or comes
     * before. A window is checked where it is asked about none.
     */
    public List<Stretch> quiet(String window, Collection<Instant> at) {
        Given.here(window, WINDOW);
        Given.here(at, "at");
        return stretches(asked("lunarlight_schedule_quiet", windowed(window, at)), at.size());
    }

    /** Whether {@code at} is in the window of every day {@code window}. */
    public boolean isQuiet(String window, Instant at) {
        Given.here(window, WINDOW);
        Given.here(at, "at");
        return quiet(window, Collections.singletonList(at)).get(0).holds();
    }

    /** The same of a window of chosen days, {@code Mon-Fri 22:00-07:00; Sat-Sun}. */
    public Week weekly(String window, Collection<Instant> at) {
        Given.here(window, WINDOW);
        Given.here(at, "at");
        Answer read = Answer.of(asked("lunarlight_schedule_weekly", windowed(window, at)));
        return new Week(
                read.text("written"),
                read.read("stretches", stretches -> stretches(stretches, at.size())));
    }

    /**
     * The instant a time on this zone's wall clock stands for, the first of two where the clocks go
     * back over it, or none past the last instant there is. A fraction of a second is left out.
     */
    public @Nullable Instant instant(LocalDateTime wall, Gap gap) {
        Given.here(wall, "wall");
        Given.here(gap, "gap");
        Map<String, Object> placed = new LinkedHashMap<>();
        String second = written(wall.withNano(0));
        // Java leaves the seconds out where there are none.
        placed.put("wall", wall.getSecond() == 0 ? second + ":00" : second);
        placed.put("gap", gap == Gap.JUMP ? "jump" : "shift");
        String at =
                PhoneEngine.run(
                        frame ->
                                call(frame, "lunarlight_schedule_instant")
                                        .json(placed)
                                        .answeredOrNone());
        return at == null ? null : Json.instant(at);
    }

    private Frame.Call call(Frame frame, String function) {
        return frame.call(function).handle(kept.in(frame));
    }

    private @Nullable Object asked(String function, Object request) {
        return PhoneEngine.run(frame -> call(frame, function).json(request).read());
    }

    private static Map<String, Object> windowed(String window, Collection<Instant> at) {
        List<Object> instants = new ArrayList<>();
        for (Instant one : at) {
            instants.add(written(one));
        }
        Map<String, Object> asked = new LinkedHashMap<>();
        asked.put(WINDOW, window);
        asked.put("at", instants);
        return asked;
    }

    /**
     * {@code moment} as the engine reads one. A year before the common era has six digits there,
     * and as many as it needs in Java.
     */
    private static String written(Object moment) {
        String text = moment.toString();
        return text.startsWith("-") && text.indexOf('-', 1) == 5 ? "-00" + text.substring(1) : text;
    }

    private static List<Stretch> stretches(@Nullable Object read, int asked) {
        List<Stretch> stretches = Json.each(read, Stretch::new);
        if (stretches.size() != asked) {
            throw Json.unread();
        }
        return stretches;
    }

    /** Frees what the engine holds of it. A zone that is closed answers nothing more. */
    @Override
    public void close() {
        kept.close();
    }

    /** What a time the clocks skip stands for. */
    public enum Gap {
        /** The instant the clocks jump over it. */
        JUMP,
        /** The time as far past the jump as it is past the start of the gap. */
        SHIFT
    }
}
