package io.nightworks.lunarlight.cassette;

import io.nightworks.lunarlight.internal.Answer;
import io.nightworks.lunarlight.internal.Given;
import io.nightworks.lunarlight.internal.Json;
import java.util.AbstractMap;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.Collections;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;
import org.jspecify.annotations.Nullable;

/** What a request was answered. Each setter answers a copy. */
public final class Response {
    private final int status;
    private final List<Map.Entry<String, String>> headers;
    private final byte @Nullable [] body;

    private Response(
            int status, List<Map.Entry<String, String>> headers, byte @Nullable [] body) {
        this.status = status;
        this.headers = headers;
        this.body = body;
    }

    /** An answer of {@code status}, without headers and with an empty body. */
    public static Response of(int status) {
        return new Response(status, Collections.emptyList(), new byte[0]);
    }

    static Response read(Answer read) {
        List<Map.Entry<String, String>> headers =
                read.each(
                        "headers",
                        item -> {
                            List<String> pair = Json.pair(item);
                            return new AbstractMap.SimpleImmutableEntry<>(pair.get(0), pair.get(1));
                        });
        return new Response(read.count("status"), headers, read.orNone("body", Body::read));
    }

    /** With one more header. */
    public Response header(String name, String value) {
        Given.here(name, "name");
        Given.here(value, "value");
        List<Map.Entry<String, String>> more = new ArrayList<>(headers);
        more.add(new AbstractMap.SimpleImmutableEntry<>(name, value));
        return new Response(status, Collections.unmodifiableList(more), body);
    }

    /** With what it answers, which is copied. */
    public Response body(byte[] body) {
        Given.here(body, "body");
        return new Response(status, headers, body.clone());
    }

    /** The same, whose body was longer than the client keeps. */
    public Response withoutBody() {
        return new Response(status, headers, null);
    }

    Map<String, @Nullable Object> written() {
        List<Object> pairs = new ArrayList<>();
        for (Map.Entry<String, String> header : headers) {
            pairs.add(Arrays.asList(header.getKey(), header.getValue()));
        }
        Map<String, @Nullable Object> written = new LinkedHashMap<>();
        written.put("status", status);
        written.put("headers", pairs);
        written.put("body", body == null ? null : Body.written(body));
        return written;
    }

    /** Its status. */
    public int status() {
        return status;
    }

    /** Its headers, in their order. */
    public List<Map.Entry<String, String>> headers() {
        return headers;
    }

    /** Its body, a copy, or none where it was not kept. */
    public byte @Nullable [] body() {
        return body == null ? null : body.clone();
    }

    /** Its status and the length of its body: a header or a body may hold a credential. */
    @Override
    public String toString() {
        return status + ", " + (body == null ? "no body kept" : body.length + " bytes");
    }
}
