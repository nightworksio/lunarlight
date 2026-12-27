package io.nightworks.lunarlight.trace;

import io.nightworks.lunarlight.internal.Frame;
import io.nightworks.lunarlight.internal.FullEngine;
import io.nightworks.lunarlight.internal.Given;
import io.nightworks.lunarlight.internal.Handle;
import io.nightworks.lunarlight.internal.Json;
import io.nightworks.lunarlight.internal.Kept;
import io.nightworks.lunarlight.internal.Word;
import io.nightworks.lunarlight.secret.Lent;
import io.nightworks.lunarlight.secret.Secret;
import io.nightworks.lunarlight.secret.SecretText;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.Collections;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;
import org.jspecify.annotations.Nullable;

/**
 * A collector's address, how what is sent to it is written, and the headers each request to it
 * carries. It is shown by its encoding and its host alone, as an address often holds a key.
 */
public final class Endpoint implements AutoCloseable {
    private static final String HEADERS = "headers";

    private final Kept kept;
    private final Encoding encoding;
    private final String host;

    private Endpoint(
            Encoding encoding,
            SecretText url,
            @Nullable Signal signal,
            Map<String, Secret> headers) {
        this.encoding = encoding;
        Lent lent = new Lent();
        Map<String, Object> given = new LinkedHashMap<>();
        given.put("encoding", Word.of(encoding));
        given.put("url", lent.pieces(url));
        List<Object> named = new ArrayList<>();
        headers.forEach((name, value) -> named.add(Arrays.asList(name, lent.place(value))));
        given.put(HEADERS, named);
        if (signal != null) {
            given.put("signal", Word.of(signal));
        }
        String written = Json.write(given);
        kept =
                FullEngine.keep(
                        frame ->
                                frame.call("lunarlight_trace_endpoint_new")
                                        .text(written)
                                        .pointers(lent.handles(frame))
                                        .made("lunarlight_trace_endpoint_free"));
        host =
                FullEngine.run(
                        frame ->
                                frame.call("lunarlight_trace_endpoint_host")
                                        .handle(in(frame))
                                        .answered());
    }

    /**
     * The collector at {@code url}, the whole address JSON is posted to, each request with {@code
     * headers}.
     *
     * @throws io.nightworks.lunarlight.LunarlightException of kind {@code misdirected} where a
     *     secret of it or of its headers is bound to another host, with the {@code reason}, the
     *     {@code secret}'s name and the {@code host}
     */
    public static Endpoint json(SecretText url, Map<String, Secret> headers) {
        Given.here(url, "url");
        Given.here(headers, HEADERS);
        return new Endpoint(Encoding.JSON, url, null, headers);
    }

    /** The same, of requests that carry no headers of one's own. */
    public static Endpoint json(SecretText url) {
        return json(url, Collections.emptyMap());
    }

    /** The collector at {@code url}, posted to in protobuf. */
    public static Endpoint protobuf(SecretText url, Map<String, Secret> headers) {
        Given.here(url, "url");
        Given.here(headers, HEADERS);
        return new Endpoint(Encoding.PROTOBUF, url, null, headers);
    }

    /** The same, of requests that carry no headers of one's own. */
    public static Endpoint protobuf(SecretText url) {
        return protobuf(url, Collections.emptyMap());
    }

    /**
     * The collector at {@code origin}, sent {@code signal} over gRPC to the path of its service.
     */
    public static Endpoint grpc(SecretText origin, Signal signal, Map<String, Secret> headers) {
        Given.here(origin, "origin");
        Given.here(signal, "signal");
        Given.here(headers, HEADERS);
        return new Endpoint(Encoding.GRPC, origin, signal, headers);
    }

    /** The same, of requests that carry no headers of one's own. */
    public static Endpoint grpc(SecretText origin, Signal signal) {
        return grpc(origin, signal, Collections.emptyMap());
    }

    Handle in(Frame frame) {
        return kept.in(frame);
    }

    /** How what is sent to it is written. */
    public Encoding encoding() {
        return encoding;
    }

    /** The host its address names, without its port. */
    public String host() {
        return host;
    }

    /** Frees what the engine holds of it. What is made with it is closed first. */
    @Override
    public void close() {
        kept.close();
    }

    @Override
    public String toString() {
        return "Endpoint(" + Word.of(encoding) + ", " + host + ")";
    }
}
