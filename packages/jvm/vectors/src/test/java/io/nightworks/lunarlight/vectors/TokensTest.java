package io.nightworks.lunarlight.vectors;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertNull;
import static org.junit.jupiter.api.Assertions.assertThrows;

import io.nightworks.lunarlight.LunarlightException;
import io.nightworks.lunarlight.internal.Json;
import io.nightworks.lunarlight.openid.IdToken;
import io.nightworks.lunarlight.openid.Jwks;
import io.nightworks.lunarlight.openid.Rules;
import io.nightworks.lunarlight.secret.Secret;
import io.nightworks.lunarlight.webhook.PushedToken;
import io.nightworks.lunarlight.webhook.Verified;
import java.io.IOException;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Paths;
import java.time.Clock;
import java.time.Instant;
import java.time.ZoneOffset;
import java.util.Collections;
import java.util.Map;
import org.jspecify.annotations.Nullable;
import org.junit.jupiter.api.Test;

/**
 * What no vector asks of a token: whom it is about, its claims, until when it is accepted, what
 * the screen names, what it is shown as, and what a closed one proves.
 */
class TokensTest {
    private static final String ISSUER = "https://token.actions.example";
    private static final Instant AT = Instant.parse("2027-01-15T08:00:00Z");

    /** The input of the vector of {@code check/} named {@code name}, its seams taken out. */
    private static Map<String, @Nullable Object> vector(String name) throws IOException {
        byte[] written =
                Files.readAllBytes(
                        Paths.get(
                                System.getProperty("lunarlight.vectors"),
                                "openid/check/" + name + ".json"));
        String text = new String(written, StandardCharsets.UTF_8).replace("<>", "");
        return Json.object(Json.object(Json.read(text)).get("input"));
    }

    private static IdToken checked(String name) throws IOException {
        Map<String, @Nullable Object> given = vector(name);
        return Tokens.checked(given, Tokens.clock(given.get("now")));
    }

    @Test
    void aTokenSaysWhatItIsAndUntilWhenItIsAccepted() throws IOException {
        try (IdToken token = checked("accepted")) {
            assertEquals(ISSUER, token.issuer());
            assertEquals("repo:org/plugin:ref:refs/heads/main", token.subject());
            assertEquals(
                    "openid:68a985c3cb3ca2a142ea3a724c797251ff27b6da2a383fce3fb8e57ec95b64c6",
                    token.id());
            assertEquals(Instant.parse("2027-01-15T08:06:00Z"), token.until());
            assertEquals("org/plugin", token.claim("repository"));
            assertEquals("42", token.claim("repository_id"));
            assertEquals("true", token.claim("ref_protected"));
            assertNull(token.claim("nonce"));
            assertEquals("IdToken(" + ISSUER + ")", token.toString());
        }
    }

    @Test
    void aTokenThatExpiresPastTheLastInstantIsAcceptedUntilThen() throws IOException {
        try (IdToken token = checked("expires-past-the-year-9999")) {
            assertEquals(9999, token.until().atOffset(ZoneOffset.UTC).getYear());
        }
    }

    @Test
    void aBearerTokenMayNameNoSubject() throws IOException {
        try (IdToken token = checked("jwt-without-a-subject-or-an-issue")) {
            assertNull(token.subject());
        }
    }

    @Test
    void theScreenNamesTheIssuerAndTheKey() throws IOException {
        Clock clock = Clock.fixed(AT, ZoneOffset.UTC);
        Rules rules =
                Rules.of(
                        Collections.singletonList(ISSUER),
                        Collections.singletonList("https://hooks.example"));
        IdToken.Screened named =
                IdToken.screen(Secret.of(Json.text(vector("accepted").get("token"))), rules, clock);
        assertEquals(ISSUER, named.issuer());
        assertEquals("rsa-one", named.keyId());
        Object bare = vector("accepted-without-a-key-id").get("token");
        assertNull(IdToken.screen(Secret.of(Json.text(bare)), rules, clock).keyId());
    }

    @Test
    void keysThatAreNoJsonAreRefusedWhereTheyAreRead() {
        assertEquals(
                LunarlightException.REQUEST,
                assertThrows(LunarlightException.class, () -> Jwks.read("{")).kind());
        assertEquals("{\"keys\":[]}", Jwks.read("{\"keys\":[]}").text());
    }

    @Test
    void aClosedTokenIsRefused() throws IOException {
        IdToken token = checked("accepted");
        token.close();
        assertThrows(LunarlightException.class, () -> token.claim("sub"));
    }

    @Test
    void keysThatAreNoSetAreRefusedWhereTheyAreRead() {
        assertEquals(
                "unusable_key",
                assertThrows(LunarlightException.class, () -> PushedToken.check(Jwks.read("[]")))
                        .kind());
        PushedToken.check(Jwks.read("{\"keys\":[]}"));
    }

    @Test
    void aClosedTokenProvesNothing() throws IOException {
        IdToken token = checked("accepted");
        try (Verified proved = Verified.of(token)) {
            assertEquals(token.id(), proved.id());
            assertEquals(token.until(), proved.until());
            assertEquals("openid", proved.scheme());
        }
        token.close();
        assertThrows(LunarlightException.class, () -> Verified.of(token));
    }
}
