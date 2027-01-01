package io.nightworks.lunarlight.internal;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertNotNull;
import static org.junit.jupiter.api.Assertions.assertThrows;
import static org.junit.jupiter.api.Assertions.assertTrue;

import io.nightworks.lunarlight.LunarlightException;
import io.nightworks.lunarlight.cassette.Cassette;
import io.nightworks.lunarlight.cassette.Recorder;
import io.nightworks.lunarlight.cassette.Recording;
import io.nightworks.lunarlight.cassette.Replay;
import io.nightworks.lunarlight.cassette.ReplayRules;
import io.nightworks.lunarlight.cassette.Response;
import io.nightworks.lunarlight.doctor.Report;
import io.nightworks.lunarlight.egress.Dial;
import io.nightworks.lunarlight.egress.Egress;
import io.nightworks.lunarlight.egress.Policy;
import io.nightworks.lunarlight.internal.full.FullEngine;
import io.nightworks.lunarlight.messageformat.Message;
import io.nightworks.lunarlight.messageformat.PluralForms;
import io.nightworks.lunarlight.messageformat.PluralRules;
import io.nightworks.lunarlight.messageformat.Syntax;
import io.nightworks.lunarlight.redact.Alike;
import io.nightworks.lunarlight.redact.Fresh;
import io.nightworks.lunarlight.redact.Gate;
import io.nightworks.lunarlight.redact.Learned;
import io.nightworks.lunarlight.redact.Redactor;
import io.nightworks.lunarlight.redact.Rules;
import io.nightworks.lunarlight.redact.Spellings;
import io.nightworks.lunarlight.secret.Secret;
import io.nightworks.lunarlight.secret.SecretText;
import io.nightworks.lunarlight.trace.Endpoint;
import io.nightworks.lunarlight.trace.Logger;
import io.nightworks.lunarlight.trace.Meter;
import io.nightworks.lunarlight.trace.Options;
import io.nightworks.lunarlight.trace.SpanKind;
import io.nightworks.lunarlight.trace.Temporality;
import io.nightworks.lunarlight.trace.Tracer;
import io.nightworks.lunarlight.webhook.Delivery;
import io.nightworks.lunarlight.webhook.Headers;
import io.nightworks.lunarlight.webhook.Key;
import io.nightworks.lunarlight.webhook.Scheme;
import io.nightworks.lunarlight.webhook.Signing;
import java.nio.charset.StandardCharsets;
import java.time.Clock;
import java.time.Instant;
import java.time.ZoneOffset;
import java.util.Collections;
import java.util.Map;
import org.junit.jupiter.api.Test;

/**
 * What is closed leaves nothing in the engine, and neither does a call that hands over what it made
 * on the way. A handle that is let go of is freed by a later call, so one that is not closed is
 * seen where many are made at once.
 */
class LeftTest {
    private static final int TIMES = 32;
    private static final String VALUE = "tulip-window-9";
    private static final Component FULL =
            FullEngine.component("redact", System.getProperty("lunarlight.version"));

    private static int held() {
        Engine engine = FULL.engine;
        return engine.locked(engine.handles::count);
    }

    /** Has what the tests before this one let go of freed, so that none is freed in between. */
    private static void settled() throws InterruptedException {
        for (int turn = 0; turn < 3; turn++) {
            System.gc();
            Thread.sleep(50);
            FULL.run(frame -> null);
        }
    }

    private static void leavesNothing(String what, Runnable work) throws InterruptedException {
        settled();
        int before = held();
        for (int time = 0; time < TIMES; time++) {
            work.run();
        }
        int left = held() - before;
        assertTrue(left < TIMES / 2, what + " leaves " + left + " of " + TIMES);
    }

    @Test
    void whatIsMadeOfATextLeavesNothingOnceItIsClosed() throws InterruptedException {
        String none = "{\"version\":1,\"exchanges\":[]}";
        leavesNothing("a cassette", () -> Cassette.parse(none).close());
        try (Cassette cassette = Cassette.parse(none)) {
            leavesNothing(
                    "a replay", () -> new Replay(cassette, ReplayRules.STANDARD).close());
        }
        leavesNothing("a report", () -> Report.of("shop", Collections.emptyList()).close());
        leavesNothing("an egress", () -> new Egress(Policy.STANDARD).close());
        leavesNothing("a message", () -> Message.parse("Hello", Syntax.MF2).close());
        leavesNothing("the rules of plurals", () -> PluralRules.cardinal("en").close());
        String field = "nplurals=2; plural=(n != 1);";
        leavesNothing("the forms of plurals", () -> PluralForms.parse(field).close());
    }

