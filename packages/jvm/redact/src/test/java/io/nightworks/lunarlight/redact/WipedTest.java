package io.nightworks.lunarlight.redact;

import static org.junit.jupiter.api.Assertions.assertArrayEquals;
import static org.junit.jupiter.api.Assertions.assertEquals;

import io.nightworks.lunarlight.secret.Secret;
import java.nio.charset.StandardCharsets;
import java.util.Collections;
import java.util.List;
import org.junit.jupiter.api.Test;

/** What the engine hands back in the open is a secret, and its bytes are wiped. */
class WipedTest {
    @Test
    void whatIsMadeASecretIsWiped() {
        byte[] value = "hunter2".getBytes(StandardCharsets.UTF_8);
        List<Secret> held = Redactor.held(Collections.singletonList(value), Secret::of);
        assertEquals(Collections.singletonList(Secret.of("hunter2")), held);
        assertArrayEquals(new byte[7], value);
    }
}
