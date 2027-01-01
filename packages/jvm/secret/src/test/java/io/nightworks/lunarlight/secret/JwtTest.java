package io.nightworks.lunarlight.secret;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertNull;

import java.util.Arrays;
import java.util.List;
import org.jspecify.annotations.Nullable;
import org.junit.jupiter.api.Test;

/** Where a token in a text begins and ends, in the cases the crate's own tests ask. */
class JwtTest {
    private static final String SHORT = "eyJhbGciOiIifQ.eyJ4.c2ln";

    private static @Nullable String found(String text) {
        Jwt token = Jwt.in(text, 0);
        return token == null ? null : text.substring(token.start, token.end);
    }

    @Test
    void aSignedAndAnEncryptedTokenAreFoundWhole() {
        String header = "eyJhbGciOiJIUzI1NiJ9";
        String signed = header + ".eyJzdWIiOiJ4In0.c2ln";
        String unsecured = "eyJhbGciOiJub25lIn0.eyJ4IjoxfQ.";
        String direct = "eyJhbGciOiJkaXIiLCJlbmMiOiJBMjU2R0NNIn0..aXY.Y3Q.dGFn";
        String wrapped = header + ".a2V5.aXY.Y3Q.dGFn";
        assertEquals(signed, found("the token " + signed + ". Next"));
        assertEquals(unsecured, found(unsecured));
        assertEquals(direct, found("(" + direct + ")"));
        assertEquals(wrapped, found("\"" + wrapped + "\""));
        // Its header is of fourteen characters, the fewest one has.
        assertEquals(SHORT, found(SHORT));
    }

    @Test
    void aTokenBeginsAfterAnEscapeOrANameThatIsGluedToIt() {
        List<String> before =
                Arrays.asList(
                        "\\n", "\\r", "\\t", "a\\n", "%22", "t=%3D", "%2a", "%2f", "%2A", "%2F",
                        "%a2", "%F0", "\\u0022", "\\u00af", "\\uAF09", "session-", "tok_", "_",
                        "my_app-session_", "a b-");
        for (String each : before) {
            assertEquals(SHORT, found(each + SHORT), each);
        }
    }

    @Test
    void whatOnlyResemblesATokenIsNone() {
        List<String> kept =
                Arrays.asList(
                        "eyJhbGciOiIif.eyJ4.c2ln",
                        "eyJhbGciOiIifQ.c2ln.c2ln",
                        "eyJhbGciOiIifQ..aXY.Y3Q",
                        "eyJhbGciOiIifQ.a2V5..Y3Q.dGFn",
                        "eyJhbGciOiIifQ.key.iv.ct.",
                        "a" + SHORT,
                        "n" + SHORT,
                        "an" + SHORT,
                        "\\x" + SHORT,
                        "%0" + SHORT,
                        "%0z" + SHORT,
                        "%z0" + SHORT,
                        "a22" + SHORT,
                        "\\u002" + SHORT,
                        "\\v0022" + SHORT,
                        "u0022" + SHORT,
                        "\\ug022" + SHORT,
                        "\\u0g22" + SHORT,
                        "\\u00g2" + SHORT,
                        "\\u002g" + SHORT,
                        "x1234" + SHORT,
                        "a_b-c_d-" + SHORT,
                        "_b-c_d-" + SHORT,
                        "a-eyJhbGciOiIifQ-b");
        for (String text : kept) {
            assertNull(found(text), text);
        }
    }
}
