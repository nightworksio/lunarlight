package io.nightworks.lunarlight.vectors;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertNull;
import static org.junit.jupiter.api.Assertions.assertThrows;
import static org.junit.jupiter.api.Assertions.assertTrue;

import io.nightworks.lunarlight.LunarlightException;
import io.nightworks.lunarlight.UnansweredException;
import io.nightworks.lunarlight.cassette.Cassette;
import io.nightworks.lunarlight.cassette.Client;
import io.nightworks.lunarlight.cassette.Recorder;
import io.nightworks.lunarlight.cassette.Recording;
import io.nightworks.lunarlight.cassette.Replay;
import io.nightworks.lunarlight.cassette.ReplayRules;
import io.nightworks.lunarlight.cassette.Request;
import io.nightworks.lunarlight.cassette.Response;
import io.nightworks.lunarlight.cassette.Scrub;
import io.nightworks.lunarlight.redact.Redactor;
import io.nightworks.lunarlight.redact.Rules;
import io.nightworks.lunarlight.secret.Secret;
import io.nightworks.lunarlight.secret.SecretText;
import io.nightworks.lunarlight.trace.Attributes;
import io.nightworks.lunarlight.trace.Endpoint;
import io.nightworks.lunarlight.trace.Options;
import io.nightworks.lunarlight.trace.Span;
import io.nightworks.lunarlight.trace.SpanKind;
import io.nightworks.lunarlight.trace.Tracer;
import java.io.IOException;
import java.nio.charset.StandardCharsets;
import java.time.Clock;
import java.time.Duration;
import java.time.Instant;
import java.time.ZoneId;
import java.time.ZoneOffset;
import java.util.Collections;
import java.util.List;
import java.util.Map;
import org.junit.jupiter.api.Test;

/** Each rule of a recording and of a tracer is one the engine is told, which no vector asks. */
class StatedTest {
    /** A clock that stands where it is put. */
    private static final class Standing extends Clock {
        private Instant now = Instant.parse("2026-03-01T12:00:00Z");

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

    private static final Request NOTE = Request.of("GET", SecretText.of("https://api.example/a"));

    private static String recorded(Recording recording, Client client, Request request)
            throws IOException {
        try (Recorder recorder = new Recorder(client, recording)) {
            recorder.send(request);
            try (Cassette cassette = recorder.cassette()) {
                return cassette.written();
            }
        }
    }

    private static Response said(String body) {
        return Response.of(200).body(body.getBytes(StandardCharsets.UTF_8));
    }

    @Test
    void aRecordingIsScrubbedOfWhatItIsTold() throws IOException {
        Scrub scrub =
                Scrub.STANDARD
                        .knowing(Secret.of("tulip-window-9"))
                        .replacing(Secret.of("Ada Example"), "SOMEONE")
                        .renumbering(9, 12, 1)
                        .keeping("x-request-id");
        String body = "{\"id\":4815162342,\"by\":\"Ada Example\",\"note\":\"tulip-window-9\"}";
        Client client =
                request ->
                        said(body)
                                .header("x-request-id", "kept-1")
                                .header("x-served-by", "left-1");
        String written = recorded(Recording.STANDARD.scrub(scrub), client, NOTE);
        for (String there : new String[] {"SOMEONE", "[REDACTED]", "kept-1"}) {
            assertTrue(written.contains(there), written);
        }
        for (String gone : new String[] {"4815162342", "Ada", "tulip-window-9", "left-1"}) {
            assertFalse(written.contains(gone), written);
        }
    }

    @Test
    void aBodyIsLeftOutWhereItIsTooLongOrSealedOrNotKept() throws IOException {
        Recording shorter = Recording.STANDARD.scrub(Scrub.STANDARD.longestBody(3));
        assertTrue(recorded(shorter, request -> said("four"), NOTE).contains("too_long"));
        Client longer = request -> Response.of(200).withoutBody();
        assertTrue(recorded(Recording.STANDARD, longer, NOTE).contains("too_long"));
        Request sealed =
                Request.of("POST", NOTE.url())
                        .body("tulip".getBytes(StandardCharsets.UTF_8))
                        .sealed();
        String written = recorded(Recording.STANDARD, request -> said("ok"), sealed);
        assertTrue(written.contains("\"secret\""), written);
        assertFalse(written.contains("tulip"), written);
    }

    @Test
    void aRecordingSaysHowLongAnAnswerTookAndWhichSecretWasSentWhereItIsAsked()
            throws IOException {
        Standing clock = new Standing();
        Client slow =
                request -> {
                    clock.now = clock.now.plusMillis(25);
                    return said("ok");
                };
        Request signed =
                NOTE.header(
                        "Authorization",
                        SecretText.of(Secret.named("API_TOKEN", "tulip-window-9")));
        try (Recorder recorder =
                new Recorder(slow, Recording.STANDARD.timing().naming(), clock)) {
            recorder.send(signed);
            try (Cassette cassette = recorder.cassette()) {
                String shown = cassette.exchanges().toString();
                assertTrue(shown.contains("latency_ms=25"), shown);
                assertTrue(shown.contains("API_TOKEN"), shown);
                assertTrue(shown.contains("recorded_at=2026-03-01T12:00:00"), shown);
            }
        }
        assertFalse(recorded(Recording.STANDARD, slow, signed).contains("API_TOKEN"));
    }

