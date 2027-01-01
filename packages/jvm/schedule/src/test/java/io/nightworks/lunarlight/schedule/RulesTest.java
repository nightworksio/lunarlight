package io.nightworks.lunarlight.schedule;

import static org.junit.jupiter.api.Assertions.assertEquals;

import java.nio.charset.StandardCharsets;
import java.time.DayOfWeek;
import java.time.Instant;
import java.time.LocalDateTime;
import java.time.LocalTime;
import java.time.Month;
import java.time.ZoneOffset;
import java.time.zone.ZoneOffsetTransition;
import java.time.zone.ZoneOffsetTransitionRule;
import java.time.zone.ZoneOffsetTransitionRule.TimeDefinition;
import java.time.zone.ZoneRules;
import java.util.Arrays;
import java.util.Collections;
import org.jspecify.annotations.Nullable;
import org.junit.jupiter.api.Test;

/**
 * Rules that no zone of the platform has, each written as a file the engine reads the same time
 * from: by a footer where one can say them, and change by change where none can.
 */
class RulesTest {
    private static final ZoneOffset STANDARD = ZoneOffset.UTC;
    private static final ZoneOffset SUMMER = ZoneOffset.ofHours(1);

    /** The change of every year in {@code month}, on {@code day} or the {@code weekday} from it. */
    private static ZoneOffsetTransitionRule rule(
            Month month,
            int day,
            @Nullable DayOfWeek weekday,
            boolean endsTheDay,
            ZoneOffset before,
            ZoneOffset after) {
        return ZoneOffsetTransitionRule.of(
                month,
                day,
                weekday,
                endsTheDay ? LocalTime.MIDNIGHT : LocalTime.of(2, 0),
                endsTheDay,
                TimeDefinition.WALL,
                STANDARD,
                before,
                after);
    }

    private static ZoneOffsetTransitionRule spring(int day, @Nullable DayOfWeek weekday) {
        return rule(Month.MARCH, day, weekday, false, STANDARD, SUMMER);
    }

    private static ZoneOffsetTransitionRule autumn() {
        return rule(Month.OCTOBER, 1, DayOfWeek.SUNDAY, false, SUMMER, STANDARD);
    }

    /** The rules of a zone that is at {@code after} from the end of 2000, and then goes by these. */
    private static ZoneRules rules(ZoneOffset after, ZoneOffsetTransitionRule... yearly) {
        ZoneOffset before = ZoneOffset.ofTotalSeconds(after.getTotalSeconds() + 3600);
        return ZoneRules.of(
                after,
                before,
                Collections.emptyList(),
                Collections.singletonList(
                        ZoneOffsetTransition.of(
                                LocalDateTime.of(2000, 12, 1, 2, 0), before, after)),
                Arrays.asList(yearly));
    }

    /** The footer of the file of {@code rules}, read as the engine reads it. */
    private static String footer(ZoneRules rules) {
        byte[] file = ZoneFile.of(rules);
        try (Zone zone = Zone.ofFile(file)) {
            for (int year : new int[] {2001, 2026, 9998}) {
                for (int day = 1; day <= 365; day += 2) {
                    LocalDateTime noon = LocalDateTime.of(year, 1, 1, 12, 0).withDayOfYear(day);
                    Instant expected = noon.toInstant(rules.getOffset(noon));
                    assertEquals(expected, zone.instant(noon, Zone.Gap.SHIFT), noon.toString());
                }
            }
        }
        String[] lines = new String(file, StandardCharsets.ISO_8859_1).split("\n", -1);
        return lines[lines.length - 2];
    }

    @Test
    void whatAFooterSaysIsWrittenAsOne() {
        assertEquals(
                "<+00>0<+01>-1,M3.5.0/2,M10.1.0/2",
                footer(rules(STANDARD, spring(-1, DayOfWeek.SUNDAY), autumn())));
        // The first Sunday from the 13th on is five days after the second Tuesday, so two in the
        // morning of it is 122 hours after that one begins.
        assertEquals(
                "<+00>0<+01>-1,M3.2.2/122,M10.1.0/2",
                footer(rules(STANDARD, spring(13, DayOfWeek.SUNDAY), autumn())));
    }

    @Test
    void anOffsetOfSecondsIsSaidToTheSecond() {
        ZoneOffset standard = ZoneOffset.ofHoursMinutesSeconds(0, 19, 32);
        ZoneOffset summer = ZoneOffset.ofHoursMinutesSeconds(1, 19, 32);
        assertEquals(
                "<+001932>-0:19:32<+011932>-1:19:32,M3.5.0/2,M10.1.0/2",
                footer(
                        rules(
                                standard,
                                rule(
                                        Month.MARCH, -1, DayOfWeek.SUNDAY, false, standard,
                                        summer),
                                rule(
                                        Month.OCTOBER, 1, DayOfWeek.SUNDAY, false, summer,
                                        standard))));
    }

    @Test
    void whatNoFooterSaysIsWrittenChangeByChange() {
        ZoneOffsetTransitionRule[] unsaid = {
            // A day of the month, whichever of the week it is.
            spring(25, null),
            // The last Sunday but one, and the first from the 29th on.
            spring(-8, DayOfWeek.SUNDAY),
            spring(29, DayOfWeek.SUNDAY),
            // The end of the first Sunday from the 7th on, which is a week and a day on.
            rule(Month.MARCH, 7, DayOfWeek.SUNDAY, true, STANDARD, SUMMER),
        };
        for (ZoneOffsetTransitionRule one : unsaid) {
            assertEquals("", footer(rules(STANDARD, one, autumn())), one.toString());
        }
        ZoneOffset more = ZoneOffset.ofHours(2);
        assertEquals(
                "",
                footer(
                        rules(
                                STANDARD,
                                spring(-1, DayOfWeek.SUNDAY),
                                rule(Month.JUNE, 1, DayOfWeek.SUNDAY, false, SUMMER, more),
                                rule(Month.OCTOBER, 1, DayOfWeek.SUNDAY, false, more, STANDARD))));
    }
}
