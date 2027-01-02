package io.nightworks.lunarlight.vectors;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertSame;
import static org.junit.jupiter.api.Assertions.assertThrows;

import io.nightworks.lunarlight.LunarlightException;
import io.nightworks.lunarlight.cloudevents.Event;
import io.nightworks.lunarlight.redact.Learned;
import io.nightworks.lunarlight.redact.Redactor;
import io.nightworks.lunarlight.redact.Rules;
import io.nightworks.lunarlight.redact.Shape;
import io.nightworks.lunarlight.secret.Secret;
import io.nightworks.lunarlight.webhook.Delivery;
import io.nightworks.lunarlight.webhook.Headers;
import io.nightworks.lunarlight.webhook.Key;
import io.nightworks.lunarlight.webhook.Scheme;
import io.nightworks.lunarlight.webhook.Signing;
import java.time.Clock;
import java.time.Duration;
import java.time.Instant;
import java.time.ZoneId;
import java.time.ZoneOffset;
import java.util.Collections;
import org.junit.jupiter.api.Test;

/** What is chosen one call after another is all of it chosen, and refused where it is. */
class ChosenTest {
    private static final Instant START = Instant.parse("2026-03-01T12:00:00Z");
    private static final String VALUE = "tulip-window-9";

    /** A clock that stands where it is put. */
    private static final class Standing extends Clock {
        private Instant now = START;

        @Override
        public Instant instant() {
            return now;
        }

        @Override
        public ZoneId getZone() {
            return ZoneOffset.UTC;
        }

        @Override
        public Clock withZone(ZoneId zone) {
            return this;
        }
    }

    private static String redacted(Learned learned) {
        try (Redactor redactor = learned.redactor()) {
            return redactor.text(VALUE).text();
        }
    }

    @Test
    void anEventIsMadeInOneGo() {
        Event event =
                Event.of("1", "/shop", "shop.sold")
                        .contentType("application/json")
                        .schema("https://api.example/sold.json")
                        .subject("bicycle")
                        .time("2026-03-01T12:00:00Z")
                        .extension("sampled", true)
                        .extension("sequence", 7)
                        .extension("region", "eu")
                        .build();
        assertEquals("application/json", event.contentType());
        assertEquals("https://api.example/sold.json", event.schema());
        assertEquals("bicycle", event.subject());
        assertEquals("2026-03-01T12:00:00Z", event.time());
        assertEquals(true, event.extensions().get("sampled"));
        assertEquals("eu", event.extensions().get("region"));
    }

    @Test
    void aDeliveryAndASigningAnswerThemselves() {
        Scheme github = Scheme.of("github");
        Delivery delivery = Delivery.of(github, Headers.NONE, new byte[0]);
        assertSame(delivery, delivery.sentTo("POST", "https://api.example/hook"));
        assertSame(delivery, delivery.tolerance(Duration.ofMinutes(1)));
        assertSame(delivery, delivery.mostSignatures(1));
        Signing signing = Signing.of(github, Key.of(Secret.of(VALUE)), new byte[0], START);
        assertSame(signing, signing.sentTo("POST", "https://api.example/hook"));
    }

    @Test
    void aValueIsHeldToTheNextWholeSecondPastItsMargin() {
        Standing clock = new Standing();
        try (Learned learned =
                Learned.of(6, Rules.STANDARD)
                        .clock(clock)
                        .margin(Duration.ofMillis(1500))
                        .retained(Duration.ofHours(1))
                        .crowdedPast(8)
                        .build()) {
            learned.keepUntil(Secret.of(VALUE), START);
            clock.now = START.plusMillis(1750);
            assertEquals(Secret.REDACTED, redacted(learned));
            clock.now = START.plusMillis(2250);
            assertEquals(VALUE, redacted(learned));
        }
    }

    @Test
    void aValueIsHeldForGoodInEverySpelling() {
        try (Learned learned = Learned.of(6, Rules.STANDARD).forGood().spelled().build()) {
            learned.keepUntil(Secret.of(VALUE), Instant.EPOCH);
            assertEquals(Secret.REDACTED, redacted(learned));
        }
    }

    @Test
    void aShapeThatIsNoneIsRefusedWhereItIsMade() {
        assertThrows(
                LunarlightException.class,
                () -> Shape.of("shop", "(", Collections.emptyList(), null));
    }
}