    @Test
    void aStrayIsLetPassWhereTheRulesSaySo() throws IOException {
        String none = "{\"version\":1,\"exchanges\":[]}";
        try (Cassette cassette = Cassette.parse(none);
                Replay lax = new Replay(cassette, ReplayRules.STANDARD.straysAnswered());
                Replay strict = new Replay(cassette, ReplayRules.STANDARD)) {
            assertThrows(UnansweredException.class, () -> lax.send(NOTE));
            lax.finish();
            assertThrows(UnansweredException.class, () -> strict.send(NOTE));
            assertThrows(LunarlightException.class, strict::finish);
        }
    }

    @Test
    void aTracerKeepsToItsOptions() {
        Standing clock = new Standing();
        Options options =
                Options.STANDARD
                        .clock(clock)
                        .records(1)
                        .batch(9)
                        .attributes(1)
                        .waiting(Duration.ofSeconds(3))
                        .scope("shop-library", "1.2");
        try (Redactor redactor = new Redactor(Rules.STANDARD);
                Endpoint endpoint =
                        Endpoint.json(SecretText.of("https://collector.example/v1/traces"));
                Tracer tracer = new Tracer("shop", endpoint, redactor, options)) {
            Span span = tracer.begin("first", SpanKind.INTERNAL);
            assertTrue(span.recording());
            span.rename("renamed");
            span.set(Attributes.NONE.with("kept", 1).with("left", 2));
            span.end();
            assertFalse(span.recording());
            span.close();
            span.close();
            tracer.begin("second", SpanKind.INTERNAL).close();
            assertEquals(1, tracer.pending());
            assertEquals(1, tracer.counts().dropped());
            assertFalse(tracer.due(), "none has waited yet");
            clock.now = clock.now.plusSeconds(3);
            assertTrue(tracer.due());
            String body = new String(tracer.take().body(), StandardCharsets.UTF_8);
            for (String there : new String[] {"renamed", "kept", "shop-library", "1.2"}) {
                assertTrue(body.contains(there), body);
            }
            assertFalse(body.contains("left"), body);
            assertNull(tracer.take());
        }
    }

    private static String ended(Instant began, Instant ended) {
        Standing clock = new Standing();
        clock.now = began;
        try (Redactor redactor = new Redactor(Rules.STANDARD);
                Endpoint endpoint =
                        Endpoint.json(SecretText.of("https://collector.example/v1/traces"));
                Tracer tracer =
                        new Tracer("shop", endpoint, redactor, Options.STANDARD.clock(clock))) {
            Span span = tracer.begin("work", SpanKind.INTERNAL);
            clock.now = ended;
            span.end();
            String body = new String(tracer.take().body(), StandardCharsets.UTF_8);
            return body.replaceAll("(?s).*\"endTimeUnixNano\":\"(\\d+)\".*", "$1");
        }
    }

    @Test
    void aSpanLastsAsLongAsItsClockWentOn() {
        Instant began = Instant.ofEpochSecond(1_797_238_800);
        assertEquals("1797238800000000001", ended(began, began.plusNanos(1)));
        assertEquals("1797238800000000000", ended(began, began.minusSeconds(5)));
        // The last whole second of the longest it is told, and then that length for any longer.
        assertEquals("11020610836000000000", ended(began, began.plusSeconds(9_223_372_036L)));
        assertEquals("11020610836854775807", ended(began, Instant.MAX));
    }

    @Test
    void aClockTheEngineDoesNotHoldIsRefused() {
        Standing clock = new Standing();
        try (Redactor redactor = new Redactor(Rules.STANDARD);
                Endpoint endpoint =
                        Endpoint.json(SecretText.of("https://collector.example/v1/traces"));
                Tracer tracer =
                        new Tracer("shop", endpoint, redactor, Options.STANDARD.clock(clock))) {
            clock.now = Instant.MAX;
            LunarlightException refused =
                    assertThrows(
                            LunarlightException.class,
                            () -> tracer.begin("work", SpanKind.INTERNAL));
            assertEquals(LunarlightException.REQUEST, refused.kind());
        }
    }

    @Test
    void aTracerThatStrangersCallCarriesNoTraceOn() {
        String parent = "00-4bf92f3577b34da6a3ce929d0e0e4736-00f067aa0ba902b7-01";
        Map<String, List<String>> headers =
                Collections.singletonMap("Traceparent", Collections.singletonList(parent));
        try (Redactor redactor = new Redactor(Rules.STANDARD);
                Endpoint endpoint =
                        Endpoint.json(SecretText.of("https://collector.example/v1/traces"));
                Tracer open = new Tracer("shop", endpoint, redactor, Options.STANDARD);
                Tracer shut =
                        new Tracer("shop", endpoint, redactor, Options.STANDARD.restarting())) {
            assertEquals(parent, open.carriedOn(headers).traceparent());
            assertNull(shut.carriedOn(headers));
        }
    }
}
