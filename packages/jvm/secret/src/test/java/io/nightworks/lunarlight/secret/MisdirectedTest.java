package io.nightworks.lunarlight.secret;

import static org.junit.jupiter.api.Assertions.assertEquals;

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
