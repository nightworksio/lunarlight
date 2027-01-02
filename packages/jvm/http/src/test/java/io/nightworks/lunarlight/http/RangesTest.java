package io.nightworks.lunarlight.http;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertThrows;

import io.nightworks.lunarlight.LunarlightException;
import org.junit.jupiter.api.Test;

/** A position the engine answers is a whole number of 64 bits, or it is no answer. */
class RangesTest {
    @Test
    void aPositionIsANumberOf64Bits() {
        assertEquals(7L, Ranges.position("7"));
        assertEquals(-1L, Ranges.position("18446744073709551615"));
        for (Object none : new Object[] {"", "-1", "1.5", "18446744073709551616", 7L}) {
            assertEquals(
                    LunarlightException.FAULT,
                    assertThrows(LunarlightException.class, () -> Ranges.position(none)).kind());
        }
    }
}
