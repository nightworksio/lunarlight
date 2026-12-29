package io.nightworks.lunarlight.secret;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertTimeoutPreemptively;

import io.nightworks.lunarlight.internal.Json;
import java.io.IOException;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Paths;
import java.time.Duration;
import java.util.List;
import java.util.Map;
import org.jspecify.annotations.Nullable;
import org.junit.jupiter.api.Test;

/**
 * What the vectors do not ask of the withholder: how long it takes, and the lines and excerpts the
 * crate's own tests hold.
 */
class WithholderTest {
    /** Read once, each takes about a second, and once for every piece of it, minutes. */
    private static final Duration LONGEST = Duration.ofSeconds(20);

    /** The pieces of {@code vectors/secret/repeated/}, which every language reads. */
    static List<String> pieces() throws IOException {
        byte[] written = Files.readAllBytes(Paths.get(System.getProperty("lunarlight.repeated")));
        Map<String, @Nullable Object> vector =
                Json.object(Json.read(new String(written, StandardCharsets.UTF_8)));
        List<String> pieces = Json.texts(Json.object(vector.get("input")).get("repeated"));
        assertFalse(pieces.isEmpty());
        return pieces;
    }

    @Test
    void aLongTextIsReadOnceWhateverItRepeats() throws IOException {
        for (String piece : pieces()) {
            for (String front : new String[] {"", "a".repeat(500_000)}) {
                String text = front + piece.repeat(500_000 / piece.length());
                assertTimeoutPreemptively(
                        LONGEST,
                        () -> {
                            Withholder.STANDARD.withheld(text);
                            Withholder.STANDARD.withheldText(text);
                            Withholder.STANDARD.withoutCredentials("https://a/" + text);
                            Withholder.STANDARD.pathWithoutCredentials(text);
                        },
                        piece);
            }
        }
    }

    @Test
    void aPassphraseUnderACredentialsNameInSmallLettersIsWithheldWhole() {
        Withholder withholder = Withholder.STANDARD;
        assertEquals(
                "password: " + Secret.REDACTED,
                withholder.withheld("password: correct horse battery staple"));
        assertEquals(
                "passphrase= " + Secret.REDACTED,
                withholder.withheld("passphrase=correct horse battery"));
        assertEquals("tokens: " + Secret.REDACTED, withholder.withheld("tokens: two words"));
        List<String> sentences =
                List.of(
                        "Password: the account is locked until tomorrow",
                        "Secret: the vault answered nothing",
                        "session: the cookie had expired",
                        "passwordless: the link was sent");
        for (String line : sentences) {
            assertEquals(line, withholder.withheld(line), "a sentence lost its words");
        }
    }
}
