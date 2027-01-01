package io.nightworks.lunarlight.secret;

import static org.junit.jupiter.api.Assertions.assertArrayEquals;
import static org.junit.jupiter.api.Assertions.assertEquals;

import java.nio.charset.StandardCharsets;
import org.junit.jupiter.api.Test;

/** A copy of a value that is lent for a call is wiped once the call has it no more. */
class WipedTest {
    @Test
    void whatASecretLendsIsWipedOnceItIsUsed() {
        byte[][] handed = new byte[1][];
        String used =
                Secret.of("hunter2")
                        .lent(
                                value -> {
                                    handed[0] = value;
                                    return new String(value, StandardCharsets.UTF_8);
                                });
        assertEquals("hunter2", used);
        assertArrayEquals(new byte[7], handed[0]);
    }
}
