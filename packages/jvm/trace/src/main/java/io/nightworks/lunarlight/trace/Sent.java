package io.nightworks.lunarlight.trace;

import io.nightworks.lunarlight.internal.Given;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;
import org.jspecify.annotations.Nullable;

/** What a collector answered a request. */
public final class Sent {
    final byte[] body;
    private final int status;
    private final List<Object> headers = new ArrayList<>();

    /**
     * An answer of {@code status} and {@code body}.
     *
     * @param headers as {@code HttpHeaders.map()} hands them out, with the trailers of gRPC
     */
    public Sent(int status, Map<@Nullable String, List<String>> headers, byte[] body) {
        Given.headers(headers, "headers");
        Given.here(body, "body");
        this.status = status;
        this.body = body.clone();
        for (Map.Entry<@Nullable String, List<String>> header : headers.entrySet()) {
            String name = header.getKey();
            if (name != null) {
                for (String value : header.getValue()) {
                    this.headers.add(Arrays.asList(name, value));
                }
            }
        }
    }

    Map<String, Object> written() {
        Map<String, Object> written = new LinkedHashMap<>();
        written.put("status", status);
        written.put("headers", headers);
        return written;
    }

    @Override
    public String toString() {
        return "Sent(" + status + ", " + body.length + " bytes)";
    }
}
