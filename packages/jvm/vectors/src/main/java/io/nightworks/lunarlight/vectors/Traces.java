package io.nightworks.lunarlight.vectors;

import io.nightworks.lunarlight.internal.Json;
import io.nightworks.lunarlight.internal.Word;
import io.nightworks.lunarlight.redact.Redactor;
import io.nightworks.lunarlight.redact.Rules;
import io.nightworks.lunarlight.secret.Secret;
import io.nightworks.lunarlight.secret.SecretText;
import io.nightworks.lunarlight.trace.Attributes;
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
import io.nightworks.lunarlight.trace.Status;
import io.nightworks.lunarlight.trace.Temporality;
import io.nightworks.lunarlight.trace.TraceState;
import io.nightworks.lunarlight.trace.Tracer;
import io.nightworks.lunarlight.vectors.Vectors.Case;
import java.nio.charset.StandardCharsets;
import java.time.Clock;
import java.time.Instant;
import java.time.ZoneId;
import java.time.ZoneOffset;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.Collections;
import java.util.HashMap;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;
import java.util.Random;
import org.jspecify.annotations.Nullable;

/** What {@code trace} answers its vectors, each text through a redactor of the rules that ship. */
final class Traces {
    private static final String COLLECTOR = "https://collector.example/v1/";

    /** The time it is set to. */
    private static final class SetClock extends Clock {
        private Instant now = Instant.EPOCH;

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

        /** Every instant of the vectors is a whole millisecond, written in nanoseconds. */
        private void set(@Nullable Object nanos) {
            now = Instant.ofEpochMilli(Long.parseLong(Json.text(nanos)) / 1_000_000);
        }
    }

    /** The ids a vector gives the next span: its trace's first, where it begins one. */
    private static final class SetRandom extends Random {
        private static final long serialVersionUID = 1L;

        private String digits = "";

        @Override
        public void nextBytes(byte[] bytes) {
            Arrays.fill(bytes, (byte) 1);
            for (int at = 0; at < digits.length() / 2; at++) {
                bytes[at] = (byte) Integer.parseInt(digits.substring(2 * at, 2 * at + 2), 16);
            }
        }
    }

    private final Case one;
    private final Map<String, @Nullable Object> input;
    private final SetClock clock = new SetClock();
    private final SetRandom random = new SetRandom();
    private final Redactor redactor;
    private final Endpoint endpoint;
    private final Options options = Options.STANDARD.clock(clock).random(random);

    private Traces(Case one, Redactor redactor) {
        this.one = one;
        this.input = one.input;
        this.redactor = redactor;
        SecretText url = SecretText.of(COLLECTOR);
        endpoint = protobuf() ? Endpoint.protobuf(url) : Endpoint.json(url);
    }

    static int all(Vectors vectors) {
        try (Redactor redactor = new Redactor(Rules.STANDARD)) {
            return vectors.answer("trace", "", one -> answer(one, redactor));
        }
    }

    private static Object answer(Case one, Redactor redactor) {
        switch (one.part(0)) {
            case "traceparent":
                return Vectors.told(() -> parent(one.text("traceparent")));
            case "tracestate":
                return Vectors.told(() -> state(Json.texts(one.input.get("tracestate"))));
            case "context":
                return Vectors.told(() -> received(one));
            case "endpoint":
                return Vectors.told(() -> made(one));
            default:
                Traces traces = new Traces(one, redactor);
                try {
                    return Vectors.told(traces::kept);
                } finally {
                    traces.endpoint.close();
                }
        }
    }

    private @Nullable Object kept() {
        switch (one.part(0)) {
            case "traces":
                return traces();
            case "metrics":
                return metrics();
            case "logs":
                return logs();
            case "answers":
                return settled();
            default:
                throw new IllegalArgumentException(one.name + " is no kind of case");
        }
    }

    private static Object parent(String traceparent) {
        SpanContext read = SpanContext.parse(traceparent);
        Map<String, @Nullable Object> shown = shown(read);
        shown.put("written", read.traceparent());
        return shown;
    }

    private static Map<String, @Nullable Object> shown(SpanContext context) {
        Map<String, @Nullable Object> shown = Vectors.field("trace_id", context.traceId());
        shown.put("parent_id", context.spanId());
        shown.put("sampled", context.sampled());
        return shown;
    }

    private static Object state(List<String> values) {
        TraceState read = TraceState.parse(values.toArray(new String[0]));
        Map<String, @Nullable Object> shown = Vectors.field("members", members(read));
        shown.put("written", read.header());
        return shown;
    }

    private static List<Object> members(TraceState state) {
        List<Object> members = new ArrayList<>();
        state.members().forEach((key, value) -> members.add(Arrays.asList(key, value)));
        return members;
    }

    private static Object made(Case one) {
        SecretText url =
                SecretText.of(Vectors.bound(one.text("url"), one.input.get("url_bound")));
        Map<String, Secret> headers =
                Collections.singletonMap(
                        "authorization", Vectors.bound("hunter2", one.input.get("key_bound")));
        try (Endpoint endpoint = endpoint(one, url, headers)) {
            return Vectors.field("host", endpoint.host());
        }
    }

