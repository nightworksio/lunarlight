package io.nightworks.lunarlight.vectors;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertSame;
import static org.junit.jupiter.api.Assertions.assertThrows;
import static org.junit.jupiter.api.Assertions.assertTrue;

import io.nightworks.lunarlight.LunarlightException;
import io.nightworks.lunarlight.Unanswered;
import io.nightworks.lunarlight.UnansweredException;
import io.nightworks.lunarlight.cassette.Cassette;
import io.nightworks.lunarlight.cassette.Client;
import io.nightworks.lunarlight.cassette.Recorder;
import io.nightworks.lunarlight.cassette.Recording;
import io.nightworks.lunarlight.cassette.Replay;
import io.nightworks.lunarlight.cassette.ReplayRules;
import io.nightworks.lunarlight.cassette.Request;
import io.nightworks.lunarlight.cassette.Response;
import io.nightworks.lunarlight.egress.Dial;
import io.nightworks.lunarlight.egress.Egress;
import io.nightworks.lunarlight.egress.Handshake;
import io.nightworks.lunarlight.egress.Policy;
import io.nightworks.lunarlight.redact.Redactor;
import io.nightworks.lunarlight.redact.Rules;
import io.nightworks.lunarlight.secret.Misdirected;
import io.nightworks.lunarlight.secret.Secret;
import io.nightworks.lunarlight.secret.SecretText;
import io.nightworks.lunarlight.trace.Attributes;
import io.nightworks.lunarlight.trace.Endpoint;
import io.nightworks.lunarlight.trace.Export;
import io.nightworks.lunarlight.trace.Options;
import io.nightworks.lunarlight.trace.Sent;
import io.nightworks.lunarlight.trace.Signal;
import io.nightworks.lunarlight.trace.Span;
import io.nightworks.lunarlight.trace.SpanKind;
import io.nightworks.lunarlight.trace.Tracer;
import java.io.IOException;
import java.net.ConnectException;
import java.net.NoRouteToHostException;
import java.net.SocketTimeoutException;
import java.net.UnknownHostException;
import java.net.http.HttpConnectTimeoutException;
import java.net.http.HttpTimeoutException;
import java.nio.charset.StandardCharsets;
import java.util.ArrayList;
import java.util.Collections;
import java.util.List;
import java.util.concurrent.CompletableFuture;
import org.junit.jupiter.api.Test;

/** What a client of the application's own does that no vector can: it answers, and it fails. */
class ClientsTest {
    private static final String VALUE = "hunter2-and-more";

    private static Request request(String path) {
        return Request.of("POST", SecretText.of("https://api.example" + path))
                .header("Authorization", SecretText.of("Bearer ").and(Secret.of(VALUE)))
                .body("{\"title\":\"a\"}".getBytes(StandardCharsets.UTF_8));
    }

    @Test
    void whatAClientAnswersIsRecordedWithoutItsCredentialAndPlayedBack() throws IOException {
        List<Request> sent = new ArrayList<>();
        byte[] body = {(byte) 0xff, 0, 1};
        Client client =
                request -> {
                    sent.add(request);
                    return Response.of(201).header("content-type", "image/png").body(body);
                };
        try (Recorder recorder = new Recorder(client, Recording.STANDARD)) {
            Response answered = recorder.send(request("/notes"));
            assertEquals(201, answered.status());
            assertEquals(255, Byte.toUnsignedInt(answered.body()[0]));
            assertEquals("Bearer " + VALUE, sent.get(0).headers().get(0).getValue().expose());
            try (Cassette cassette = recorder.cassette()) {
                assertFalse(cassette.written().contains(VALUE));
                replayed(cassette);
            }
        }
    }

    private static void replayed(Cassette cassette) throws IOException {
        try (Replay replay = new Replay(cassette, ReplayRules.STANDARD)) {
            assertEquals(
                    "strayed",
                    assertThrows(LunarlightException.class, replay::finish).kind());
            assertEquals(3, replay.send(request("/notes")).body().length);
            replay.finish();
            UnansweredException refused =
                    assertThrows(
                            UnansweredException.class, () -> replay.send(request("/other")));
            assertEquals(Unanswered.REFUSED, refused.why());
        }
    }

