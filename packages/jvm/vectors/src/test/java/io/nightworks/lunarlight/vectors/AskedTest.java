package io.nightworks.lunarlight.vectors;

import static org.junit.jupiter.api.Assertions.assertArrayEquals;
import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertNotEquals;
import static org.junit.jupiter.api.Assertions.assertNull;
import static org.junit.jupiter.api.Assertions.assertThrows;
import static org.junit.jupiter.api.Assertions.assertTrue;

import io.nightworks.lunarlight.LunarlightException;
import io.nightworks.lunarlight.cassette.Cassette;
import io.nightworks.lunarlight.cassette.Recorder;
import io.nightworks.lunarlight.cassette.Recording;
import io.nightworks.lunarlight.cassette.Request;
import io.nightworks.lunarlight.cassette.Response;
import io.nightworks.lunarlight.cassette.Scrub;
import io.nightworks.lunarlight.doctor.Check;
import io.nightworks.lunarlight.doctor.Report;
import io.nightworks.lunarlight.doctor.Status;
import io.nightworks.lunarlight.http.ByteRange;
import io.nightworks.lunarlight.http.Ranges;
import io.nightworks.lunarlight.internal.Json;
import io.nightworks.lunarlight.locale.AcceptLanguage;
import io.nightworks.lunarlight.locale.Range;
import io.nightworks.lunarlight.locale.Spelled;
import io.nightworks.lunarlight.locale.Spelling;
import io.nightworks.lunarlight.locale.Tag;
import io.nightworks.lunarlight.messageformat.Formatter;
import io.nightworks.lunarlight.messageformat.Input;
import io.nightworks.lunarlight.messageformat.Message;
import io.nightworks.lunarlight.messageformat.MessageFunction;
import io.nightworks.lunarlight.messageformat.PluralForms;
import io.nightworks.lunarlight.messageformat.PluralRules;
import io.nightworks.lunarlight.messageformat.Resolved;
import io.nightworks.lunarlight.messageformat.Syntax;
import io.nightworks.lunarlight.openid.Jwks;
import io.nightworks.lunarlight.redact.Gate;
import io.nightworks.lunarlight.redact.Keys;
import io.nightworks.lunarlight.redact.Learned;
import io.nightworks.lunarlight.redact.Rules;
import io.nightworks.lunarlight.redact.Shape;
import io.nightworks.lunarlight.secret.Carried;
import io.nightworks.lunarlight.secret.Misdirected;
import io.nightworks.lunarlight.secret.Secret;
import io.nightworks.lunarlight.secret.SecretHeader;
import io.nightworks.lunarlight.secret.SecretText;
import io.nightworks.lunarlight.statement.Statements;
import io.nightworks.lunarlight.webhook.Delivery;
import io.nightworks.lunarlight.webhook.Headers;
import io.nightworks.lunarlight.webhook.Key;
import io.nightworks.lunarlight.webhook.PushedToken;
import io.nightworks.lunarlight.webhook.Scheme;
import io.nightworks.lunarlight.webhook.Signing;
import io.nightworks.lunarlight.webhook.Verified;
import java.io.IOException;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Paths;
import java.time.Clock;
import java.time.Instant;
import java.time.ZoneOffset;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.Collection;
import java.util.Collections;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;
import org.jspecify.annotations.Nullable;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.function.Executable;

/** What a caller of a package may ask beside what its vectors do. */
class AskedTest {
    private static final Instant NOW = Instant.parse("2027-01-15T08:00:00Z");
    private static final Clock CLOCK = Clock.fixed(NOW, ZoneOffset.UTC);

    private static void refused(String kind, Executable call) {
        assertEquals(kind, assertThrows(LunarlightException.class, call).kind());
    }

    private static byte[] bytes(String text) {
        return text.getBytes(StandardCharsets.UTF_8);
    }

    private static String recorded(Recording recording, Response answer) throws IOException {
        Request asked = Request.of("GET", SecretText.of("https://api.example/a"));
        try (Recorder recorder = new Recorder(request -> answer, recording)) {
            recorder.send(asked);
            try (Cassette cassette = recorder.cassette()) {
                return cassette.written();
            }
        }
    }