    private static Endpoint endpoint(Case one, SecretText url, Map<String, Secret> headers) {
        switch (Word.read(Encoding.values(), one.input.get("encoding"))) {
            case JSON:
                return Endpoint.json(url, headers);
            case PROTOBUF:
                return Endpoint.protobuf(url, headers);
            default:
                Signal signal = Word.read(Signal.values(), one.input.get("signal"));
                return Endpoint.grpc(url, signal, headers);
        }
    }

    private static @Nullable Object received(Case one) {
        Map<@Nullable String, List<String>> headers = new LinkedHashMap<>();
        for (List<String> header : Json.each(one.input.get("headers"), Json::pair)) {
            headers.computeIfAbsent(header.get(0), name -> new ArrayList<>()).add(header.get(1));
        }
        SpanContext received = SpanContext.received(headers);
        if (received == null) {
            return null;
        }
        Map<String, @Nullable Object> shown = shown(received);
        shown.put("tracestate", members(received.state()));
        return shown;
    }

    private boolean protobuf() {
        return one.name.contains("/protobuf/");
    }

    /** What an export carries, as a vector writes it. */
    private @Nullable Object carried(@Nullable Export export) {
        if (export == null) {
            return null;
        }
        if (!protobuf()) {
            return Json.read(new String(export.body(), StandardCharsets.UTF_8));
        }
        StringBuilder digits = new StringBuilder();
        for (byte each : export.body()) {
            digits.append(String.format("%02x", each));
        }
        return digits.toString();
    }

    private static Attributes attributes(@Nullable Object given) {
        Attributes attributes = Attributes.NONE;
        if (given == null) {
            return attributes;
        }
        for (Object item : Json.list(given)) {
            Map<String, @Nullable Object> written = Json.object(item);
            String key = Json.text(written.get("key"));
            for (Map.Entry<String, @Nullable Object> said : written.entrySet()) {
                if (!said.getKey().equals("key")) {
                    attributes = with(attributes, key, said.getKey(), said.getValue());
                }
            }
        }
        return attributes;
    }

    private static Attributes with(
            Attributes attributes, String key, String kind, @Nullable Object value) {
        switch (kind) {
            case "text":
                return attributes.with(key, Json.text(value));
            case "int":
                return attributes.with(key, number(value).longValue());
            case "bool":
                return attributes.with(key, Json.flag(value));
            case "double":
                return attributes.with(key, number(value).doubleValue());
            case "texts":
                return attributes.withTexts(key, Json.texts(value));
            case "ints":
                List<Number> wholes = Json.each(value, Traces::number);
                return attributes.withWholes(
                        key, wholes.stream().mapToLong(Number::longValue).toArray());
            case "bools":
                List<Boolean> listed = Json.each(value, Json::flag);
                boolean[] flags = new boolean[listed.size()];
                for (int at = 0; at < flags.length; at++) {
                    flags[at] = listed.get(at);
                }
                return attributes.withFlags(key, flags);
            case "doubles":
                return attributes.withFractions(key, fractions(value));
            default:
                throw new IllegalArgumentException(kind + " is no kind of attribute");
        }
    }

    private static Number number(@Nullable Object value) {
        if (value instanceof Number) {
            return (Number) value;
        }
        throw new IllegalArgumentException("what is said is no number");
    }

    private static double[] fractions(@Nullable Object listed) {
        List<Number> each = Json.each(listed, Traces::number);
        return each.stream().mapToDouble(Number::doubleValue).toArray();
    }

    private static SpanContext context(Map<String, @Nullable Object> given) {
        SpanContext context = SpanContext.parse(Json.text(given.get("traceparent")));
        String state = Vectors.textOrNone(given.get("tracestate"));
        return state == null ? context : context.state(TraceState.parse(state));
    }

    private @Nullable Object traces() {
        Options described = options.resource(attributes(input.get("resource")));
        Object bytes = input.get("bytes");
        described = bytes == null ? described : described.bytes(Json.whole(bytes));
        try (Tracer tracer = new Tracer(one.text("service"), endpoint, redactor, described)) {
            List<SpanContext> begun = new ArrayList<>();
            for (Object item : Json.list(input.get("spans"))) {
                Map<String, @Nullable Object> span = Json.object(item);
                String trace = Vectors.textOrNone(span.get("trace_id"));
                boolean first = span.get("parent") == null && trace != null;
                random.digits = (first ? trace : "") + Json.text(span.get("span_id"));
                begun.add(span(tracer, span, parent(span, begun)));
            }
            return carried(tracer.take());
        }
    }

    private static @Nullable SpanContext parent(
            Map<String, @Nullable Object> span, List<SpanContext> begun) {
        if (span.get("parent") == null) {
            return null;
        }
        Map<String, @Nullable Object> parent = Json.object(span.get("parent"));
        Object place = parent.get("span");
        return place == null ? context(parent) : begun.get(Json.count(place));
    }

