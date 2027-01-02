package io.nightworks.lunarlight.secret;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertThrows;

import io.nightworks.lunarlight.LunarlightException;
import java.util.Collections;
import java.util.List;
import org.junit.jupiter.api.Test;

/** The engine names a secret it was lent by its place: one there is none at is no answer. */
class LentTest {
    private static List<Object> named(long place) {
        return Collections.singletonList(Collections.singletonMap("secret", place));
    }

    @Test
    void aPlaceThereIsNoneAtIsAFault() {
        Lent lent = new Lent();
        assertEquals(0, lent.place(Secret.of("hunter2")));
        assertEquals("hunter2", lent.text(named(0)).expose());
        LunarlightException fault =
                assertThrows(LunarlightException.class, () -> lent.text(named(1)));
        assertEquals(LunarlightException.FAULT, fault.kind());
    }
}
