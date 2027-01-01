package io.nightworks.lunarlight.schedule;

import java.io.ByteArrayOutputStream;
import java.nio.charset.StandardCharsets;
import java.time.DayOfWeek;
import java.time.Instant;
import java.time.Month;
import java.time.ZoneOffset;
import java.time.zone.ZoneOffsetTransition;
import java.time.zone.ZoneOffsetTransitionRule;
import java.time.zone.ZoneRules;
import java.util.ArrayList;
import java.util.Collections;
import java.util.List;
import org.jspecify.annotations.Nullable;

/**
 * The rules of a zone as the file the time zone database would have of it (RFC 9636), which is what
 * the engine reads. The platform gives its rules through {@link ZoneRules} on every Java and every
 * Android, and the bytes of its own files through no API of either.
 *
 * <p>Each change of the offset is written as it is. The rules a zone changes by every year from
 * here on are written as the file's footer, where a footer can say them, and otherwise as every
 * change up to the last year there is. The engine reads the offsets and neither the names nor what
 * was called daylight saving time, so an offset is named by its digits, and is marked as daylight
 * saving time where the footer has it so, which is all a reader holds the two together by.
 */
final class ZoneFile {
    private static final int LAST_YEAR = 9999;
    private static final int DAY = 24 * 60 * 60;
    private static final int WEEK = 7;

    /** The furthest from its day a footer may say a change is. */
    private static final int MOST_CLOCK = 167 * 60 * 60;

    private static final byte[] UTC = {'U', 'T', 'C', 0};

    /** Each offset the zone has been at, once, in seconds. */
    private final List<Integer> offsets = new ArrayList<>();

    private final List<Long> instants = new ArrayList<>();
    private final List<Integer> places = new ArrayList<>();

    private ZoneFile() {}

    static byte[] of(ZoneRules rules) {
        ZoneFile file = new ZoneFile();
        List<ZoneOffsetTransition> changes = rules.getTransitions();
        if (changes.isEmpty()) {
            file.place(rules.getOffset(Instant.EPOCH));
            return file.written("", null);
        }
        file.place(changes.get(0).getOffsetBefore());
        changes.forEach(file::add);
        ZoneOffsetTransition last = changes.get(changes.size() - 1);
        List<ZoneOffsetTransitionRule> yearly = rules.getTransitionRules();
        if (yearly.isEmpty()) {
            // With no footer, the offset stays what the last change made it.
            return file.written("", null);
        }
        ZoneOffset summer = summer(yearly);
        String footer = summer == null ? null : footer(yearly, summer);
        // A reader holds a footer to the last change before it, so the first the rules make is
        // written out too.
        int year = last.getDateTimeBefore().getYear();
        int until = footer == null ? LAST_YEAR : year + 1;
        for (; year <= until; year++) {
            List<ZoneOffsetTransition> changing = new ArrayList<>();
            for (ZoneOffsetTransitionRule rule : yearly) {
                changing.add(rule.createTransition(year));
            }
            Collections.sort(changing);
            for (ZoneOffsetTransition change : changing) {
                if (change.compareTo(last) > 0) {
                    file.add(change);
                }
            }
        }
        return footer == null ? file.written("", null) : file.written(footer, summer);
    }

    private void add(ZoneOffsetTransition change) {
        instants.add(change.toEpochSecond());
        places.add(place(change.getOffsetAfter()));
    }

    /** The place of {@code offset} among the offsets, added where it is the first. */
    private int place(ZoneOffset offset) {
        int seconds = offset.getTotalSeconds();
        int place = offsets.indexOf(seconds);
        if (place < 0) {
            place = offsets.size();
            offsets.add(seconds);
        }
        return place;
    }

    /**
     * The file: a first block for a reader of the first version, of no change and one offset, then
     * the block of 64-bit times and the footer.
     */
    private byte[] written(String footer, @Nullable ZoneOffset summer) {
        ByteArrayOutputStream out = new ByteArrayOutputStream();
        header(out, 0, 1, UTC.length);
        number(out, 0, 4);
        number(out, 0, 2);
        bytes(out, UTC);

        ByteArrayOutputStream names = new ByteArrayOutputStream();
        List<Integer> starts = new ArrayList<>();
        for (int offset : offsets) {
            starts.add(names.size());
            text(names, abbreviation(offset));
            names.write(0);
        }
        header(out, instants.size(), offsets.size(), names.size());
        for (long instant : instants) {
            number(out, instant, 8);
        }
        for (int place : places) {
            out.write(place);
        }
        for (int place = 0; place < offsets.size(); place++) {
            int offset = offsets.get(place);
            number(out, offset, 4);
            out.write(summer != null && summer.getTotalSeconds() == offset ? 1 : 0);
            out.write(starts.get(place));
        }
        bytes(out, names.toByteArray());
        text(out, "\n" + footer + "\n");
        return out.toByteArray();
    }

