package io.nightworks.lunarlight.secret;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertNotEquals;
import static org.junit.jupiter.api.Assertions.assertTimeoutPreemptively;

import java.io.IOException;
import java.time.Duration;
import java.util.Arrays;
import java.util.List;
import org.junit.jupiter.api.Test;

/** What the vectors do not ask of a header: its markers, how it compares and how long it takes. */
class SecretHeaderTest {
    /** Read once, each takes far less, and once for every piece of it, minutes. */
    private static final Duration LONGEST = Duration.ofSeconds(20);

    private static String shown(String name, String value) {
        return SecretHeader.of(name, SecretText.of(value)).toString();
    }

    @Test
    void aMarkerStaysAndWhatOnlyLooksLikeOneGoes() {
        SecretText bearer = SecretText.of("Bearer ").and(Secret.named("API_TOKEN", "hunter2"));
        assertEquals(
                "Authorization: Bearer [REDACTED:API_TOKEN]",
                SecretHeader.of("Authorization", bearer).toString());
        String longest = "A".repeat(HeaderValues.LONGEST_MARKER_NAME);
        for (String kept :
                Arrays.asList("[REDACTED]", "[REDACTED:A]", "[REDACTED:" + longest + "]")) {
            assertEquals("x-api-key: " + kept, shown("x-api-key", kept));
        }
        for (String taken :
                Arrays.asList(
                        "[REDACTED:]", "[REDACTED:a b]", "[REDACTED:a]b]", "[REDACTED:a",
                        "[REDACTED]a", "[REDACTED:" + longest + "A]")) {
            assertEquals("x-api-key: [REDACTED]", shown("x-api-key", taken));
        }
    }

    @Test
    void aHeaderIsTheSameByItsNameAndItsValue() {
        SecretHeader one = SecretHeader.of("Cookie", SecretText.of("a=b"));
        SecretHeader same = SecretHeader.of("Cookie", SecretText.of("a=b"));
        assertEquals(one, same);
        assertEquals(one.hashCode(), same.hashCode());
        assertNotEquals(one, SecretHeader.of("Cookie", SecretText.of("a=c")));
        SecretHeader link = SecretHeader.of("Link", SecretText.of("a=b"));
        assertNotEquals(one, link);
        assertNotEquals(one.hashCode(), link.hashCode());
        assertEquals("Cookie", one.name());
        assertEquals("a=b", one.value().expose());
    }

    /** As the crate shows it: a sign that stands first may have a credential in front as any. */
    @Test
    void whatNamesACredentialKeepsTheSignInFrontOfIt() {
        for (String name : Arrays.asList(":token", "=auth", "given:token", "hunter2-token")) {
            String kept = name.substring(name.length() - (name.endsWith("token") ? 6 : 5));
            assertEquals(
                    "Sec-WebSocket-Protocol: " + Secret.REDACTED + kept,
                    shown("Sec-WebSocket-Protocol", name));
        }
        assertEquals(
                "Sec-WebSocket-Protocol: token-" + Secret.REDACTED,
                shown("Sec-WebSocket-Protocol", "token-"));
    }

    @Test
    void aLongHeaderIsReadOnceWhateverItRepeats() throws IOException {
        List<String[]> headers =
                Arrays.asList(
                        new String[] {"Cookie", ""},
                        new String[] {"Link", ""},
                        new String[] {"Link", "<"},
                        new String[] {"Link", "<a>;b="},
                        new String[] {"Link", "<a>;b=\""},
                        new String[] {"Location", ""},
                        new String[] {"Refresh", "0;url="},
                        new String[] {"Sec-WebSocket-Protocol", ""},
                        new String[] {"X-Other", ""});
        for (String piece : WithholderTest.pieces()) {
            String text = piece.repeat(200_000 / piece.length());
            for (String[] header : headers) {
                assertTimeoutPreemptively(
                        LONGEST, () -> shown(header[0], header[1] + text), header[0] + " " + piece);
            }
            assertTimeoutPreemptively(LONGEST, () -> SecretHeader.withholds(text), piece);
        }
    }
}
