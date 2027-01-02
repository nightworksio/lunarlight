package io.nightworks.lunarlight.egress;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertSame;
import static org.junit.jupiter.api.Assertions.assertThrows;
import static org.junit.jupiter.api.Assertions.assertTrue;

import io.nightworks.lunarlight.LunarlightException;
import java.io.IOException;
import java.util.Collections;
import java.util.List;
import org.junit.jupiter.api.Test;

/** What a caller is told where a name is not looked up, by its resolver or by the engine. */
class BrokenTest {
    private static final List<String> FOUND = Collections.singletonList("192.88.99.10");

    /** Ends the engine, as an operation the process has no room for does. */
    private static List<String> breaksOff() {
        assertThrows(
                LunarlightException.class,
                () ->
                        PackageEngine.ENGINE.run(
                                frame -> {
                                    throw new OutOfMemoryError("no room");
                                }));
        return FOUND;
    }

    @Test
    void whatAResolverFailedOfIsTheCauseOfTheRefusal() {
        IOException down = new IOException("no answer");
        try (Egress egress = new Egress(Policy.STANDARD)) {
            LunarlightException refused =
                    assertThrows(
                            LunarlightException.class,
                            () ->
                                    egress.dialing(
                                            Dial.of("api.out-there", 443).tls(),
                                            host -> {
                                                throw down;
                                            }));
            assertEquals("unresolved", refused.kind());
            assertSame(down, refused.getCause());
        }
    }

    @Test
    void anAnswerToAnEngineThatBrokeOffIsAFaultAndTheNextIsTaken() {
        Dial dial = Dial.of("api.out-there", 443).tls();
        try (Egress egress = new Egress(Policy.STANDARD)) {
            LunarlightException lost =
                    assertThrows(
                            LunarlightException.class,
                            () -> egress.dialing(dial, host -> breaksOff()));
            assertEquals(LunarlightException.FAULT, lost.kind());
            assertTrue(lost.getMessage().contains("while its host answered"), lost.getMessage());
            assertEquals(FOUND, egress.dialing(dial, host -> FOUND).addresses());
        }
    }
}
