package io.nightworks.lunarlight.internal;

import static org.junit.jupiter.api.Assertions.assertDoesNotThrow;
import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertThrows;
import static org.junit.jupiter.api.Assertions.assertTrue;

import io.nightworks.lunarlight.LunarlightException;
import org.junit.jupiter.api.Test;

/** Which runtimes the engine starts on. */
class PlatformTest {
    @Test
    void theLevelIsAndroidsOwnAndNoneIsLowElsewhere() {
        assertEquals(31, Platform.level(Platform.ANDROID));
        assertEquals(Integer.MAX_VALUE, Platform.level("android.os.Nowhere"));
    }

    @Test
    void anOlderAndroidIsRefusedAndTheOldestTakenIsNot() {
        LunarlightException refused =
                assertThrows(LunarlightException.class, () -> Platform.held(28));
        assertEquals(LunarlightException.FAULT, refused.kind());
        assertTrue(refused.getMessage().contains("API 29"), refused.getMessage());
        assertDoesNotThrow(() -> Platform.held(29));
        assertDoesNotThrow(() -> Platform.held(Integer.MAX_VALUE));
    }

    @Test
    void anEngineOnAnOlderAndroidIsNeverStarted() {
        boolean[] started = new boolean[1];
        Engine engine =
                new Engine(
                        () -> {
                            started[0] = true;
                            throw new IllegalStateException("started");
                        },
                        () -> 28);
        for (int call = 0; call < 2; call++) {
            LunarlightException refused =
                    assertThrows(LunarlightException.class, () -> engine.run(frame -> true));
            assertTrue(refused.getMessage().contains("API 29"), refused.getMessage());
        }
        assertEquals(false, started[0]);
    }
}
