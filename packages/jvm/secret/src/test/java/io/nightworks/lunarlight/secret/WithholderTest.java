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

    @Test
    void aWordThatRunsPastWhatIsReadIsWithheldWhereTheExcerptReachesIt() {
        // A JWT is known by the `.` after its claims, which is past what is read.
        String token = "eyJhbGciOiJIUzI1NiJ9.eyJ" + "x".repeat(1100) + ".c2lnbmF0dXJl";
        Withholder withholder = Withholder.STANDARD;
        assertEquals("refused " + Secret.REDACTED, withholder.excerpt("refused " + token, 256));
        assertEquals("refus", withholder.excerpt("refused " + token, 5));
        assertEquals(Secret.REDACTED, withholder.excerpt("z".repeat(2000), 300));
        assertEquals(
                "(set, not shown)",
                Withholder.showing("(set, not shown)").excerpt("z".repeat(2000), 300));
    }

    @Test
    void aTextWhoseReadEndsInWhiteSpaceOrThatEndsThereKeepsItsLastWord() {
        for (String space : List.of(" ", "\u3000")) {
            String read = "refused https://ana:" + "x".repeat(986) + "@host.example and" + space;
            assertEquals(1024, read.codePointCount(0, read.length()));
            // A line with a credential in it is written again without the space at its end.
            assertEquals(
                    "refused https://" + Secret.REDACTED + "@host.example and",
                    Withholder.STANDARD.excerpt(read + "tail", 256));
        }
        String ended = "refused https://ana:" + "x".repeat(900) + "@host.example tail";
        assertEquals(
                "refused https://" + Secret.REDACTED + "@host.example tail",
                Withholder.STANDARD.excerpt(ended, 256));
    }

    @Test
    void aJwtBehindAGluedNameOrAJsonEscapeIsWithheldAndItsRunReadOnce() {
        String token = "eyJhbGciOiJIUzI1NiJ9.eyJzdWIiOiJ4In0.c2lnbmF0dXJl";
        Withholder withholder = Withholder.STANDARD;
        String marker = Secret.REDACTED;
        assertEquals("cookie session-" + marker, withholder.withheld("cookie session-" + token));
        assertEquals("my_app-session_" + marker, withholder.withheld("my_app-session_" + token));
        assertEquals(
                "{\\u0022jwt\\u0022:\\u0022" + marker + "\\u0022}",
                withholder.withheld("{\\u0022jwt\\u0022:\\u0022" + token + "\\u0022}"));
        for (String kept : List.of("a_b-c_d-" + token, "\\u002" + token, "x1234" + token)) {
            assertEquals(kept, withholder.withheld(kept), "a token glued to a word was taken");
        }
        for (String run :
                List.of("-eyJ_eyJ".repeat(100_000), "a-eyJhbGciOiIifQ".repeat(50_000) + ".eyJ")) {
            assertTimeoutPreemptively(
                    LONGEST, () -> assertEquals(run, withholder.withheld(run)), "a glued run");
        }
    }

    @Test
    void aStrictReadingWithholdsWhatOnlyMayBeACredential() {
        Withholder plain = Withholder.STANDARD;
        Withholder strict = plain.strict();
        assertEquals(
                List.of(false, true, true),
                List.of(plain.isStrict(), strict.isStrict(), strict.strict().isStrict()));
        assertEquals("/rsskey/x", plain.pathWithoutCredentials("/rsskey/x"));
        assertEquals("/rsskey/" + Secret.REDACTED, strict.pathWithoutCredentials("/rsskey/x"));
    }

    @Test
    void aRunIsAKeyFromTwentyOnWhereItHasLettersAndDigits() {
        Withholder strict = Withholder.STANDARD.strict();
        String digits = "9".repeat(10);
        assertEquals(Secret.REDACTED, strict.withheld(digits + "a".repeat(10)));
        // The first and the last of each kind are of it, so none of them parts the run.
        assertEquals(Secret.REDACTED, strict.withheld("09AZaz".repeat(3) + "09"));
        for (String kept : List.of(digits + "a".repeat(9), digits + digits, "a".repeat(20))) {
            assertEquals(kept, strict.withheld(kept));
        }
    }

    @Test
    void aStrictReadingLeavesItsOwnMarkerWhereverItStands() {
        String marker = "<" + "a1".repeat(12) + ">";
        Withholder strict = Withholder.showing(marker).strict();
        for (String line : List.of(marker, marker + " " + marker, "at " + marker + " done")) {
            assertEquals(line, strict.withheld(line));
        }
        assertEquals("at " + marker, strict.withheld("at " + "b2".repeat(12)));
    }

    @Test
    void whatOpensATextIsReadAsWhatFollowsIs() {
        Withholder withholder = Withholder.STANDARD;
        String marker = Secret.REDACTED;
        assertEquals("?" + marker, withholder.withoutQuery("?a=b"));
        assertEquals("://a#" + marker, withholder.withoutCredentials("://a#k=v"));
        assertEquals(
                "://a/tokens/" + marker, withholder.withoutCredentials("://a/tokens/given"));
        // No address is before the `#`, so what follows it is no fragment.
        assertEquals("a#://b=c", withholder.withoutCredentials("a#://b=c"));
        // Two spaces before a word make no second one.
        assertEquals("Token: " + marker, withholder.withheld("Token:  x"));
        // A return is taken from the end of a line and not of the text.
        assertEquals("a\nb\r", withholder.withheldText("a\r\nb\r"));
    }

    @Test
    void whatTheRulesWithholdAStrictReadingWithholdsToo() {
        List<String> parts =
                List.of(
                        "monkey", "deploy-token", "token", "x", "commit", "", "auth",
                        "4f3c2b1a4f3c2b1a4f3c", "0123456789".repeat(4));
        Withholder strict = Withholder.STANDARD.strict();
        int size = parts.size();
        for (int at = 0; at < size * size * size * size; at++) {
            StringBuilder path = new StringBuilder();
            for (int rest = at, count = 0; count < 4; rest /= size, count++) {
                path.append('/').append(parts.get(rest % size));
            }
            String whole = path.toString();
            String[] shown = Withholder.STANDARD.pathWithoutCredentials(whole).split("/", -1);
            String[] more = strict.pathWithoutCredentials(whole).split("/", -1);
            assertEquals(shown.length, more.length, whole);
            for (int place = 0; place < more.length; place++) {
                if (!more[place].equals(Secret.REDACTED)) {
                    assertEquals(shown[place], more[place], whole);
                }
            }
        }
    }

    @Test
    void aFrontOfAProjectsOwnMarkerIsAValue() {
        Withholder hidden = Withholder.showing("hidden");
        assertEquals("password: hidden", hidden.withheld("password: hid"));
        assertEquals("refused: api_key=hidden", hidden.withheld("refused: api_key=h"));
        assertEquals("password: hidden", hidden.withheld("password: hidden"));
    }
}
