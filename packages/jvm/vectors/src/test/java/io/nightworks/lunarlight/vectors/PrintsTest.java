package io.nightworks.lunarlight.vectors;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertNotEquals;
import static org.junit.jupiter.api.Assertions.assertTrue;

import io.nightworks.lunarlight.cassette.Response;
import io.nightworks.lunarlight.cloudevents.Data;
import io.nightworks.lunarlight.cloudevents.Event;
import io.nightworks.lunarlight.cloudevents.Limits;
import io.nightworks.lunarlight.cloudevents.Message;
import io.nightworks.lunarlight.doctor.Check;
import io.nightworks.lunarlight.doctor.Status;
import io.nightworks.lunarlight.egress.Dial;
import io.nightworks.lunarlight.egress.Egress;
import io.nightworks.lunarlight.egress.Policy;
import io.nightworks.lunarlight.hls.EveryAddress;
import io.nightworks.lunarlight.hls.Playlist;
import io.nightworks.lunarlight.hls.ReadOptions;
import io.nightworks.lunarlight.http.ByteRange;
import io.nightworks.lunarlight.http.ContentRange;
import io.nightworks.lunarlight.http.Ranges;
import io.nightworks.lunarlight.locale.Range;
import io.nightworks.lunarlight.locale.Tag;
import io.nightworks.lunarlight.messageformat.Formatter;
import io.nightworks.lunarlight.messageformat.Input;
import io.nightworks.lunarlight.messageformat.MessageNumber;
import io.nightworks.lunarlight.messageformat.Syntax;
import io.nightworks.lunarlight.problem.Declared;
import io.nightworks.lunarlight.problem.Problem;
import io.nightworks.lunarlight.problem.Remedy;
import io.nightworks.lunarlight.problem.Step;
import io.nightworks.lunarlight.redact.Gate;
import io.nightworks.lunarlight.redact.Redactor;
import io.nightworks.lunarlight.redact.Rules;
import io.nightworks.lunarlight.redact.Shape;
import io.nightworks.lunarlight.schedule.Zone;
import io.nightworks.lunarlight.secret.Bound;
import io.nightworks.lunarlight.secret.Secret;
import io.nightworks.lunarlight.secret.SecretText;
import io.nightworks.lunarlight.statement.Options;
import io.nightworks.lunarlight.statement.Statements;
import io.nightworks.lunarlight.trace.Attributes;
import io.nightworks.lunarlight.trace.Counter;
import io.nightworks.lunarlight.trace.Histogram;
import io.nightworks.lunarlight.trace.Meter;
import io.nightworks.lunarlight.trace.Sent;
import io.nightworks.lunarlight.trace.SpanContext;
import io.nightworks.lunarlight.trace.Temporality;
import io.nightworks.lunarlight.trace.TraceState;
import io.nightworks.lunarlight.webhook.Headers;
import io.nightworks.lunarlight.webhook.Key;
import io.nightworks.lunarlight.webhook.Scheme;
import java.io.IOException;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Paths;
import java.time.Instant;
import java.time.ZoneOffset;
import java.util.Arrays;
import java.util.Collections;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;
import org.jspecify.annotations.Nullable;
import org.junit.jupiter.api.Test;

/**
 * What a value shows where it is printed, as a log does: enough to tell it by, and nothing of what
 * may be private in it. And which values are the same, for those that are compared.
 */
class PrintsTest {
    private static final String PRIVATE = "hunter2";

    private static void prints(String expected, Object value) {
        assertEquals(expected, value.toString());
    }

    /** Holds that two values read apart are one, and that {@code other} is another. */
    private static void same(Object one, Object again, Object other) {
        assertEquals(one, again);
        assertEquals(one.hashCode(), again.hashCode());
        assertNotEquals(one, other);
    }

    /** The same, of values whose hashes tell them apart, as a set of many asks. */
    private static void hashed(Object one, Object again, Object other) {
        same(one, again, other);
        assertNotEquals(one.hashCode(), other.hashCode());
    }

    private static byte[] bytes(String text) {
        return text.getBytes(StandardCharsets.UTF_8);
    }

    @Test
    void anAnswerPrintsHowLongItIs() {
        Response answered = Response.of(201).header("set-cookie", PRIVATE).body(bytes(PRIVATE));
        prints("201, 7 bytes", answered);
        prints("201, no body kept", answered.withoutBody());
    }

    @Test
    void anEventPrintsWhatItIsAndNothingItCarries() {
        Event event =
                Event.of("1", "/shop", "order.paid")
                        .subject(PRIVATE)
                        .extension("tenant", PRIVATE)
                        .data(Data.bytes(bytes(PRIVATE)))
                        .build();
        prints("Event(1, order.paid, extensions [tenant], Data(BYTES, 7 bytes))", event);
        Message message = Message.structured(event);
        prints("Message([content-type], " + message.body().length + " bytes)", message);
        Map<@Nullable String, List<String>> headers =
                Collections.singletonMap(
                        "content-type", Collections.singletonList(Message.EVENT_JSON));
        prints(
                "STRUCTURED [" + event + "]",
                Message.read(headers, message.body(), Limits.DEFAULT));
        byte[] batch = Message.batched(Collections.singletonList(event)).body();
        prints("[" + event + "]", Message.readEachOfBatch(batch, Limits.DEFAULT));
    }