    @Test
    void aClientThatFailsIsRecordedAndWhatItThrewIsWhatIsThrown() throws IOException {
        IOException late = new SocketTimeoutException("late");
        IllegalStateException broken = new IllegalStateException("broken");
        Client client =
                request -> {
                    if (request.url().expose().endsWith("/broken")) {
                        throw broken;
                    }
                    throw late;
                };
        try (Recorder recorder = new Recorder(client, Recording.STANDARD)) {
            assertSame(late, assertThrows(IOException.class, () -> recorder.send(request("/a"))));
            assertSame(
                    broken,
                    assertThrows(
                            IllegalStateException.class,
                            () -> recorder.send(request("/broken"))));
            try (Cassette cassette = recorder.cassette()) {
                List<?> exchanges = (List<?>) cassette.exchanges().get("exchanges");
                assertEquals(1, exchanges.size());
                assertTrue(exchanges.get(0).toString().contains("failure=timed_out"));
            }
        }
    }

    @Test
    void aHostThatHasNoRoomIsThrownAsItIsAndEndsNoEngine() {
        OutOfMemoryError full = new OutOfMemoryError("the host's own");
        Dial dial = Dial.of("api.out-there", 443).tls();
        try (Egress egress = new Egress(Policy.STANDARD)) {
            assertSame(
                    full,
                    assertThrows(
                            OutOfMemoryError.class,
                            () ->
                                    egress.dialing(
                                            dial,
                                            host -> {
                                                throw full;
                                            })));
            assertEquals(
                    Collections.singletonList("192.88.99.10"),
                    egress.dialing(dial, host -> Collections.singletonList("192.88.99.10"))
                            .addresses());
        }
    }

    @Test
    void whatIsClosedByAnotherThreadWhileItsHostAnswersEndsWhatItBegan() {
        List<String> found = Collections.singletonList("192.88.99.10");
        Dial dial = Dial.of("api.out-there", 443).tls();
        Egress egress = new Egress(Policy.STANDARD);
        // It would wait for ever, were the engine held while the resolver answers.
        assertEquals(
                found,
                egress.dialing(
                                dial,
                                host -> {
                                    CompletableFuture.runAsync(egress::close).join();
                                    return found;
                                })
                        .addresses());
        LunarlightException refused =
                assertThrows(
                        LunarlightException.class, () -> egress.dialing(dial, host -> found));
        assertEquals(LunarlightException.REQUEST, refused.kind());
    }

    @Test
    void anAddressIsPrintedWithoutWhatItCarries() {
        SecretText plain = SecretText.of("wss://api.out-there/live?token=" + VALUE);
        try (Egress egress =
                new Egress(Policy.STANDARD.outward(Policy.Outward.NAMES_UNCHECKED))) {
            Handshake handshake = Handshake.of(plain);
            Object opened = egress.opening(handshake, host -> Collections.emptyList());
            for (Object shown : new Object[] {Request.of("GET", plain), handshake, opened}) {
                String said = shown.toString();
                assertTrue(said.contains("wss://api.out-there/live?[REDACTED]"), said);
                assertFalse(said.contains(VALUE), said);
            }
        }
    }

    @Test
    void theWayARequestWentUnansweredIsReadOfWhatClientsThrow() {
        assertEquals(Unanswered.TIMED_OUT, Unanswered.of(new SocketTimeoutException()));
        assertEquals(Unanswered.TIMED_OUT, Unanswered.of(new HttpTimeoutException("late")));
        assertEquals(Unanswered.TIMED_OUT, Unanswered.of(new HttpConnectTimeoutException("late")));
        assertEquals(Unanswered.UNCONNECTED, Unanswered.of(new ConnectException()));
        assertEquals(Unanswered.UNCONNECTED, Unanswered.of(new UnknownHostException()));
        assertEquals(Unanswered.UNCONNECTED, Unanswered.of(new NoRouteToHostException()));
        assertEquals(Unanswered.BROKEN, Unanswered.of(new IOException("reset")));
        assertEquals(
                Unanswered.UNSENDABLE,
                Unanswered.of(new UnansweredException(Unanswered.UNSENDABLE)));
    }

