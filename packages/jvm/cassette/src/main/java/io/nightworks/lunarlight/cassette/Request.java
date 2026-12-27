package io.nightworks.lunarlight.cassette;

import io.nightworks.lunarlight.internal.Given;
import io.nightworks.lunarlight.secret.Lent;
import io.nightworks.lunarlight.secret.SecretText;
import java.util.AbstractMap;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.Collections;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;

/** A request as it is sent. Each setter answers a copy, and nothing of a credential is printed. */
public final class Request {
    private final String method;
    private final SecretText url;
    private final List<Map.Entry<String, SecretText>> headers;
    private final byte[] body;
    private final boolean sealed;

    private Request(
            String method,
            SecretText url,
            List<Map.Entry<String, SecretText>> headers,
            byte[] body,
            boolean sealed) {
        this.method = method;
        this.url = url;
        this.headers = headers;
        this.body = body;
        this.sealed = sealed;
    }

    /**
     * A request of {@code method}, one of {@code GET}, {@code HEAD}, {@code POST}, {@code PUT},
     * {@code PATCH} and {@code DELETE}, to {@code url}.
     */
    public static Request of(String method, SecretText url) {
        Given.here(method, "method");
        Given.here(url, "url");
        return new Request(method, url, Collections.emptyList(), new byte[0], false);
    }

    /** With one more header. */
    public Request header(String name, SecretText value) {
        Given.here(name, "name");
        Given.here(value, "value");
        List<Map.Entry<String, SecretText>> more = new ArrayList<>(headers);
        more.add(new AbstractMap.SimpleImmutableEntry<>(name, value));
        return new Request(method, url, Collections.unmodifiableList(more), body, sealed);
    }

    /** With what it sends, which is copied. */
    public Request body(byte[] body) {
        Given.here(body, "body");
        return new Request(method, url, headers, body.clone(), sealed);
    }

    /** The same, whose body carries a secret, so that it is not recorded. */
    public Request sealed() {
        return new Request(method, url, headers, body, true);
    }

    Map<String, Object> written(Lent lent) {
        List<Object> written = new ArrayList<>();
        for (Map.Entry<String, SecretText> header : headers) {
            written.add(Arrays.asList(header.getKey(), lent.pieces(header.getValue())));
        }
        Map<String, Object> request = new LinkedHashMap<>();
        request.put("method", method);
        request.put("url", lent.pieces(url));
        request.put("headers", written);
        request.put("body", Body.written(body));
        request.put("sealed", sealed);
        return request;
    }

    /** Its method. */
    public String method() {
        return method;
    }

    /** Its address. */
    public SecretText url() {
        return url;
    }

    /** Its headers, in their order. */
    public List<Map.Entry<String, SecretText>> headers() {
        return headers;
    }

    /** What it sends, a copy, which is empty where it sends nothing. */
    public byte[] body() {
        return body.clone();
    }

    /** Whether its body carries a secret. */
    public boolean isSealed() {
        return sealed;
    }

    /** Its method and its address, without what the address may carry. */
    @Override
    public String toString() {
        return method + " " + url.withoutCredentials();
    }
}