    @Test
    void aRequestSaysWhatItSendsAndHandsOutACopyOfItsBody() {
        Request request =
                Request.of("POST", SecretText.of("https://api.example/a")).body(bytes("a body"));
        assertEquals("POST", request.method());
        request.body()[0] = 0;
        assertArrayEquals(bytes("a body"), request.body());
        assertFalse(request.isSealed());
        assertTrue(request.sealed().isSealed());
    }

    @Test
    void aMethodNoClientSendsIsRefusedAndReachesNoClient() {
        Request request = Request.of("BREW", SecretText.of("https://api.example/a"));
        List<Request> sent = new ArrayList<>();
        try (Recorder recorder =
                new Recorder(
                        asked -> {
                            sent.add(asked);
                            return Response.of(200);
                        },
                        Recording.STANDARD)) {
            refused(LunarlightException.REQUEST, () -> recorder.send(request));
        }
        assertEquals(Collections.emptyList(), sent);
    }

    @Test
    void aRecordingTakesOutTheKeysItIsToldAndKeepsAHeaderItIsToldToShow() throws IOException {
        Response named =
                Response.of(200)
                        .header("content-type", "application/json")
                        .body(bytes("{\"nickname\":\"Ada-of-the-shop\"}"));
        assertTrue(recorded(Recording.STANDARD, named).contains("Ada-of-the-shop"));
        Scrub keys = Scrub.STANDARD.keys(Keys.CREDENTIALS.named("nickname"));
        assertFalse(recorded(Recording.STANDARD.scrub(keys), named).contains("Ada-of-the-shop"));

        Response signed = Response.of(200).header("x-hub-signature", "sha1=of-the-shop");
        Scrub kept = Scrub.STANDARD.keeping("x-hub-signature");
        assertFalse(recorded(Recording.STANDARD.scrub(kept), signed).contains("of-the-shop"));
        Scrub shown = kept.showing("x-hub-signature");
        assertTrue(recorded(Recording.STANDARD.scrub(shown), signed).contains("of-the-shop"));
    }

    @Test
    void aReportEndsAProcessByItsWorstCheck() {
        Check holds = Check.of("disk", "Disk", Status.OK, "There is room.");
        Check worth = Check.of("clock", "Clock", Status.WARN, "It is a second off.");
        Check fails = Check.of("queue", "Queue", Status.FAIL, "It is full.");
        ends(Status.SKIP, 0);
        ends(Status.OK, 0, holds);
        ends(Status.WARN, 3, holds, worth);
        ends(Status.FAIL, 255, worth, fails, holds);
        try (Report report = Report.of("shop", Collections.singletonList(holds))) {
            for (int[] codes : new int[][] {{256, 1}, {1, 256}, {-1, 1}, {1, -1}}) {
                refused(
                        LunarlightException.REQUEST, () -> report.exitCode(codes[0], codes[1]));
            }
            // Either is any number from 0 on.
            assertEquals(0, report.exitCode(0, 0));
            assertEquals(0, report.exitCode(1, 2));
        }
    }

    private static void ends(Status status, int code, Check... checks) {
        try (Report report = Report.of("shop", Arrays.asList(checks))) {
            assertEquals(status, report.status());
            assertEquals(code, report.exitCode(3, 255));
        }
    }

    @Test
    void theLastBytesAreAskedForByHowMany() {
        ByteRange last = ByteRange.last(500);
        assertEquals("bytes=-500", Ranges.write(last));
        assertEquals(500L, last.suffixLength());
        assertNull(last.first());
        assertNull(last.last());
    }

