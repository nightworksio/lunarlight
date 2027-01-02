package io.nightworks.lunarlight.internal;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertThrows;

import io.nightworks.lunarlight.LunarlightException;
import java.time.Duration;
import java.time.Instant;
import java.util.Collections;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.function.Executable;

/** A part of a millisecond is cut one way, and an instant out of range is never another one. */
class MomentsTest {
    private static final Instant FIRST = Instant.ofEpochMilli(Moments.FIRST);
    private static final Instant LAST = Instant.ofEpochMilli(Moments.LAST);

    private static void refused(Executable asks) {
        assertEquals(
                LunarlightException.REQUEST,
                assertThrows(LunarlightException.class, asks).kind());
    }

    @Test
    void whatIsAskedAtIsCutTowardThePast() {
        assertEquals(1500, Moments.asked(Instant.ofEpochMilli(1500)));
        assertEquals(1500, Moments.asked(Instant.ofEpochSecond(1, 500_999_999)));
        assertEquals(-1, Moments.asked(Instant.ofEpochSecond(0, -1)));
        assertEquals(Moments.FIRST, Moments.asked(FIRST));
        assertEquals(Moments.LAST, Moments.asked(LAST.plusNanos(999_999)));
    }

    @Test
    void whatIsAskedAtAnInstantTheEngineDoesNotHoldIsRefused() {
        refused(() -> Moments.asked(FIRST.minusNanos(1)));
        refused(() -> Moments.asked(LAST.plusMillis(1)));
        refused(() -> Moments.asked(Instant.MIN));
        refused(() -> Moments.written(Instant.MAX));
    }

    @Test
    void whatIsKeptUntilIsCutToTheNextMillisecond() {
        assertEquals(1500, Moments.kept(Instant.ofEpochMilli(1500)));
        assertEquals(1501, Moments.kept(Instant.ofEpochSecond(1, 500_000_001)));
        assertEquals(0, Moments.kept(Instant.ofEpochSecond(0, -1)));
        assertEquals(Moments.FIRST, Moments.kept(Instant.MIN));
        assertEquals(Moments.FIRST, Moments.kept(FIRST.minusNanos(1)));
        assertEquals(Moments.LAST, Moments.kept(LAST.plusNanos(1)));
        assertEquals(Moments.LAST, Moments.kept(Instant.MAX));
    }

    @Test
    void anInstantIsReadAsItIsWritten() {
        assertEquals(
                "{\"milliseconds\":-1}",
                Json.write(Moments.written(Instant.ofEpochMilli(-1))));
        assertEquals(
                Instant.ofEpochMilli(-1),
                Moments.read(Collections.singletonMap("milliseconds", -1L)));
        for (String other : new String[] {"-1", "{}", "{\"milliseconds\":1.5}"}) {
            assertEquals(
                    LunarlightException.FAULT,
                    assertThrows(LunarlightException.class, () -> Moments.read(Json.read(other)))
                            .kind());
        }
    }

    @Test
    void aLengthIsCutUpToAWholeSecond() {
        assertEquals(0, Moments.held(Duration.ZERO));
        assertEquals(60, Moments.held(Duration.ofMinutes(1)));
        assertEquals(2, Moments.held(Duration.ofSeconds(1, 1)));
        assertEquals(Long.MAX_VALUE, Moments.held(Duration.ofSeconds(Long.MAX_VALUE, 1)));
        refused(() -> Moments.held(Duration.ofNanos(-1)));
    }
}
