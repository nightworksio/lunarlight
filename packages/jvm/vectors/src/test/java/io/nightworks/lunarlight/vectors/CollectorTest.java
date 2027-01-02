package io.nightworks.lunarlight.vectors;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertThrows;

import io.nightworks.lunarlight.LunarlightException;
import io.nightworks.lunarlight.redact.Redactor;
import io.nightworks.lunarlight.redact.Rules;
import io.nightworks.lunarlight.secret.SecretText;
import io.nightworks.lunarlight.trace.Endpoint;
import io.nightworks.lunarlight.trace.Meter;
import io.nightworks.lunarlight.trace.Options;
import io.nightworks.lunarlight.trace.Sent;
import io.nightworks.lunarlight.trace.SpanKind;
import io.nightworks.lunarlight.trace.Temporality;
import io.nightworks.lunarlight.trace.Tracer;
import java.util.Collections;
import org.junit.jupiter.api.Test;

/** What comes of a collector that answers and takes nothing, and of nothing to send it. */
class CollectorTest {
    private static final SecretText COLLECTOR = SecretText.of("https://collector.example/v1/all");

    private static Sent answered(int status) {
        return new Sent(status, Collections.emptyMap(), new byte[0]);
    }

    @Test
    void anExportTheCollectorRefusesIsLostAndSaysWhy() {
        try (Redactor redactor = new Redactor(Rules.STANDARD);
                Endpoint endpoint = Endpoint.json(COLLECTOR);
                Tracer tracer = new Tracer("shop", endpoint, redactor, Options.STANDARD)) {
            tracer.begin("one", SpanKind.INTERNAL).close();
            tracer.begin("two", SpanKind.INTERNAL).close();
            LunarlightException lost =
                    assertThrows(
                            LunarlightException.class,
                            () -> tracer.flush(export -> answered(503)));
            assertEquals("refused", lost.kind());
            assertEquals(2L, lost.number("records"));
            assertEquals(503L, lost.number("status"));
            assertEquals(true, lost.detail().get("may_pass"));
            assertEquals(0, tracer.counts().sent());
            assertEquals(2, tracer.counts().failed());
        }
    }

    @Test
    void aMeterOfNoPointAsksTheCollectorNothing() {
        try (Redactor redactor = new Redactor(Rules.STANDARD);
                Endpoint endpoint = Endpoint.json(COLLECTOR);
                Meter meter =
                        new Meter("shop", redactor, Temporality.DELTA, Options.STANDARD)) {
            int taken =
                    meter.flush(
                            endpoint,
                            export -> {
                                throw new IllegalStateException("it was asked");
                            });
            assertEquals(0, taken);
        }
    }
}