    @Test
    void aLanguageIsReadFromTextAsItIsFromBytes() {
        String header = "nl-BE,nl;q=0.9,en;q=0";
        AcceptLanguage asked = AcceptLanguage.read(header);
        assertEquals(Arrays.asList(Range.parse("nl-BE"), Range.parse("nl")), asked.ranges());
        assertEquals(Collections.singletonList(Range.parse("en")), asked.refused());
        Spelled spelled = Spelled.read("pt-rBR");
        assertEquals(Tag.parse("pt-BR"), spelled.tag());
        assertEquals(Spelling.ANDROID, spelled.spelling());
    }

    @Test
    void aRangeMatchesItsTagAndWhatIsMoreSpecific() {
        Range dutch = Range.of(Tag.parse("nl"));
        assertEquals(Range.parse("nl"), dutch);
        assertTrue(dutch.matches(Tag.parse("nl")));
        assertTrue(dutch.matches(Tag.parse("nl-BE")));
        assertFalse(dutch.matches(Tag.parse("en")));
        assertFalse(Range.of(Tag.parse("nl-BE")).matches(Tag.parse("nl")));
    }

    @Test
    void aFunctionIsToldForWhomItWritesAndWhichOptionsAreVariables() {
        List<MessageFunction.Call> calls = new ArrayList<>();
        Formatter formatter =
                Formatter.of("nl")
                        .isolate(false)
                        .function(
                                "shop:price",
                                call -> {
                                    calls.add(call);
                                    return Resolved.text("3 euro");
                                });
        Map<String, Object> arguments = new LinkedHashMap<>();
        arguments.put("n", 3);
        arguments.put("c", "EUR");
        try (Message message =
                Message.parse("Dat is {$n :shop:price currency=$c tax=low}.", Syntax.MF2)) {
            assertEquals("Dat is 3 euro.", formatter.format(message, arguments).text());
        }
        assertEquals(1, calls.size());
        assertEquals("nl", calls.get(0).locale());
        assertEquals(Collections.singletonList("currency"), calls.get(0).variable());
        assertEquals("low", calls.get(0).options().get("tax").value());
    }

    @Test
    void aFunctionThatSelectsNothingSaysSoWhereItIsAskedTo() {
        MessageFunction writes = call -> Resolved.text("a");
        List<String> keys = Collections.singletonList("a");
        refused(LunarlightException.REQUEST, () -> writes.select(Input.of("a"), keys, "en"));
    }

    @Test
    void whatNoMessageTakesIsRefusedWithoutItsValue() {
        for (Object none :
                new Object[] {
                    Double.NaN,
                    Float.POSITIVE_INFINITY,
                    Collections.singletonList(7),
                    NOW
                }) {
            LunarlightException refused =
                    assertThrows(LunarlightException.class, () -> Input.of(none));
            assertEquals(LunarlightException.REQUEST, refused.kind());
            assertFalse(refused.toString().contains(none.toString()), refused.toString());
        }
        assertEquals(1.5, Input.of(1.5).value());
    }

    @Test
    void theFormsOfACatalogueAreCountedAndChosen() {
        try (PluralForms forms = PluralForms.parse("nplurals=2; plural=(n != 1);")) {
            assertEquals(2, forms.count());
            assertEquals(0, forms.form(1));
            assertEquals(1, forms.form(2));
            refused("not_a_count", () -> forms.form(-1));
        }
        try (PluralRules rules = PluralRules.cardinal("en")) {
            Map<String, String> categories = rules.categories();
            assertEquals(Arrays.asList("one", "other"), new ArrayList<>(categories.keySet()));
            assertNotEquals("", categories.get("one"));
        }
    }

    @Test
    void aGateFindsWhatWasLearnedBeforeItWasMade() {
        Secret secret = Secret.of("tulip-window-9");
        try (Learned learned = Learned.of(6, Rules.STANDARD).clock(CLOCK).build()) {
            try (Gate before = learned.gate()) {
                assertFalse(before.finds(bytes("a tulip-window-9")));
            }
            learned.keep(secret);
            try (Gate after = learned.gate()) {
                assertTrue(after.finds(bytes("a tulip-window-9")));
            }
        }
        assertEquals("shop", Shape.segmentAfter("shop", "/shop/").name());
    }

