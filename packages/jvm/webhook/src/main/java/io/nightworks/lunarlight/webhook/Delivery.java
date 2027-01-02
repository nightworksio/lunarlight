package io.nightworks.lunarlight.webhook;

import io.nightworks.lunarlight.internal.Given;
import io.nightworks.lunarlight.internal.Json;
import io.nightworks.lunarlight.internal.Moments;
import io.nightworks.lunarlight.internal.Unshown;
import io.nightworks.lunarlight.secret.Lent;
import java.time.Clock;
import java.time.Duration;
import java.util.ArrayList;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;

/** A delivery as it arrived, and what it is held to. Each setter answers the same delivery. */
public final class Delivery {
    /** The most signatures of one delivery that are tried. */
    public static final int MOST_SIGNATURES = 16;

    /** The most a signed time may be let differ from now, to either side. */
    public static final Duration MOST_TOLERANCE = Duration.ofMinutes(20);

    private final Map<String, Object> request = new LinkedHashMap<>();
    private final Headers headers;
    private final Unshown<byte[]> body;
    private final List<Key> keys = new ArrayList<>();
    private Clock clock = Clock.systemUTC();

    private Delivery(Scheme scheme, Headers headers, byte[] body) {
        this.headers = headers;
        this.body = new Unshown<>(body);
        scheme.into(request);
    }

    /** The delivery of {@code headers} and {@code body}, the bytes as they arrived. */
    public static Delivery of(Scheme scheme, Headers headers, byte[] body) {
        Given.here(scheme, "scheme");
        Given.here(headers, "headers");
        Given.here(body, "body");
        return new Delivery(scheme, headers, body.clone());
    }

    /** With a key that may have signed it, beside those before it. */
    public Delivery key(Key key) {
        Given.here(key, "key");
        keys.add(key);
        return this;
    }

    /** With the clock it is judged by, which is the system's unless it is set. */
    public Delivery clock(Clock clock) {
        Given.here(clock, "clock");
        this.clock = clock;
        return this;
    }

    /** With what it was sent to, for a sender that signs that too. */
    public Delivery sentTo(String method, String url) {
        Given.here(method, "method");
        Given.here(url, "url");
        request.put("method", method);
        request.put("url", url);
        return this;
    }

    /**
     * With how far a signed time may be from now, in whole seconds, in place of the scheme's own:
     * from none to {@link #MOST_TOLERANCE}, and what is past either is that one.
     */
    public Delivery tolerance(Duration tolerance) {
        Given.here(tolerance, "tolerance");
        request.put("tolerance", tolerance.getSeconds());
        return this;
    }

    /**
     * With the most signatures it may carry, from 1 to {@link #MOST_SIGNATURES}: one that carries
     * more is refused as {@code malformed}. Unless it is set, those past the bound are passed over.
     */
    public Delivery mostSignatures(int most) {
        request.put("most_signatures", most);
        return this;
    }

    /**
     * The delivery, verified.
     *
     * @throws io.nightworks.lunarlight.LunarlightException where it is not its sender's, of a kind
     *     such as {@code wrong_signature} or {@code outside_tolerance}, with {@code what} it is
     *     about and the {@code timing} that is not accepted
     */
    public Verified verify() {
        Lent lent = new Lent();
        Map<String, Object> whole = new LinkedHashMap<>(request);
        whole.put("headers", headers.written(lent));
        List<Object> written = new ArrayList<>();
        for (Key key : keys) {
            written.add(key.written(lent));
        }
        whole.put("keys", written);
        whole.put("now", Moments.written(clock.instant()));
        String asked = Json.write(whole);
        return PackageEngine.ENGINE.run(
                frame ->
                        Verified.made(
                                frame,
                                frame.call("lunarlight_webhook_verify")
                                        .text(asked)
                                        .bytes(body.get())
                                        .numbers(lent.handles(frame))));
    }
}
