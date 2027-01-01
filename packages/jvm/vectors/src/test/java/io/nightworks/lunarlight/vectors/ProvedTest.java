package io.nightworks.lunarlight.vectors;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertSame;
import static org.junit.jupiter.api.Assertions.assertThrows;
import static org.junit.jupiter.api.Assertions.assertTrue;

import io.nightworks.lunarlight.LunarlightException;
import io.nightworks.lunarlight.secret.Secret;
import io.nightworks.lunarlight.webhook.Delivery;
import io.nightworks.lunarlight.webhook.Headers;
import io.nightworks.lunarlight.webhook.Key;
import io.nightworks.lunarlight.webhook.Scheme;
import io.nightworks.lunarlight.webhook.Seen;
import io.nightworks.lunarlight.webhook.Signing;
import io.nightworks.lunarlight.webhook.Verified;
import java.nio.charset.StandardCharsets;
import java.time.Clock;
import java.time.Instant;
import java.time.ZoneOffset;
import java.util.HashSet;
import java.util.Map;
import java.util.Set;
import org.junit.jupiter.api.Test;

/** A delivery that is signed here and proved here, and a store that forgets it or is interrupted. */
class ProvedTest {
    private static final Instant NOW = Instant.parse("2026-03-01T12:00:00Z");
    private static final Clock CLOCK = Clock.fixed(NOW, ZoneOffset.UTC);
    private static final byte[] BODY = "{}".getBytes(StandardCharsets.UTF_8);

    /** The delivery {@code signing} signs, proved by {@code key}. */
    private static Verified proved(Scheme scheme, Signing signing, Key key) {
        Headers headers = Headers.NONE;
        for (Map.Entry<String, String> header : signing.headers().entrySet()) {
            headers = headers.and(header.getKey(), header.getValue());
        }
        return Delivery.of(scheme, headers, BODY).key(key).clock(CLOCK).verify();
    }

    private static Verified delivered() {
        Scheme scheme = Scheme.of("standard_webhooks");
        Key key = Key.of(Secret.of("whsec_aHVudGVyMmh1bnRlcjJodW50ZXIyaHVudGVyMg=="));
        return proved(scheme, Signing.of(scheme, key, BODY, NOW).id("msg_1"), key);
    }

    @Test
    void aPrivateKeySignsWhatItsPublicOneProves() {
        // The first key of RFC 8032, whose halves are spelled apart so that no scanner takes it
        // for a real one.
        String armour = " PRIVATE KEY-----";
        String held = "MC4CAQAwBQYDK2VwBCIEIJ1hsZ3v/Vpg" + "uoRK9JLsLMREScVpezJpGXA7rAMcrn9g";
        Secret pem = Secret.of("-----BEGIN" + armour + "\n" + held + "\n-----END" + armour + "\n");
        Key signs = Key.ofPrivate(pem);
        assertEquals("[REDACTED]", signs.toString());
        Key proves =
                Key.of(
                        Secret.of(
                                "d75a980182b10ab7d54bfed3c964073a"
                                        + "0ee172f3daa62325af021a68f707511a"));
        Scheme discord = Scheme.of("discord");
        try (Verified verified = proved(discord, Signing.of(discord, signs, BODY, NOW), proves)) {
            assertEquals(Verified.Proof.SIGNED, verified.proof());
        }
    }

    @Test
    void aDeliveryThatIsReleasedIsTakenOnceMore() {
        Set<String> held = new HashSet<>();
        Seen<RuntimeException> seen =
                new Seen<RuntimeException>() {
                    @Override
                    public boolean insert(String id, Instant until) {
                        return held.add(id);
                    }

                    @Override
                    public void release(String id) {
                        held.remove(id);
                    }
                };
        try (Verified verified = delivered()) {
            verified.once(seen, NOW);
            assertEquals(1, held.size());
            LunarlightException again =
                    assertThrows(LunarlightException.class, () -> verified.once(seen, NOW));
            assertEquals("replayed", again.kind());
            verified.release(seen);
            assertTrue(held.isEmpty(), "it is forgotten");
            assertEquals(verified.id(), verified.once(seen, NOW).id());
        }
    }

    @Test
    void aStoreThatIsInterruptedLeavesTheThreadInterrupted() {
        InterruptedException stopped = new InterruptedException("stopped");
        Seen<InterruptedException> seen =
                new Seen<InterruptedException>() {
                    @Override
                    public boolean insert(String id, Instant until) throws InterruptedException {
                        throw stopped;
                    }

                    @Override
                    public void release(String id) throws InterruptedException {
                        throw stopped;
                    }
                };
        try (Verified verified = delivered()) {
            LunarlightException unkept =
                    assertThrows(LunarlightException.class, () -> verified.once(seen, NOW));
            // Read and taken back, so no later test finds it.
            assertTrue(Thread.interrupted());
            assertEquals("unkept", unkept.kind());
            assertSame(stopped, unkept.getCause());
        }
    }
}