    @Test
    void whatCarriesASecretKnowsWhereItMayGoWithoutIt() {
        Carried carried = Secret.named("API_KEY", "hunter2").onlyTo("api.example").carried();
        assertEquals("API_KEY", carried.name());
        assertNull(carried.misdirected("api.example", true));
        Misdirected refused = carried.misdirected("cdn.example", true);
        assertEquals(Misdirected.Kind.UNLISTED, refused.kind());
        assertEquals("API_KEY", refused.secret());
        assertEquals("cdn.example", refused.host());
        assertEquals(
                Misdirected.Kind.PLAIN, carried.misdirected("api.example", false).kind());
    }

    @Test
    void aHeaderOfAStandInPrintsAsOneOfTheSecretDoes() {
        Secret stands = Secret.standIn("API_KEY");
        assertEquals("API_KEY", stands.name());
        for (String before : new String[] {"", "Bearer "}) {
            SecretText real = SecretText.of(before).and(Secret.named("API_KEY", "hunter2"));
            assertEquals(
                    SecretHeader.of("Authorization", real).toString(),
                    SecretHeader.of("Authorization", SecretText.of(before).and(stands))
                            .toString());
        }
    }

    @Test
    void everyFormatOfABankHasItsName() {
        List<String> formats = Statements.formats();
        assertTrue(formats.containsAll(Arrays.asList("camt053", "mt940", "coda")));
        for (String name : formats) {
            assertEquals(name, Statements.format(name));
        }
        refused(LunarlightException.REQUEST, () -> Statements.format("parchment"));
    }

    @Test
    void everyVendorOfTheCatalogueHasItsScheme() {
        List<String> vendors = Scheme.vendors();
        assertTrue(vendors.containsAll(Arrays.asList("github", "standard_webhooks")));
        for (String name : vendors) {
            assertEquals(name, Scheme.of(name).toString());
        }
    }

    @Test
    void aDeliverySaysWhoseItIsAndHowItWasProved() {
        Scheme github = Scheme.of("github");
        Key key = Key.of(Secret.of("hunter2"));
        byte[] body = bytes("{}");
        Headers headers = Headers.NONE;
        for (Map.Entry<String, String> header :
                Signing.of(github, key, body, NOW).headers().entrySet()) {
            headers = headers.and(header.getKey(), header.getValue());
        }
        try (Verified verified =
                Delivery.of(github, headers, body).key(key).clock(CLOCK).verify()) {
            assertEquals("github, SIGNED", verified.toString());
        }
    }

    @Test
    void aPushedTokenIsTakenOfTheIssuersThatAreNamedAlone() throws IOException {
        byte[] written =
                Files.readAllBytes(
                        Paths.get(
                                System.getProperty("lunarlight.vectors"),
                                "webhook/google-pubsub/accepted.json"));
        String text = new String(written, StandardCharsets.UTF_8).replace("<>", "");
        Map<String, @Nullable Object> given =
                Json.object(Json.object(Json.read(text)).get("input"));
        Map<String, @Nullable Object> held = Json.object(given.get("openid"));
        Headers headers = Headers.NONE;
        for (List<String> header : Json.each(given.get("headers"), Json::pair)) {
            headers = headers.and(header.get(0), header.get(1));
        }
        Jwks jwks = Jwks.read(Json.write(held.get("jwks")));
        Collection<String> google = Collections.singletonList("https://accounts.google.com");
        try (Verified verified = pushed(headers, jwks, held, google)) {
            assertEquals(Verified.Proof.PRESENTED, verified.proof());
        }
        Headers sent = headers;
        refused(
                "wrong_issuer",
                () ->
                        pushed(
                                sent,
                                jwks,
                                held,
                                Collections.singletonList("https://id.example")));
    }

    private static Verified pushed(
            Headers headers,
            Jwks jwks,
            Map<String, @Nullable Object> held,
            Collection<String> issuers) {
        return PushedToken.verify(
                headers,
                jwks,
                Json.text(held.get("audience")),
                Json.text(held.get("email")),
                issuers,
                CLOCK);
    }
}
