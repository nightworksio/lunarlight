package io.nightworks.lunarlight.schedule;

import static org.junit.jupiter.api.Assertions.assertArrayEquals;
import static org.junit.jupiter.api.Assertions.assertEquals;

import java.nio.ByteBuffer;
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
        LocalTime at = endsTheDay ? LocalTime.MIDNIGHT : LocalTime.of(2, 0);
        return rule(month, day, weekday, at, endsTheDay, before, after);
    }

    private static ZoneOffsetTransitionRule rule(
            Month month,
            int day,
            @Nullable DayOfWeek weekday,
            LocalTime at,
            boolean endsTheDay,
            ZoneOffset before,
            ZoneOffset after) {
        return ZoneOffsetTransitionRule.of(
                month,
                day,
                weekday,
                at,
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
    void theLastWeekOfAMonthIsSaidAsTheFifthAndTheFourthAsItself() {
        // March has a Sunday from the 25th on that is its last, and February may have one more.
        assertEquals(
                "<+00>0<+01>-1,M3.5.0/2,M10.1.0/2",
                footer(rules(STANDARD, spring(25, DayOfWeek.SUNDAY), autumn())));
        ZoneOffsetTransitionRule february =
                rule(Month.FEBRUARY, 22, DayOfWeek.SUNDAY, false, STANDARD, SUMMER);
        assertEquals(
                "<+00>0<+01>-1,M2.4.0/2,M10.1.0/2",
                footer(rules(STANDARD, february, autumn())));
    }

    @Test
    void aTimeIsSaidAsFarAsAFooterCountsHours() {
        ZoneOffsetTransitionRule latest =
                rule(
                        Month.MARCH,
                        7,
                        DayOfWeek.SUNDAY,
                        LocalTime.of(23, 0),
                        false,
                        STANDARD,
                        SUMMER);
        assertEquals(
                "<+00>0<+01>-1,M3.1.1/167,M10.1.0/2",
                footer(rules(STANDARD, latest, autumn())));
    }

    @Test
    void anOffsetOfTwoDigitsIsSaidInTwo() {
        ZoneOffset standard = ZoneOffset.ofHours(10);
        ZoneOffset summer = ZoneOffset.ofHours(11);
        assertEquals(
                "<+10>-10<+11>-11,M3.5.0/2,M10.1.0/2",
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

    /** Every byte of a file: each offset once, which one is summer's, and how each is named. */
    @Test
    void aFileIsWrittenAsTheFormatLaysItOut() {
        StringBuilder written = new StringBuilder();
        for (byte one : ZoneFile.of(rules(STANDARD, spring(-1, DayOfWeek.SUNDAY), autumn()))) {
            written.append(String.format("%02x", one));
        }
        String version = "545a696633" + "00".repeat(15);
        String none = "00000000".repeat(3);
        assertEquals(
                // A block for a reader of the first version: no change, and UTC.
                version + none + "00000000" + "00000001" + "00000004"
                        + "00000000" + "0000" + "55544300"
                        // Three changes, two offsets and the eight bytes of their names.
                        + version + none + "00000003" + "00000002" + "00000008"
                        // 2000-12-01T01:00Z, 2001-03-25T02:00Z and 2001-10-07T01:00Z.
                        + "000000003a26f810" + "000000003abd5120" + "000000003bbfa910"
                        + "010001"
                        + "00000e10" + "0100" + "00000000" + "0004"
                        + "2b303100" + "2b303000"
                        + "0a3c2b30303e303c2b30313e2d312c4d332e352e302f322c4d31302e312e302f320a",
                written.toString());
    }

    @Test
    void theChangesOfAYearAreWrittenInTheirOrderWhicheverTheRulesAreIn() {
        ZoneOffsetTransitionRule spring = spring(-1, DayOfWeek.SUNDAY);
        assertArrayEquals(
                ZoneFile.of(rules(STANDARD, spring, autumn())),
                ZoneFile.of(rules(STANDARD, autumn(), spring)));
    }

    @Test
    void aLastChangeTheRulesMakeAsWellIsWrittenOnce() {
        // The first Sunday of October 2000 was its first day.
        ZoneOffsetTransition last =
                ZoneOffsetTransition.of(LocalDateTime.of(2000, 10, 1, 2, 0), SUMMER, STANDARD);
        assertEquals(last, autumn().createTransition(2000));
        ZoneRules rules =
                ZoneRules.of(
                        STANDARD,
                        SUMMER,
                        Collections.emptyList(),
                        Collections.singletonList(last),
                        Arrays.asList(spring(-1, DayOfWeek.SUNDAY), autumn()));
        // The count of the changes, in the second block: that one and the two of 2001.
        assertEquals(3, ByteBuffer.wrap(ZoneFile.of(rules)).getInt(86));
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