    @Test
    void whatRedactsLeavesNothingOnceItIsClosed() throws InterruptedException {
        Secret secret = Secret.of(VALUE);
        leavesNothing("a comparison", () -> new Alike(Fresh.STANDARD).close());
        leavesNothing("a gate", () -> new Gate(Collections.singletonList(secret)).close());
        leavesNothing("a redactor", () -> new Redactor(Rules.STANDARD).close());
        leavesNothing(
                "what is learned",
                () -> Learned.of(6, Rules.STANDARD).forGood().spelled().build().close());
        try (Redactor redactor = new Redactor(Rules.STANDARD.known(secret))) {
            leavesNothing("a stream", () -> redactor.stream().close());
            leavesNothing(
                    "what is taken out of a text",
                    () -> assertFalse(redactor.taken("it is " + VALUE).isEmpty()));
        }
        leavesNothing(
                "a spelling", () -> assertEquals("YSBi", Spellings.spelled("a b", "base64")));
        leavesNothing(
                "every spelling", () -> assertFalse(Spellings.of(Secret.of("a b")).isEmpty()));
    }

    @Test
    void whatIsTracedLeavesNothingOnceItIsSent() throws InterruptedException {
        SecretText url = SecretText.of("https://collector.example/v1/traces");
        Map<String, Secret> headers = Collections.singletonMap("x-api-key", Secret.of(VALUE));
        leavesNothing("an endpoint", () -> Endpoint.json(url).close());
        try (Redactor redactor = new Redactor(Rules.STANDARD);
                Endpoint endpoint = Endpoint.json(url, headers);
                Tracer tracer = new Tracer("shop", endpoint, redactor, Options.STANDARD);
                Meter meter = new Meter("shop", redactor, Temporality.DELTA, Options.STANDARD)) {
            leavesNothing("a span", () -> tracer.begin("sent", SpanKind.INTERNAL).close());
            leavesNothing(
                    "an export and its secrets",
                    () -> {
                        tracer.begin("sent", SpanKind.INTERNAL).close();
                        assertNotNull(tracer.take());
                    });
            leavesNothing("a counter", () -> meter.counter("sales", "", "").close());
            leavesNothing("a histogram", () -> meter.histogram("took", "", "ms").close());
            leavesNothing(
                    "a tracer",
                    () -> new Tracer("shop", endpoint, redactor, Options.STANDARD).close());
            leavesNothing(
                    "a logger",
                    () -> new Logger("shop", endpoint, redactor, Options.STANDARD).close());
            leavesNothing(
                    "a meter",
                    () ->
                            new Meter("shop", redactor, Temporality.DELTA, Options.STANDARD)
                                    .close());
        }
    }

    @Test
    void aDeliveryThatIsProvedLeavesNothingOnceItIsClosed() throws InterruptedException {
        Instant now = Instant.parse("2026-03-01T12:00:00Z");
        byte[] body = "{}".getBytes(StandardCharsets.UTF_8);
        Scheme github = Scheme.of("github");
        Key key = Key.of(Secret.of("hunter2"));
        Headers headers = Headers.NONE;
        for (Map.Entry<String, String> header :
                Signing.of(github, key, body, now).headers().entrySet()) {
            headers = headers.and(header.getKey(), header.getValue());
        }
        Delivery delivery =
                Delivery.of(github, headers, body).key(key).clock(Clock.fixed(now, ZoneOffset.UTC));
        leavesNothing("a delivery", () -> delivery.verify().close());
    }

    /** What tells a recorder the time is freed apart from it, so it is asked and not counted. */
    @Test
    void aRecorderThatIsClosedRecordsNothingMore() {
        Recorder recorder = new Recorder(request -> Response.of(200), Recording.STANDARD);
        recorder.close();
        assertEquals(
                LunarlightException.REQUEST,
                assertThrows(LunarlightException.class, recorder::cassette).kind());
    }

    /** A question no answer came to is freed: as many that stayed would have taken pages. */
    @Test
    void aQuestionItsHostDoesNotAnswerIsFreed() {
        IllegalStateException broken = new IllegalStateException("broken");
        String label = "a".repeat(60) + ".";
        Dial dial = Dial.of(label + label + label + "out-there", 443).tls();
        try (Egress egress = new Egress(Policy.STANDARD)) {
            int pages = 0;
            for (int time = 0; time < 4096 + 64; time++) {
                if (time == 64) {
                    pages = FULL.run(frame -> frame.memory().pages());
                }
                assertThrows(
                        IllegalStateException.class,
                        () ->
                                egress.dialing(
                                        dial,
                                        host -> {
                                            throw broken;
                                        }));
            }
            int after = FULL.run(frame -> frame.memory().pages());
            assertEquals(pages, after);
        }
    }
}
