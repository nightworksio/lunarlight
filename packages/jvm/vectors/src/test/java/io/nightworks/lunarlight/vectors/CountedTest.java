package io.nightworks.lunarlight.vectors;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertSame;
import static org.junit.jupiter.api.Assertions.assertThrows;
import static org.junit.jupiter.api.Assertions.assertTrue;

import io.nightworks.lunarlight.LunarlightException;
import io.nightworks.lunarlight.redact.Redactor;
import io.nightworks.lunarlight.redact.Rules;
import io.nightworks.lunarlight.secret.SecretText;
import io.nightworks.lunarlight.trace.Attributes;
import io.nightworks.lunarlight.trace.Counter;
import io.nightworks.lunarlight.trace.Counts;
import io.nightworks.lunarlight.trace.Encoding;
import io.nightworks.lunarlight.trace.Endpoint;
import io.nightworks.lunarlight.trace.Export;
import io.nightworks.lunarlight.trace.Histogram;
import io.nightworks.lunarlight.trace.Logger;
import io.nightworks.lunarlight.trace.Meter;
import io.nightworks.lunarlight.trace.Options;
import io.nightworks.lunarlight.trace.Sent;
import io.nightworks.lunarlight.trace.Severity;
import io.nightworks.lunarlight.trace.Signal;
import io.nightworks.lunarlight.trace.Span;
import io.nightworks.lunarlight.trace.SpanContext;
import io.nightworks.lunarlight.trace.SpanKind;
import io.nightworks.lunarlight.trace.Temporality;
import io.nightworks.lunarlight.trace.TraceState;
import io.nightworks.lunarlight.trace.Tracer;
import java.io.IOException;
import java.net.ConnectException;
import java.nio.charset.StandardCharsets;
import java.time.Clock;
import java.time.Duration;
import java.time.Instant;
import java.time.ZoneOffset;
import java.util.Collections;
import java.util.LinkedHashMap;
import java.util.Map;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.function.Executable;

/**
 * An application that sends by itself takes what is held, and tells what came of it: what the
 * collector took, what it did not, and what was lost is counted for each signal.
 */
class CountedTest {
    private static final SecretText COLLECTOR = SecretText.of("https://collector.example/v1/all");
    private static final Clock CLOCK =
            Clock.fixed(Instant.parse("2026-03-01T12:00:00Z"), ZoneOffset.UTC);
    private static final Options STANDARD = Options.STANDARD.clock(CLOCK);

    /** What a collector answers that left {@code count} records, named {@code rejected}, out. */
    private static Sent without(String rejected, int count) {
        String body = "{\"partialSuccess\":{\"" + rejected + "\":" + count + "}}";
        return new Sent(
                200,
                Collections.singletonMap(
                        "content-type", Collections.singletonList("application/json")),
                body.getBytes(StandardCharsets.UTF_8));
    }

    /** Holds that {@code settle} says all of {@code export} is lost, with {@code failure} its cause. */
    private static void lost(Export export, IOException failure, Executable settle) {
        LunarlightException lost = assertThrows(LunarlightException.class, settle);
        assertEquals("unanswered", lost.kind());
        assertEquals((long) export.records(), lost.number("records"));
        assertSame(failure, lost.getCause());
    }

    private static void counted(Counts counts, long sent, long rejected, long failed) {
        assertEquals(sent, counts.sent());
        assertEquals(rejected, counts.rejected());
        assertEquals(failed, counts.failed());
        assertEquals(0, counts.dropped());
        assertEquals(0, counts.undrawn());
        assertTrue(
                counts.toString()
                        .endsWith(
                                "sent " + sent + ", rejected " + rejected + ", failed " + failed
                                        + ")"),
                counts.toString());
    }

    @Test
    void theSpansOfAnExportAreSettled() {
        IOException refused = new ConnectException("refused");
        try (Redactor redactor = new Redactor(Rules.STANDARD);
                Endpoint endpoint = Endpoint.json(COLLECTOR);
                Tracer tracer = new Tracer("shop", endpoint, redactor, STANDARD)) {
            tracer.begin("one", SpanKind.INTERNAL).close();
            tracer.begin("two", SpanKind.INTERNAL).close();
            assertEquals(2, tracer.counts().ended());
            assertEquals(1, tracer.settle(tracer.take(), without("rejectedSpans", 1)));
            tracer.begin("three", SpanKind.INTERNAL).close();
            Export last = tracer.take();
            lost(last, refused, () -> tracer.settle(last, refused));
            counted(tracer.counts(), 1, 1, 1);
        }
    }

    /** A flush sends what was held as it began, so a sender that is traced itself ends it. */
    @Test
    void whatIsHeldWhileAFlushSendsWaitsForTheNext() {
        Sent taken = new Sent(200, Collections.emptyMap(), new byte[0]);
        try (Redactor redactor = new Redactor(Rules.STANDARD);
                Endpoint endpoint = Endpoint.json(COLLECTOR);
                Tracer tracer = new Tracer("shop", endpoint, redactor, STANDARD.batch(2))) {
            for (int at = 0; at < 4; at++) {
                tracer.begin("held", SpanKind.INTERNAL).close();
            }
            assertEquals(
                    4,
                    tracer.flush(
                            export -> {
                                tracer.begin("sent", SpanKind.CLIENT).close();
                                tracer.begin("read", SpanKind.CLIENT).close();
                                return taken;
                            }));
            assertEquals(4, tracer.pending());
        }
    }