    @Test
    void aCheckPrintsHowItCameOut() {
        prints("disk: warn", Check.of("disk", "Disk", Status.WARN, PRIVATE));
    }

    @Test
    void aConnectionPrintsWhereItGoes() {
        Dial dial = Dial.of("api.out-there", 443).tls().writes(Secret.of(PRIVATE));
        prints("api.out-there:443", dial);
        List<String> found = Collections.singletonList("192.88.99.10");
        try (Egress checked = new Egress(Policy.STANDARD);
                Egress unchecked =
                        new Egress(Policy.STANDARD.outward(Policy.Outward.NAMES_UNCHECKED))) {
            prints("api.out-there at [192.88.99.10]", checked.dialing(dial, host -> found));
            prints("api.out-there", unchecked.dialing(dial, host -> found));
        }
    }

    @Test
    void aPlaylistPrintsNoneOfItsAddresses() {
        byte[] written =
                bytes("#EXTM3U\n#EXT-X-STREAM-INF:BANDWIDTH=1\n# low\n" + PRIVATE + ".m3u8\n");
        Playlist playlist = Playlist.read(written, ReadOptions.NONE);
        prints("MULTIVARIANT playlist of 1 addresses", playlist);
        prints("[EXTM3U at line 1, EXT-X-STREAM-INF at line 2]", playlist.tags());
        prints("[VARIANT at line 4]", playlist.addresses());
        prints("[comment at line 3]", playlist.skipped());
        prints("1 addresses", EveryAddress.read(written, ReadOptions.NONE));
    }

    @Test
    void aRangePrintsItsEndsAndIsTheSameAsOneOfTheSameEnds() {
        ByteRange range = ByteRange.of(0, 9);
        prints("bytes {first=0, last=9}", range);
        hashed(range, Ranges.read("bytes=0-9").get(0), ByteRange.from(0));
        ContentRange part = Ranges.readContentRange("bytes 0-9/20");
        prints("bytes 0-9/20", part);
        hashed(
                part,
                Ranges.readContentRange("bytes 0-9/20"),
                Ranges.readContentRange("bytes 0-9/21"));
    }

    @Test
    void aLanguagePrintsAsItIsWritten() {
        Range range = Range.parse("*-BE");
        prints("*-BE", range);
        hashed(range, Range.parse("*-be"), Range.parse("nl"));
        hashed(Tag.parse("nl-NL"), Tag.parse("nl-nl"), Tag.parse("nl"));
    }

    @Test
    void whatIsSaidOfAMessagePrintsWhereItIs() {
        try (io.nightworks.lunarlight.messageformat.Message counted =
                        io.nightworks.lunarlight.messageformat.Message.parse(
                                "{n, plural, other {}}", Syntax.MF1);
                io.nightworks.lunarlight.messageformat.Message greeting =
                        io.nightworks.lunarlight.messageformat.Message.parse(
                                "Hello {name}", Syntax.MF1)) {
            prints("[missing_category of one at 0]", counted.check("en"));
            assertTrue(counted.arguments().get("n").toString().contains("number"));
            prints(
                    "Hello Ada",
                    Formatter.of("en").format(greeting, Collections.singletonMap("name", "Ada")));
        }
        prints("1 to 3", io.nightworks.lunarlight.messageformat.Range.of(1, 3));
        prints("a", Input.of("a").option("b", Input.of(PRIVATE)));
    }

    @Test
    void aNumberOfAMessagePrintsItsDigitsAndIsTheSameAsOneOfThoseDigits() {
        MessageNumber number = MessageNumber.parse("1.50");
        prints("1.50", number);
        hashed(number, MessageNumber.parse("1.50"), MessageNumber.parse("1.5"));
    }

    @Test
    void aProblemPrintsItsCodeAndWhatHappened() {
        Declared declared =
                Declared.of("SHOP_E0001", 503, "The shop is closed", "Read the hours.")
                        .index("https://shop.example/errors");
        prints("SHOP_E0001", declared);
        Problem problem =
                Problem.of(declared, "The shop is closed.", "Nothing is sold.", "Come back.")
                        .detail(PRIVATE);
        prints("SHOP_E0001: The shop is closed.", problem);
        prints("Remedy", Remedy.of(PRIVATE));
        prints("Step(not_reached)", Step.of(PRIVATE, Step.Came.NOT_REACHED));
        prints(
                "[SHOP_E0001: The shop is closed.]",
                Problem.folded(Collections.singletonList(problem)));
        prints(
                "[SHOP_E0001: The shop is closed. this happened 2 times]",
                Problem.folded(Arrays.asList(problem, problem)));
    }

