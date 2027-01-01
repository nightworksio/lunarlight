package io.nightworks.lunarlight.secret;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertThrows;

import java.security.NoSuchAlgorithmException;
import org.junit.jupiter.api.Test;

/** A runtime without the hash secrets are compared by compares none, and says so. */
class DigestTest {
    @Test
    void aHashThereIsNoneOfIsSaid() {
        assertEquals(32, Secret.digest("SHA-256").getDigestLength());
        IllegalStateException missing =
                assertThrows(IllegalStateException.class, () -> Secret.digest("SHA-0"));
        assertEquals(NoSuchAlgorithmException.class, missing.getCause().getClass());
    }
}
