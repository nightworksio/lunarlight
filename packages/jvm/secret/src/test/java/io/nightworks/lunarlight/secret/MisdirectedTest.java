package io.nightworks.lunarlight.secret;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertNotNull;
import static org.junit.jupiter.api.Assertions.assertNull;

import io.nightworks.lunarlight.LunarlightException;
import java.util.Collections;
import java.util.HashMap;
import java.util.Map;
import org.jspecify.annotations.Nullable;
import org.junit.jupiter.api.Test;

/** What a request held back says, which the vectors do not ask. */
class MisdirectedTest {
    private static void says(String said, Misdirected.Kind kind, @Nullable String host) {
        assertEquals(said, new Misdirected(kind, null, host).toString());
        assertEquals(
                said + ", in the secret API_KEY", new Misdirected(kind, "API_KEY", host).toString());
    }

    @Test
    void aRefusalOfAConnectionSaysWhichSecretAndWhichHost() {
        Map<String, Object> detail = new HashMap<>();
        detail.put("reason", "plain");
        detail.put("secret", "API_KEY");
        detail.put("host", "api.example");
        Misdirected refused =
                Misdirected.of(new LunarlightException("misdirected", "not sent", detail));
        assertNotNull(refused);
        assertEquals(Misdirected.Kind.PLAIN, refused.kind());
        assertEquals("API_KEY", refused.secret());
        assertEquals("api.example", refused.host());
        assertNull(Misdirected.of(new LunarlightException("pattern", "not read", detail)));
        assertNull(Misdirected.of(new LunarlightException("misdirected", "not sent")));
        Misdirected bare =
                Misdirected.of(
                        new LunarlightException(
                                "misdirected",
                                "not sent",
                                Collections.singletonMap("reason", "hostless")));
        assertNotNull(bare);
        assertNull(bare.secret());
        assertNull(bare.host());
    }

    @Test
    void eachKindIsSaidInTheWordsOfTheCratesCatalog() {
        says(
                "a secret bound to hosts goes to no URL without a host that is a name or an address"
                        + " every reader finds",
                Misdirected.Kind.HOSTLESS,
                null);
        says(
                "a secret bound to hosts goes to no other, and evil.example is not one of them",
                Misdirected.Kind.UNLISTED,
                "evil.example");
        says(
                "a secret bound to hosts goes over https alone, and the request to api.example is"
                        + " plain http",
                Misdirected.Kind.PLAIN,
                "api.example");
    }
}
