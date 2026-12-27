package io.nightworks.lunarlight.egress;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertNull;
import static org.junit.jupiter.api.Assertions.assertThrows;

import io.nightworks.lunarlight.LunarlightException;
import io.nightworks.lunarlight.internal.Answer;
import io.nightworks.lunarlight.internal.Json;
import io.nightworks.lunarlight.secret.Lent;
import java.util.Collections;
import org.junit.jupiter.api.Test;

/** Addresses that went missing are a fault, and never a connection that is held to none. */
class PassedTest {
    private static Answer answer(String written) {
        return Answer.of(Json.read(written));
    }

    @Test
    void onlyAddressesThatAreNullAreNone() {
        assertNull(new Passed(answer("{\"host\":\"a\",\"addresses\":null}")).addresses());
        assertEquals(
                Collections.singletonList("192.0.2.1"),
                new Passed(answer("{\"host\":\"a\",\"addresses\":[\"192.0.2.1\"]}")).addresses());
        for (String broken :
                new String[] {
                    "{\"host\":\"a\"}",
                    "{\"host\":\"a\",\"addresses\":\"192.0.2.1\"}",
                    "{\"host\":\"a\",\"addresses\":[7]}",
                    "{\"addresses\":null}"
                }) {
            LunarlightException refused =
                    assertThrows(
                            LunarlightException.class, () -> new Passed(answer(broken)));
            assertEquals(LunarlightException.FAULT, refused.kind());
        }
    }

    @Test
    void aUrlNamesNoSecretItWasNotLent() {
        LunarlightException refused =
                assertThrows(
                        LunarlightException.class,
                        () ->
                                new Opened(
                                        answer("{\"url\":[{\"secret\":0}],\"addresses\":null}"),
                                        new Lent()));
        assertEquals(LunarlightException.FAULT, refused.kind());
    }
}
