package io.nightworks.lunarlight.schedule;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertThrows;
import static org.junit.jupiter.api.Assertions.assertTrue;

import io.nightworks.lunarlight.LunarlightException;
import io.nightworks.lunarlight.internal.Json;
import java.time.Instant;
import org.junit.jupiter.api.Test;

/** A stretch that cannot be read is a fault, and never one that does not hold. */
class StretchTest {
    private static final String START = "\"start\":{\"milliseconds\":1772402400000}";
    private static final String END = "\"end\":{\"milliseconds\":1772434800000}";

    private static Stretch stretch(String... members) {
        return new Stretch(Json.read("{" + String.join(",", members) + "}"));
    }

    @Test
    void oneIsReadWithBothItsEndsOrNone() {
        Stretch night = stretch("\"holds\":true", START, END);
        assertTrue(night.holds());
        assertEquals(Instant.parse("2026-03-01T22:00:00Z"), night.start());
        assertEquals(Instant.parse("2026-03-02T07:00:00Z"), night.end());
        assertFalse(stretch("\"holds\":false", "\"start\":null", "\"end\":null").holds());
    }

    @Test
    void oneThatIsBrokenAnywhereIsAFault() {
        String[][] broken = {
            {START, END},
            {"\"holds\":null", START, END},
            {"\"holds\":\"true\"", START, END},
            {"\"holds\":true", END},
            {"\"holds\":true", START},
            {"\"holds\":true", "\"start\":null", END},
            {"\"holds\":false", START, "\"end\":null"},
            {"\"holds\":true", "\"start\":null", "\"end\":null"},
            {"\"holds\":true", "\"start\":\"2026-03-01T22:00:00Z\"", END},
            {"\"holds\":true", "\"start\":1772402400000", END},
        };
        for (String[] members : broken) {
            LunarlightException refused =
                    assertThrows(LunarlightException.class, () -> stretch(members));
            assertEquals(LunarlightException.FAULT, refused.kind());
        }
    }
}