    @Test
    void anExportCarriesItsSecretsAndPrintsNone() {
        String address = "https://collector.example/v1/traces?key=" + VALUE;
        SecretText url = SecretText.of(Secret.of(address));
        try (Redactor redactor = new Redactor(Rules.STANDARD);
                Endpoint endpoint =
                        Endpoint.json(
                                url, Collections.singletonMap("x-api-key", Secret.of(VALUE)));
                Tracer tracer = new Tracer("shop", endpoint, redactor, Options.STANDARD)) {
            try (Span span = tracer.begin("GET /", SpanKind.SERVER)) {
                span.set(Attributes.NONE.with("url", "/?password=" + VALUE).with("tries", 2));
            }
            Export export = tracer.take();
            assertEquals(url.expose(), export.url().expose());
            assertTrue(
                    export.headers().stream()
                            .anyMatch(header -> header.getValue().expose().equals(VALUE)));
            String shown = export + " " + export.headers() + " " + endpoint;
            assertFalse(shown.contains(VALUE), shown);
            assertFalse(new String(export.body(), StandardCharsets.UTF_8).contains(VALUE));
        }
    }

    @Test
    void anExportIsBoundAsItsEndpointIs() {
        Secret key = Secret.named("COLLECTOR_KEY", VALUE).onlyTo("collector.example");
        Secret origin = Secret.of("https://collector.example:4317").onlyTo("collector.example");
        try (Redactor redactor = new Redactor(Rules.STANDARD);
                Endpoint endpoint =
                        Endpoint.grpc(
                                SecretText.of(origin),
                                Signal.TRACES,
                                Collections.singletonMap("X-Api-Key", key));
                Tracer tracer = new Tracer("shop", endpoint, redactor, Options.STANDARD)) {
            tracer.begin("sent", SpanKind.CLIENT).close();
            Export export = tracer.take();
            assertTrue(export.url().expose().endsWith("/Export"), "it goes to its service");
            assertEquals(origin.bound(), export.url().bound());
            List<Secret> sent = new ArrayList<>();
            export.headers().forEach(header -> sent.addAll(header.getValue().secrets()));
            assertEquals(1, sent.size());
            assertEquals("COLLECTOR_KEY", sent.get(0).name());
            assertEquals(
                    Misdirected.Kind.UNLISTED,
                    sent.get(0).misdirected("other.example", true).kind());
        }
    }

    @Test
    void aSenderThatFailsLosesWhatItWasSendingAndKeepsTheRest() {
        try (Redactor redactor = new Redactor(Rules.STANDARD);
                Endpoint endpoint =
                        Endpoint.json(SecretText.of("https://collector.example/v1/traces"));
                Tracer tracer =
                        new Tracer("shop", endpoint, redactor, Options.STANDARD.batch(2))) {
            for (int at = 0; at < 7; at++) {
                tracer.begin("sent", SpanKind.INTERNAL).close();
            }
            IOException refused = new ConnectException("refused");
            LunarlightException lost =
                    assertThrows(
                            LunarlightException.class,
                            () ->
                                    tracer.flush(
                                            export -> {
                                                throw refused;
                                            }));
            assertEquals("unanswered", lost.kind());
            assertEquals(2L, lost.number("records"));
            assertSame(refused, lost.getCause());
            IllegalStateException broken = new IllegalStateException("broken");
            assertSame(
                    broken,
                    assertThrows(
                            IllegalStateException.class,
                            () ->
                                    tracer.flush(
                                            export -> {
                                                throw broken;
                                            })));
            // What the two records it had were lost to is told beside what broke.
            assertEquals(1, broken.getSuppressed().length);
            Sent taken = new Sent(200, Collections.emptyMap(), new byte[0]);
            assertEquals(3, tracer.flush(export -> taken));
            assertEquals(4, tracer.counts().failed());
            assertEquals(3, tracer.counts().sent());
            assertEquals(0, tracer.pending());
        }
    }
}
