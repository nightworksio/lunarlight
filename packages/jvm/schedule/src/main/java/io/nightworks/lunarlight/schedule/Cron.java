package io.nightworks.lunarlight.schedule;

import io.nightworks.lunarlight.internal.Answer;
import io.nightworks.lunarlight.internal.Given;
import io.nightworks.lunarlight.internal.Json;
import io.nightworks.lunarlight.internal.PhoneEngine;
import io.nightworks.lunarlight.internal.Word;
import java.util.Collections;
import java.util.EnumMap;
import java.util.List;
import java.util.Map;
import java.util.Objects;
import java.util.SortedSet;
import java.util.TreeSet;

/** A cron expression, read: which values each of its fields fires at. */
public final class Cron {
    private final Map<Field, SortedSet<Integer>> values;
    private final boolean eitherDay;

    private Cron(Answer read) {
        values = new EnumMap<>(Field.class);
        for (Field field : Field.values()) {
            List<Integer> each = read.each(Word.of(field), Json::count);
            values.put(field, Collections.unmodifiableSortedSet(new TreeSet<>(each)));
        }
        eitherDay = read.flag("either_day");
    }

    /**
     * The expression {@code text}.
     *
     * @throws io.nightworks.lunarlight.LunarlightException where it is none, with the {@code field}
     *     it is about
     */
    public static Cron read(String text) {
        Given.here(text, "text");
        Object read =
                PhoneEngine.run(frame -> frame.call("lunarlight_schedule_cron").text(text).read());
        return new Cron(Answer.of(read));
    }

    /** The values of {@code field}, from the least. Sunday is 0. */
    public SortedSet<Integer> values(Field field) {
        Given.here(field, "field");
        return Objects.requireNonNull(values.get(field));
    }

    /** Whether a day that either of its two days names is enough. */
    public boolean eitherDay() {
        return eitherDay;
    }

    /** A field of an expression. */
    public enum Field {
        /** The minute. */
        MINUTE,
        /** The hour. */
        HOUR,
        /** The day of the month. */
        DAY,
        /** The month. */
        MONTH,
        /** The day of the week. */
        WEEKDAY
    }
}