    private static void header(ByteArrayOutputStream out, int changes, int offsets, int names) {
        // The third version is the one whose footer's times may be before a day or past it.
        text(out, "TZif3");
        bytes(out, new byte[15]);
        for (int count : new int[] {0, 0, 0, changes, offsets, names}) {
            number(out, count, 4);
        }
    }

    /** {@code number} in {@code length} bytes, the greatest first. */
    private static void number(ByteArrayOutputStream out, long number, int length) {
        for (int place = length - 1; place >= 0; place--) {
            out.write((int) (number >> 8 * place));
        }
    }

    private static void text(ByteArrayOutputStream out, String text) {
        bytes(out, text.getBytes(StandardCharsets.US_ASCII));
    }

    // What writes a whole array by itself says it may fail, which writing to memory does not.
    private static void bytes(ByteArrayOutputStream out, byte[] bytes) {
        out.write(bytes, 0, bytes.length);
    }

    /** What an offset is called, `+0530`: the database calls those with no name of their own so. */
    private static String abbreviation(int offset) {
        String sign = offset < 0 ? "-" : "+";
        int seconds = Math.abs(offset);
        StringBuilder name = new StringBuilder(sign).append(two(seconds / 3600));
        if (seconds % 3600 != 0) {
            name.append(two(seconds / 60 % 60));
        }
        if (seconds % 60 != 0) {
            name.append(two(seconds % 60));
        }
        return name.toString();
    }

    private static String two(int number) {
        return number < 10 ? "0" + number : Integer.toString(number);
    }

    /** A length of time as a footer writes one, `-1:30`. */
    private static String clock(int seconds) {
        int length = Math.abs(seconds);
        String written = (seconds < 0 ? "-" : "") + length / 3600;
        if (length % 3600 != 0) {
            written += ":" + two(length / 60 % 60);
        }
        if (length % 60 != 0) {
            written += ":" + two(length % 60);
        }
        return written;
    }

    // An offset is written the other way round there, as what is added to reach UTC.
    private static String offset(ZoneOffset offset) {
        int seconds = offset.getTotalSeconds();
        return "<" + abbreviation(seconds) + ">" + clock(-seconds);
    }

    /** The greater offset of the two the rules take in turn, or none where they are not two. */
    private static @Nullable ZoneOffset summer(List<ZoneOffsetTransitionRule> yearly) {
        if (yearly.size() != 2 || forward(yearly.get(0)) == forward(yearly.get(1))) {
            return null;
        }
        return yearly.get(forward(yearly.get(0)) ? 0 : 1).getOffsetAfter();
    }

    private static boolean forward(ZoneOffsetTransitionRule rule) {
        int before = rule.getOffsetBefore().getTotalSeconds();
        return Integer.signum(rule.getOffsetAfter().getTotalSeconds() - before) == 1;
    }

    /**
     * What goes on after the last change, as a footer says it (POSIX's {@code TZ}), or none where
     * it cannot.
     */
    private static @Nullable String footer(
            List<ZoneOffsetTransitionRule> yearly, ZoneOffset summer) {
        boolean opens = forward(yearly.get(0));
        ZoneOffsetTransitionRule start = yearly.get(opens ? 0 : 1);
        ZoneOffsetTransitionRule end = yearly.get(opens ? 1 : 0);
        String from = date(start);
        String to = date(end);
        if (from == null || to == null) {
            return null;
        }
        return offset(end.getOffsetAfter()) + offset(summer) + "," + from + "," + to;
    }

    /**
     * When {@code rule} changes the offset, as a footer says it: the week of a month, a day of it
     * and the time on the wall clock before the change. A footer names whole weeks of a month
     * alone, so a day that is the first of its kind from the 23rd on is said as the day before it
     * in the fourth week, a day later.
     */
    private static @Nullable String date(ZoneOffsetTransitionRule rule) {
        DayOfWeek weekday = rule.getDayOfWeek();
        if (weekday == null) {
            return null;
        }
        int day = rule.getDayOfMonthIndicator();
        Month month = rule.getMonth();
        int later = 0;
        int week;
        if (day == -1 || (month != Month.FEBRUARY && day == month.minLength() - WEEK + 1)) {
            week = 5;
        } else if (day < 1) {
            return null;
        } else {
            later = (day - 1) % WEEK;
            week = (day - 1) / WEEK + 1;
            if (week > 4) {
                return null;
            }
        }
        int at = rule.isMidnightEndOfDay() ? DAY : rule.getLocalTime().toSecondOfDay();
        int before = rule.getOffsetBefore().getTotalSeconds();
        switch (rule.getTimeDefinition()) {
            case UTC:
                at += before;
                break;
            case STANDARD:
                at += before - rule.getStandardOffset().getTotalSeconds();
                break;
            default:
                break;
        }
        at += later * DAY;
        if (Math.abs(at) > MOST_CLOCK) {
            return null;
        }
        int named = Math.floorMod(weekday.getValue() - later, WEEK);
        return "M" + month.getValue() + "." + week + "." + named + "/" + clock(at);
    }
}
