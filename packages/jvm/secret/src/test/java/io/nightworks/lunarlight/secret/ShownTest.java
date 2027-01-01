package io.nightworks.lunarlight.secret;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertThrows;

import io.nightworks.lunarlight.LunarlightException;
import org.junit.jupiter.api.Test;

/** What no vector writes: a value at the edge of what is read as holding a credential. */
class ShownTest {
    private static final String MARKER = Secret.REDACTED;

    private static String shown(String name, String value) {
        return SecretHeader.of(name, SecretText.of(value)).toString();
    }

    @Test
    void aCookieOfNoValueHasNothingToWithhold() {
        assertEquals("Set-Cookie: a=; Path=/", shown("Set-Cookie", "a=; Path=/"));
        assertEquals("Set-Cookie: a=" + MARKER, shown("Set-Cookie", "a=b"));
    }

    @Test
    void aParameterOfALinkThatIsNoTextIsWithheld() {
        assertEquals("Link: <a>;title*=UTF-8''b%20c", shown("Link", "<a>;title*=UTF-8''b%20c"));
        for (String broken : new String[] {"%ff", "%4", "%zz"}) {
            assertEquals("Link: <a>;title*=" + MARKER, shown("Link", "<a>;title*=" + broken));
        }
    }

    @Test
    void aPathHasNoLoginThoughItsSlashIsEncoded() {
        assertEquals(
                "%2Fana@db.example/x",
                Withholder.STANDARD.pathWithoutCredentials("%2Fana@db.example/x"));
        assertEquals(
                MARKER + "@db.example/x",
                Withholder.STANDARD.pathWithoutCredentials("ana@db.example/x"));
    }

    @Test
    void anExcerptIsNoShorterThanNothingAndCountsCharacters() {
        LunarlightException refused =
                assertThrows(
                        LunarlightException.class, () -> Withholder.STANDARD.excerpt("a", -1));
        assertEquals(LunarlightException.REQUEST, refused.kind());
        assertEquals("", Withholder.STANDARD.excerpt("a", 0));
        // Two characters that are four of Java's.
        String faces = "\uD83D\uDE00\uD83D\uDE00";
        assertEquals(faces, Withholder.STANDARD.excerpt(faces, 2));
        assertEquals("\uD83D\uDE00", Withholder.STANDARD.excerpt(faces, 1));
    }
}