    private SpanContext span(
            Tracer tracer, Map<String, @Nullable Object> given, @Nullable SpanContext parent) {
        clock.set(given.get("start"));
        SpanKind kind = Word.read(SpanKind.values(), given.get("kind"));
        try (Span span = tracer.begin(Json.text(given.get("name")), kind, parent)) {
            span.set(attributes(given.get("attributes")));
            Object status = given.get("status");
            if (status instanceof Map) {
                span.status(Status.error(Json.text(Json.object(status).get("error"))));
            } else if (status != null) {
                span.status(status.equals("ok") ? Status.OK : Status.UNSET);
            }
            clock.set(given.get("end"));
            return span.context();
        }
    }

    private Object metrics() {
        clock.set(input.get("start"));
        Object series = input.get("series");
        Options limited = series == null ? options : options.series(Json.count(series));
        Temporality temporality = Word.read(Temporality.values(), input.get("temporality"));
        try (Meter meter = new Meter(one.text("service"), redactor, temporality, limited)) {
            Map<String, Histogram> histograms = new HashMap<>();
            for (Object item : Json.list(input.get("instruments"))) {
                instrument(meter, Json.object(item), histograms);
            }
            List<@Nullable Object> taken = new ArrayList<>();
            for (Object item : Json.list(input.get("steps"))) {
                Map<String, @Nullable Object> step = Json.object(item);
                if (step.get("record") != null) {
                    for (Object measured : Json.list(step.get("record"))) {
                        measure(meter, Json.object(measured), histograms);
                    }
                }
                clock.set(step.get("time"));
                taken.add(
                        one.name.contains("/prometheus/")
                                ? meter.prometheus()
                                : carried(meter.take(endpoint)));
            }
            return taken;
        }
    }

    private static String said(Map<String, @Nullable Object> given, String name) {
        String said = Vectors.textOrNone(given.get(name));
        return said == null ? "" : said;
    }

    private static void instrument(
            Meter meter, Map<String, @Nullable Object> given, Map<String, Histogram> histograms) {
        String name = Json.text(given.get("name"));
        String description = said(given, "description");
        String unit = said(given, "unit");
        if (said(given, "kind").equals("counter")) {
            meter.counter(name, description, unit);
        } else if (given.get("bounds") == null) {
            histograms.put(name, meter.histogram(name, description, unit));
        } else {
            double[] bounds = fractions(given.get("bounds"));
            histograms.put(name, meter.histogram(name, description, unit, bounds));
        }
    }

    private static void measure(
            Meter meter, Map<String, @Nullable Object> given, Map<String, Histogram> histograms) {
        String name = Json.text(given.get("instrument"));
        Attributes attributes = attributes(given.get("attributes"));
        Number value = number(given.get("value"));
        Histogram histogram = histograms.get(name);
        if (histogram == null) {
            // The meter hands out the one it has, whatever it is asked for beside the name.
            meter.counter(name, "", "").add(value.longValue(), attributes);
        } else {
            histogram.measure(value.doubleValue(), attributes);
        }
    }

    private @Nullable Object logs() {
        try (Logger logger = new Logger(one.text("service"), endpoint, redactor, options)) {
            for (Object item : Json.list(input.get("records"))) {
                Map<String, @Nullable Object> logged = Json.object(item);
                clock.set(logged.get("time"));
                Object context = logged.get("context");
                logger.emit(
                        Word.read(Severity.values(), logged.get("severity")),
                        Json.text(logged.get("body")),
                        attributes(logged.get("attributes")),
                        context == null ? null : context(Json.object(context)));
            }
            return carried(logger.take());
        }
    }

    /** How many of the records of an export the collector took, by the body it answered. */
    private Object settled() {
        int records = Json.count(input.get("records"));
        Sent answer =
                new Sent(
                        200,
                        Collections.singletonMap(
                                "content-type", Collections.singletonList("application/json")),
                        one.text("body").getBytes(StandardCharsets.UTF_8));
        switch (one.text("signal")) {
            case "traces":
                try (Tracer tracer = new Tracer("answered", endpoint, redactor, options)) {
                    for (int at = 0; at < records; at++) {
                        tracer.begin("sent", SpanKind.INTERNAL).close();
                    }
                    return tracer.flush(export -> answer);
                }
            case "metrics":
                try (Meter meter =
                        new Meter("answered", redactor, Temporality.CUMULATIVE, options)) {
                    for (int at = 0; at < records; at++) {
                        meter.counter("sent", "", "").add(1, Attributes.NONE.with("record", at));
                    }
                    return meter.flush(endpoint, export -> answer);
                }
            default:
                try (Logger logger = new Logger("answered", endpoint, redactor, options)) {
                    for (int at = 0; at < records; at++) {
                        logger.emit(Severity.INFO, "sent", Attributes.NONE, null);
                    }
                    return logger.flush(export -> answer);
                }
        }
    }
}
