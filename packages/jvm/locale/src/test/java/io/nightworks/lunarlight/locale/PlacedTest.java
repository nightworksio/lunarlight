package io.nightworks.lunarlight.locale;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertSame;
import static org.junit.jupiter.api.Assertions.assertThrows;

import io.nightworks.lunarlight.LunarlightException;
import java.util.Collections;
import java.util.List;
import org.junit.jupiter.api.Test;

/** The engine names a language by its place, and a place there is none at is no answer. */
class PlacedTest {
    @Test
    void aPlaceThereIsNoneAtIsAFault() {
        Tag dutch = Tag.parse("nl");
        List<Tag> one = Collections.singletonList(dutch);
        assertSame(dutch, Tag.placed(one, 0L));
        for (long none : new long[] {-1, 1}) {
            assertEquals(
                    LunarlightException.FAULT,
                    assertThrows(LunarlightException.class, () -> Tag.placed(one, none)).kind());
        }
    }
}