    @Test
    void whatWasFoundInATextPrintsItsRuleAndNotTheValue() {
        Secret secret = Secret.of(PRIVATE);
        try (Redactor redactor = new Redactor(Rules.STANDARD.known(secret));
                Gate gate = new Gate(Collections.singletonList(secret))) {
            prints("[known on line 2]", redactor.scan("a\n" + PRIVATE));
            assertFalse(redactor.text("it is " + PRIVATE).toString().contains(PRIVATE));
            prints("nothing", gate.check("nothing"));
        }
        prints("Shape(shop)", Shape.segmentAfter("shop", "/shop/"));
    }

    @Test
    void aStretchPrintsItsEnds() {
        try (Zone zone = Zone.of(ZoneOffset.UTC)) {
            List<Instant> noon = Collections.singletonList(Instant.parse("2026-03-01T12:00:00Z"));
            prints(
                    "[2026-03-01T11:00:00Z to 2026-03-01T13:00:00Z]",
                    zone.quiet("11:00-13:00", noon));
        }
    }

    @Test
    void whatASecretIsBoundToPrintsAndTheSecretDoesNot() {
        Bound one = Bound.to("api.example");
        prints("bound to api.example", one);
        prints("bound to api.example, over plain http too", one.overPlain());
        prints("bound to no host", one.narrowed(Bound.to("cdn.example")));
        // Over plain http only where both say so.
        prints("bound to api.example", one.overPlain().narrowed(one));
        prints("bound to api.example", one.narrowed(one.overPlain()));
        prints(
                "bound to api.example, over plain http too",
                one.overPlain().narrowed(one.overPlain()));
        same(one, Bound.to("API.example"), one.overPlain());
        hashed(one, Bound.to("API.example"), Bound.to("cdn.example"));
        Secret secret = Secret.named("API_KEY", PRIVATE).boundTo(one);
        prints("[API_KEY, bound to api.example]", SecretText.of(secret).carried());
        prints(
                "[a secret bound to api.example]",
                SecretText.of(Secret.of(PRIVATE).boundTo(one)).carried());
    }

    @Test
    void aTextIsTheSameAsOneOfItsWordsAndItsHashTellsNothing() {
        SecretText text = SecretText.of("key=").and(Secret.of(PRIVATE));
        same(text, SecretText.of("key=" + PRIVATE), SecretText.of("key="));
        assertEquals(text.hashCode(), SecretText.of("another").hashCode());
    }

    @Test
    void aFileOfABankPrintsHowManyStatementsItHolds() throws IOException {
        Statements balanced = statements("mt940/swift-envelope.mt940");
        prints("2 statements of mt940", balanced);
        prints("[BALANCED, BALANCED]", balanced.checks());
        prints(
                "[UNCHECKED, no_closing]",
                statements("mt940/closing-unreadable.mt940").checks());
    }

    private static Statements statements(String file) throws IOException {
        byte[] written =
                Files.readAllBytes(
                        Paths.get(System.getProperty("lunarlight.vectors"), "statement", file));
        return Statements.read(written, Options.of(2026));
    }

    @Test
    void whatIsTracedPrintsItsNamesAndNotItsValues() {
        String parent = "00-4bf92f3577b34da6a3ce929d0e0e4736-00f067aa0ba902b7-01";
        prints(parent, SpanContext.parse(parent));
        prints("[user, tries]", Attributes.NONE.with("user", PRIVATE).with("tries", 2));
        prints("Sent(200, 7 bytes)", new Sent(200, Collections.emptyMap(), bytes(PRIVATE)));
        prints("error", io.nightworks.lunarlight.trace.Status.error(PRIVATE));
        TraceState state = TraceState.parse("shop=" + PRIVATE);
        prints("[shop]", state);
        hashed(state, TraceState.parse("shop=" + PRIVATE), TraceState.parse("shop=open"));
        try (Redactor redactor = new Redactor(Rules.STANDARD);
                Meter meter =
                        new Meter(
                                "shop",
                                redactor,
                                Temporality.DELTA,
                                io.nightworks.lunarlight.trace.Options.STANDARD);
                Counter counter = meter.counter("sales", "", "");
                Histogram histogram = meter.histogram("took", "", "ms")) {
            prints("Counter(sales)", counter);
            prints("Histogram(took)", histogram);
        }
    }

    @Test
    void aDeliveryPrintsItsNamesAndNeitherItsValuesNorItsKey() {
        Map<@Nullable String, List<String>> received = new LinkedHashMap<>();
        received.put(null, Collections.singletonList("HTTP/1.1 200 OK"));
        received.put("X-Token", Arrays.asList(PRIVATE, PRIVATE));
        prints("[X-Token, X-Token]", Headers.of(received));
        prints("[REDACTED]", Key.of(Secret.of(PRIVATE)).id("one"));
        prints("github", Scheme.of("github"));
    }
}
