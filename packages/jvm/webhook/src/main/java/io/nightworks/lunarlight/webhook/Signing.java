package io.nightworks.lunarlight.webhook;

import io.nightworks.lunarlight.internal.Given;
import io.nightworks.lunarlight.internal.Json;
import io.nightworks.lunarlight.internal.Moments;
import io.nightworks.lunarlight.internal.Unshown;
import io.nightworks.lunarlight.secret.Lent;
import java.time.Instant;
import java.util.Collections;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;

/** A delivery that is to be signed. Each setter answers the same one. */
public final class Signing {
    private final Map<String, Object> request = new LinkedHashMap<>();
    private final Key key;
    private final Unshown<byte[]> body;

    private Signing(Key key, byte[] body) {
        this.key = key;
        this.body = new Unshown<>(body);
    }

    /**
     * A delivery of {@code body} at {@code at}, signed as {@code scheme} signs one.
     *
     * @throws io.nightworks.lunarlight.LunarlightException of kind {@code request} for an instant
     *     before the year -9999 or past the year 9999
     */
    public static Signing of(Scheme scheme, Key key, byte[] body, Instant at) {
        Given.here(scheme, "scheme");
        Given.here(key, "key");
        Given.here(body, "body");
        Given.here(at, "at");
        Signing signing = new Signing(key, body.clone());
        scheme.into(signing.request);
        signing.request.put("at", Moments.written(at));
        return signing;
    }

    /** With the delivery's own id, for a scheme that signs one. */
    public Signing id(String id) {
        Given.here(id, "id");
        request.put("id", id);
        return this;
    }

    /** With what it is sent to, for a scheme that signs that. */
    public Signing sentTo(String method, String url) {
        Given.here(method, "method");
        Given.here(url, "url");
        request.put("method", method);
        request.put("url", url);
        return this;
    }

    /**
     * The headers that sign it.
     *
     * @throws io.nightworks.lunarlight.LunarlightException of kind {@code presented} where the
     *     scheme signs nothing, {@code wrong_key} or {@code unusable_key} where it does not sign
     *     with the key, and {@code unaddressed} where it signs an address that was not given
     */
    public Map<String, String> headers() {
        Lent lent = new Lent();
        Map<String, Object> whole = new LinkedHashMap<>(request);
        whole.put("key", key.written(lent));
        Object signed =
                PackageEngine.ENGINE.run(
                        frame ->
                                frame.call("lunarlight_webhook_sign")
                                        .json(whole)
                                        .bytes(body.get())
                                        .numbers(lent.handles(frame))
                                        .read());
        Map<String, String> headers = new LinkedHashMap<>();
        for (List<String> header : Json.each(signed, Json::pair)) {
            headers.put(header.get(0), header.get(1));
        }
        return Collections.unmodifiableMap(headers);
    }
}
