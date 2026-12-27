package io.nightworks.lunarlight.egress;

import io.nightworks.lunarlight.internal.Given;
import io.nightworks.lunarlight.secret.Lent;
import io.nightworks.lunarlight.secret.SecretText;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.Collection;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;
import org.jspecify.annotations.Nullable;

/**
 * A WebSocket's handshake that is asked for. Its URL and each header may carry a credential, which
 * is redacted where it is printed. Each setter answers a copy.
 */
public final class Handshake {
    private final SecretText url;
    private final List<Header> headers;
    private final boolean cleartext;
    private final @Nullable List<String> held;

    private Handshake(
            SecretText url,
            List<Header> headers,
            boolean cleartext,
            @Nullable List<String> held) {
        this.url = url;
        this.headers = headers;
        this.cleartext = cleartext;
        this.held = held;
    }

    /** The handshake with {@code url}, over TLS. */
    public static Handshake of(SecretText url) {
        Given.here(url, "url");
        return new Handshake(url, new ArrayList<>(), false, null);
    }

    /** With a header, after those before it. */
    public Handshake header(String name, SecretText value) {
        Given.here(name, "name");
        Given.here(value, "value");
        List<Header> more = new ArrayList<>(headers);
        more.add(new Header(name, value));
        return new Handshake(url, more, cleartext, held);
    }

    /** The same, which may be sent in the clear. */
    public Handshake cleartext() {
        return new Handshake(url, headers, true, held);
    }

    /** The same held to {@code addresses}, as one that was judged before is. */
    public Handshake held(Collection<String> addresses) {
        Given.here(addresses, "addresses");
        return new Handshake(url, headers, cleartext, new ArrayList<>(addresses));
    }

    Map<String, @Nullable Object> written(Lent lent) {
        List<Object> pairs = new ArrayList<>();
        for (Header header : headers) {
            pairs.add(Arrays.asList(header.name, lent.pieces(header.value)));
        }
        Map<String, @Nullable Object> written = new LinkedHashMap<>();
        written.put("url", lent.pieces(url));
        written.put("headers", pairs);
        written.put("cleartext", cleartext);
        if (held != null) {
            written.put("held", held);
        }
        return written;
    }

    /** Its URL, redacted. */
    @Override
    public String toString() {
        return url.withoutCredentials();
    }

    private static final class Header {
        private final String name;
        private final SecretText value;

        private Header(String name, SecretText value) {
            this.name = name;
            this.value = value;
        }
    }
}
