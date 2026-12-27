package io.nightworks.lunarlight.trace;

import io.nightworks.lunarlight.internal.Answer;
import io.nightworks.lunarlight.internal.FullEngine;
import io.nightworks.lunarlight.internal.Given;
import io.nightworks.lunarlight.internal.Json;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.Collections;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;
import org.jspecify.annotations.Nullable;

/** Where a span stands: the trace it is a part of, and its own id. */
public final class SpanContext {
    private static final String TRACEPARENT = "traceparent";

    private final String traceId;
    private final String spanId;
    private final boolean sampled;
    private final boolean remote;
    private final TraceState state;

    private SpanContext(
            String traceId, String spanId, boolean sampled, boolean remote, TraceState state) {
        this.traceId = traceId;
        this.spanId = spanId;
        this.sampled = sampled;
        this.remote = remote;
        this.state = state;
    }

    static SpanContext read(@Nullable Object item) {
        Answer read = Answer.of(item);
        return new SpanContext(
                read.text("trace_id"),
                read.text("span_id"),
                read.flag("sampled"),
                read.flag("remote"),
                TraceState.read(read));
    }

    /**
     * What the value of a {@code traceparent} says, which is of another service.
     *
     * @throws io.nightworks.lunarlight.LunarlightException of kind {@code malformed}, {@code
     *     forbidden_version}, {@code trailing}, {@code zero_trace_id} or {@code zero_parent_id}
     */
    public static SpanContext parse(String traceparent) {
        Given.here(traceparent, TRACEPARENT);
        Object said =
                FullEngine.run(
                        frame ->
                                frame.call("lunarlight_trace_traceparent")
                                        .text(traceparent)
                                        .read());
        Answer read = Answer.of(said);
        return new SpanContext(
                read.text("trace_id"),
                read.text("parent_id"),
                read.flag("sampled"),
                true,
                TraceState.NONE);
    }

    /**
     * The context a request was sent with, or none where it carries no {@code traceparent}, more
     * than one, or one that cannot be read: a request is served whatever it says of its trace.
     *
     * @param headers as {@code HttpHeaders.map()} and most servers hand them out
     */
    public static @Nullable SpanContext received(Map<@Nullable String, List<String>> headers) {
        Given.headers(headers, "headers");
        List<Object> written = pairs(headers);
        Object read =
                FullEngine.run(
                        frame -> frame.call("lunarlight_trace_received").json(written).read());
        return read == null ? null : read(read);
    }

    /** The headers of a trace alone: another may be a credential, which stays where it is. */
    static List<Object> pairs(Map<@Nullable String, List<String>> headers) {
        List<Object> pairs = new ArrayList<>();
        for (Map.Entry<@Nullable String, List<String>> header : headers.entrySet()) {
            String name = header.getKey();
            if (TRACEPARENT.equalsIgnoreCase(name) || "tracestate".equalsIgnoreCase(name)) {
                for (String value : header.getValue()) {
                    pairs.add(Arrays.asList(name, value));
                }
            }
        }
        return pairs;
    }

    /** The same with what the services of the trace keep of their own. */
    public SpanContext state(TraceState state) {
        Given.here(state, "state");
        return new SpanContext(traceId, spanId, sampled, remote, state);
    }

    /** The headers a request carries it on in, to the service it is sent to. */
    public Map<String, String> carried() {
        Object read =
                FullEngine.run(
                        frame -> frame.call("lunarlight_trace_carried").json(written()).read());
        Map<String, String> headers = new LinkedHashMap<>();
        for (List<String> header : Json.each(read, Json::pair)) {
            headers.put(header.get(0), header.get(1));
        }
        return Collections.unmodifiableMap(headers);
    }

    Map<String, Object> written() {
        Map<String, Object> written = new LinkedHashMap<>();
        written.put(TRACEPARENT, traceparent());
        written.put("tracestate", state.header());
        written.put("remote", remote);
        return written;
    }

    /** The value of the {@code traceparent} that carries it. */
    public String traceparent() {
        return "00-" + traceId + "-" + spanId + (sampled ? "-01" : "-00");
    }

    /** The trace's id, 32 digits of hexadecimal. */
    public String traceId() {
        return traceId;
    }

    /** The span's own id, 16 of them. */
    public String spanId() {
        return spanId;
    }

    /** Whether the trace is kept. */
    public boolean sampled() {
        return sampled;
    }

    /** Whether it is another service's, read from a request. */
    public boolean remote() {
        return remote;
    }

    /** What the services of the trace keep of their own. */
    public TraceState state() {
        return state;
    }

    @Override
    public String toString() {
        return traceparent();
    }
}
