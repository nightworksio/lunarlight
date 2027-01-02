package io.nightworks.lunarlight.vectors;

import static org.junit.jupiter.api.Assertions.assertArrayEquals;
import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertTrue;

import io.nightworks.lunarlight.Unanswered;
import io.nightworks.lunarlight.cloudevents.Message;
import io.nightworks.lunarlight.cloudevents.Mode;
import io.nightworks.lunarlight.doctor.Report;
import io.nightworks.lunarlight.doctor.Status;
import io.nightworks.lunarlight.egress.Policy;
import io.nightworks.lunarlight.hls.Address;
import io.nightworks.lunarlight.hls.Playlist;
import io.nightworks.lunarlight.internal.Json;
import io.nightworks.lunarlight.internal.Word;
import io.nightworks.lunarlight.messageformat.FunctionException;
import io.nightworks.lunarlight.openid.IdToken;
import io.nightworks.lunarlight.redact.Redactor;
import io.nightworks.lunarlight.redact.Shape;
import io.nightworks.lunarlight.schedule.Interval;
import io.nightworks.lunarlight.secret.Secret;
import io.nightworks.lunarlight.trace.Encoding;
import io.nightworks.lunarlight.trace.Histogram;
import io.nightworks.lunarlight.trace.Meter;
import io.nightworks.lunarlight.trace.Options;
import io.nightworks.lunarlight.trace.Severity;
import io.nightworks.lunarlight.trace.Signal;
import io.nightworks.lunarlight.trace.SpanKind;
import io.nightworks.lunarlight.trace.Temporality;
import io.nightworks.lunarlight.trace.TraceState;
import io.nightworks.lunarlight.webhook.Delivery;
import java.io.IOException;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Paths;
import java.util.ArrayList;
import java.util.Collection;
import java.util.List;
import java.util.Map;
import java.util.TreeSet;
import org.jspecify.annotations.Nullable;
import org.junit.jupiter.api.Test;

/** The constants and the words of each package are its crate's, as {@code tables.json} has them. */
class TablesTest {
    private static Map<String, @Nullable Object> tables(String crate) throws IOException {
        String path = "lunarlight-" + crate + "/tables.json";
        byte[] written =
                Files.readAllBytes(Paths.get(System.getProperty("lunarlight.crates"), path));
        return Json.object(Json.read(new String(written, StandardCharsets.UTF_8)));
    }

    /** Holds that {@code expected}, a list or the names of an object, are the words of a type. */
    private static void words(@Nullable Object expected, Enum<?>... constants) {
        Collection<String> names =
                expected instanceof Map ? Json.object(expected).keySet() : Json.texts(expected);
        TreeSet<String> words = new TreeSet<>();
        for (Enum<?> constant : constants) {
            words.add(Word.of(constant));
        }
        assertEquals(new TreeSet<>(names), words);
    }

    private static double[] fractions(@Nullable Object listed) {
        return Json.list(listed).stream()
                .mapToDouble(item -> ((Number) item).doubleValue())
                .toArray();
    }

    @Test
    void whatIsTracedIsNamedAsTheCrateNamesIt() throws IOException {
        Map<String, @Nullable Object> tables = tables("trace");
        assertEquals(tables.get("MOST_MEMBERS"), (long) TraceState.MOST_MEMBERS);
        assertEquals(tables.get("OVERFLOW"), Meter.OVERFLOW);
        assertEquals(Json.object(tables.get("LIMITS")).get("batch"), (long) Options.DEFAULT_BATCH);
        assertArrayEquals(fractions(tables.get("DEFAULT_BOUNDS")), Histogram.defaultBounds());
        assertArrayEquals(fractions(tables.get("SECONDS_BOUNDS")), Histogram.secondsBounds());
        words(tables.get("KINDS"), SpanKind.values());
        words(tables.get("SEVERITIES"), Severity.values());
        words(tables.get("SIGNALS"), Signal.values());
        words(tables.get("ENCODINGS"), Encoding.values());
        words(tables.get("TEMPORALITIES"), Temporality.values());
    }

    @Test
    void theWaysARequestGoesUnansweredAreTheCrates() throws IOException {
        List<String> ways = new ArrayList<>(Json.texts(tables("cassette").get("FAILURES")));
        // The crate records no request that no client sends.
        ways.add("unsendable");
        words(ways, Unanswered.values());
    }

    @Test
    void theWordsOfTheOthersAreTheirCrates() throws IOException {
        words(
                tables("messageformat").get("FUNCTION_ERROR_KINDS"),
                FunctionException.Kind.values());
        words(tables("egress").get("OUTWARD"), Policy.Outward.values());
        words(tables("egress").get("SPECIAL_USE"), Policy.SpecialUse.values());
        words(tables("hls").get("PLAYLIST_KINDS"), Playlist.Kind.values());
        words(tables("hls").get("ROLES"), Address.Role.values());
        words(tables("doctor").get("STATUSES"), Status.values());
        words(tables("cloudevents").get("MODES"), Mode.values());
    }

    @Test
    void theBoundsOfTheOthersAreTheirCrates() throws IOException {
        assertEquals(tables("secret").get("REDACTED"), Secret.REDACTED);
        assertEquals(tables("redact").get("LONGEST_LINE"), (long) Redactor.LONGEST_LINE);
        assertEquals(tables("schedule").get("MOST_MINUTES"), (long) Interval.MOST_MINUTES);
        assertEquals(tables("webhook").get("MOST_SIGNATURES"), (long) Delivery.MOST_SIGNATURES);
        assertEquals(tables("doctor").get("STEP_SUMMARY"), (long) Report.STEP_SUMMARY);
        assertEquals(tables("cloudevents").get("EVENT_JSON"), Message.EVENT_JSON);
        assertEquals(tables("cloudevents").get("BATCH_JSON"), Message.BATCH_JSON);
    }

    /** A list that adds to them would otherwise leave out what ships, and show what that takes. */
    @Test
    void theShapesThatShipAreTheCratesInItsOrder() throws IOException {
        List<String> names = new ArrayList<>();
        for (Object shape : Json.list(tables("redact").get("SHAPES"))) {
            names.add(Json.text(Json.list(shape).get(0)));
        }
        assertFalse(names.isEmpty());
        List<String> ships = new ArrayList<>();
        Shape.standard().forEach(shape -> ships.add(shape.name()));
        assertEquals(names, ships);
    }

    @Test
    void aTokenIsCheckedWithTheAlgorithmsOfItsCrate() throws IOException {
        List<String> algorithms = Json.texts(tables("openid").get("ALGORITHMS"));
        assertFalse(algorithms.isEmpty());
        for (String name : algorithms) {
            assertTrue(IdToken.isAlgorithm(name), name);
        }
        assertFalse(IdToken.isAlgorithm("HS256"));
        assertFalse(IdToken.isAlgorithm("none"));
    }
}