    @Test
    void thePointsOfAnExportAreSettled() {
        IOException refused = new ConnectException("refused");
        try (Redactor redactor = new Redactor(Rules.STANDARD);
                Endpoint endpoint = Endpoint.json(COLLECTOR);
                Meter meter = new Meter("shop", redactor, Temporality.DELTA, STANDARD);
                Counter counter = meter.counter("sales", "", "");
                Histogram histogram = meter.histogram("took", "", "ms")) {
            assertEquals("sales", counter.name());
            assertEquals("took", histogram.name());
            assertEquals(
                    LunarlightException.REQUEST,
                    assertThrows(
                                    LunarlightException.class,
                                    () -> counter.add(-1, Attributes.NONE))
                            .kind());
            counter.add(0, Attributes.NONE);
            counter.add(1, Attributes.NONE);
            histogram.measure(3.5, Attributes.NONE);
            Export both = meter.take(endpoint);
            assertEquals(Signal.METRICS, both.signal());
            assertEquals(1, meter.settle(both, without("rejectedDataPoints", 1)));
            counter.add(1, Attributes.NONE);
            Export last = meter.take(endpoint);
            lost(last, refused, () -> meter.settle(last, refused));
            assertEquals(1, meter.counts().sent());
            assertEquals(1, meter.counts().rejected());
            assertEquals(last.records(), meter.counts().failed());
        }
    }

    @Test
    void theRecordsOfALogAreSettled() {
        IOException refused = new ConnectException("refused");
        Options waiting = STANDARD.waiting(Duration.ofSeconds(3));
        try (Redactor redactor = new Redactor(Rules.STANDARD);
                Endpoint endpoint = Endpoint.json(COLLECTOR);
                Logger logger = new Logger("shop", endpoint, redactor, waiting)) {
            logger.emit(Severity.INFO, "one", Attributes.NONE, null);
            logger.emit(Severity.INFO, "two", Attributes.NONE, null);
            assertEquals(2, logger.pending());
            assertEquals(2, logger.counts().ended());
            assertFalse(logger.due(), "none has waited yet");
            assertEquals(1, logger.settle(logger.take(), without("rejectedLogRecords", 1)));
            assertEquals(0, logger.pending());
            logger.emit(Severity.INFO, "three", Attributes.NONE, null);
            Export last = logger.take();
            lost(last, refused, () -> logger.settle(last, refused));
            counted(logger.counts(), 1, 1, 1);
        }
    }

    @Test
    void aLogIsDueOnceItsBatchIsFull() {
        try (Redactor redactor = new Redactor(Rules.STANDARD);
                Endpoint endpoint = Endpoint.json(COLLECTOR);
                Logger logger = new Logger("shop", endpoint, redactor, STANDARD.batch(1))) {
            assertFalse(logger.due());
            logger.emit(Severity.INFO, "one", Attributes.NONE, null);
            assertTrue(logger.due());
        }
    }

    @Test
    void anExportSaysWhereItGoesAndHowMuchOfTheAnswerIsRead() {
        SecretText origin = SecretText.of("https://collector.example:4317");
        try (Redactor redactor = new Redactor(Rules.STANDARD);
                Endpoint endpoint = Endpoint.grpc(origin, Signal.TRACES);
                Tracer tracer = new Tracer("shop", endpoint, redactor, STANDARD)) {
            assertEquals(Encoding.GRPC, endpoint.encoding());
            tracer.begin("one", SpanKind.INTERNAL).close();
            Export export = tracer.take();
            assertEquals(Signal.TRACES, export.signal());
            assertEquals("collector.example", export.host());
            assertEquals("Export(1 traces to collector.example)", export.toString());
            assertEquals("Endpoint(grpc, collector.example)", endpoint.toString());
            assertEquals("POST", export.method());
            assertEquals(65_536, export.most());
        }
    }

    @Test
    void aTextIsKeptAsFarAsTheOptionsSay() {
        try (Redactor redactor = new Redactor(Rules.STANDARD);
                Endpoint endpoint = Endpoint.json(COLLECTOR);
                Tracer tracer = new Tracer("shop", endpoint, redactor, STANDARD.value(16))) {
            try (Span span = tracer.begin("one", SpanKind.INTERNAL)) {
                span.set(Attributes.NONE.with("said", "a".repeat(40)));
                assertEquals("Span(" + span.context() + ")", span.toString());
            }
            String body = new String(tracer.take().body(), StandardCharsets.UTF_8);
            assertTrue(body.contains("aaaa"), body);
            assertFalse(body.contains("a".repeat(17)), body);
        }
    }

    @Test
    void aTraceIsCarriedOnInTheHeadersOfARequest() {
        String parent = "00-4bf92f3577b34da6a3ce929d0e0e4736-00f067aa0ba902b7-01";
        SpanContext read = SpanContext.parse(parent).state(TraceState.parse("shop=open"));
        Map<String, String> expected = new LinkedHashMap<>();
        expected.put("traceparent", parent);
        expected.put("tracestate", "shop=open");
        assertEquals(expected, read.carried());
        assertTrue(read.remote(), "another service began it");
        try (Redactor redactor = new Redactor(Rules.STANDARD);
                Endpoint endpoint = Endpoint.json(COLLECTOR);
                Tracer tracer = new Tracer("shop", endpoint, redactor, STANDARD);
                Span span = tracer.begin("one", SpanKind.INTERNAL, read)) {
            assertFalse(span.context().remote(), "this one did");
            assertEquals(read.traceId(), span.context().traceId());
        }
    }
}
