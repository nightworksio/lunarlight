package io.nightworks.lunarlight.trace;

import io.nightworks.lunarlight.internal.Answer;
import io.nightworks.lunarlight.internal.FullEngine;
import io.nightworks.lunarlight.internal.Given;
import io.nightworks.lunarlight.internal.Json;
import java.util.Arrays;
import java.util.Collections;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;
import org.jspecify.annotations.Nullable;

/** What the services of a trace keep of their own, each under a key: a {@code tracestate}. */
public final class TraceState {
    /** Nothing is kept. */
    public static final TraceState NONE = new TraceState(Collections.emptyMap());

    /** The most members one holds. */
    public static final int MOST_MEMBERS = 32;

    private final Map<String, String> members;

    private TraceState(Map<String, String> members) {
        this.members = members;
    }

    /**
     * What the values of each {@code tracestate} of a request say, in their order.
     *
     * @throws io.nightworks.lunarlight.LunarlightException of kind {@code member}, {@code key},
     *     {@code value}, {@code repeated} or {@code too_many}
     */
    public static TraceState parse(String... values) {
        Given.here(values, "values");
        Object read =
                FullEngine.run(
                        frame ->
                                frame.call("lunarlight_trace_tracestate")
                                        .json(Arrays.asList(values))
                                        .read());
        return read(Answer.of(read));
    }

    static TraceState read(Answer read) {
        Map<String, String> members = new LinkedHashMap<>();
        for (List<String> member : read.each("members", Json::pair)) {
            members.put(member.get(0), member.get(1));
        }
        return new TraceState(Collections.unmodifiableMap(members));
    }

    /** Each member, in their order. */
    public Map<String, String> members() {
        return members;
    }

    /** The value of the header that carries it, which is empty where nothing is kept. */
    public String header() {
        StringBuilder header = new StringBuilder();
        for (Map.Entry<String, String> member : members.entrySet()) {
            header.append(header.length() == 0 ? "" : ",");
            header.append(member.getKey()).append('=').append(member.getValue());
        }
        return header.toString();
    }

    @Override
    public boolean equals(@Nullable Object other) {
        return other instanceof TraceState && header().equals(((TraceState) other).header());
    }

    @Override
    public int hashCode() {
        return header().hashCode();
    }

    /** The keys: a value is another service's. */
    @Override
    public String toString() {
        return members.keySet().toString();
    }
}
