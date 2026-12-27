package io.nightworks.lunarlight.webhook;

import io.nightworks.lunarlight.internal.FullEngine;
import io.nightworks.lunarlight.internal.Given;
import io.nightworks.lunarlight.internal.Json;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;
import org.jspecify.annotations.Nullable;

/** How a sender signs its deliveries: as a vendor of the catalogue does, or in a way of its own. */
public final class Scheme {
    private static final String HEADER = "header";
    private static final String SCHEME_NAME = "scheme";

    private final String kind;
    private final Object written;

    private Scheme(String kind, Object written) {
        this.kind = kind;
        this.written = written;
    }

    /** The one of the vendor {@code name}, one of {@link #vendors()}. */
    public static Scheme of(String name) {
        Given.here(name, "name");
        return new Scheme("vendor", name);
    }

    /** The name of every vendor in the catalogue. */
    public static List<String> vendors() {
        return Json.texts(FullEngine.run(frame -> frame.call("lunarlight_webhook_vendors").read()));
    }

    /**
     * An HMAC of the body in the header {@code header}, after {@code prefix}.
     *
     * @param hash {@code sha1} or {@code sha256}
     * @param encoding {@code hex} or {@code base64}
     */
    public static Scheme body(String header, String prefix, String hash, String encoding) {
        Given.here(header, HEADER);
        Given.here(prefix, "prefix");
        Given.here(hash, "hash");
        Given.here(encoding, "encoding");
        Map<String, Object> written = own("body", header);
        written.put("prefix", prefix);
        written.put("hash", hash);
        written.put("encoding", encoding);
        return new Scheme(SCHEME_NAME, written);
    }

    /**
     * A signed time and signatures in one header, as {@code t=…,v1=…}.
     *
     * @param label what its signatures are named, or none for {@code v1}
     */
    public static Scheme stamped(String header, @Nullable String label) {
        Given.here(header, HEADER);
        Map<String, Object> written = own("stamped", header);
        if (label != null) {
            written.put("label", label);
        }
        return new Scheme(SCHEME_NAME, written);
    }

    /** A token presented in the header {@code header}, compared with the key. */
    public static Scheme token(String header) {
        Given.here(header, HEADER);
        return new Scheme(SCHEME_NAME, own("token", header));
    }

    private static Map<String, Object> own(String kind, String header) {
        Map<String, Object> written = new LinkedHashMap<>();
        written.put("kind", kind);
        written.put(HEADER, header);
        return written;
    }

    void into(Map<String, Object> request) {
        request.put(kind, written);
    }

    @Override
    public String toString() {
        return written.toString();
    }
}
