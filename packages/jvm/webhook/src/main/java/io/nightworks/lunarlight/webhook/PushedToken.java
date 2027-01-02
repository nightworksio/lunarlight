package io.nightworks.lunarlight.webhook;

import io.nightworks.lunarlight.LunarlightException;
import io.nightworks.lunarlight.internal.Given;
import io.nightworks.lunarlight.internal.Moments;
import io.nightworks.lunarlight.openid.Jwks;
import io.nightworks.lunarlight.secret.Lent;
import java.time.Clock;
import java.util.ArrayList;
import java.util.Collection;
import java.util.Collections;
import java.util.LinkedHashMap;
import java.util.Map;
import org.jspecify.annotations.Nullable;

/** A token pushed to the application with a delivery, as Google's Pub/Sub pushes one. */
public final class PushedToken {
    private static final String HEADERS = "headers";
    private static final String JWKS = "jwks";
    private static final String AUDIENCE = "audience";
    private static final String EMAIL = "email";
    private static final String CLOCK = "clock";

    private PushedToken() {}

    /**
     * The token pushed to the application in the {@code Authorization} of {@code headers}, as
     * Google's Pub/Sub pushes one.
     *
     * @param audience whom it must be for
     * @param email the account it must be issued to
     * @throws LunarlightException where it is not accepted, of a kind such as {@code wrong_account}
     */
    public static Verified verify(
            Headers headers, Jwks jwks, String audience, String email, Clock clock) {
        Given.here(headers, HEADERS);
        Given.here(jwks, JWKS);
        Given.here(audience, AUDIENCE);
        Given.here(email, EMAIL);
        Given.here(clock, CLOCK);
        return verified(headers, jwks, audience, email, Collections.emptyMap(), clock);
    }

    /** The same, of an issuer that calls itself one of {@code issuers} and not as Google does. */
    public static Verified verify(
            Headers headers,
            Jwks jwks,
            String audience,
            String email,
            Collection<String> issuers,
            Clock clock) {
        Given.here(headers, HEADERS);
        Given.here(jwks, JWKS);
        Given.here(audience, AUDIENCE);
        Given.here(email, EMAIL);
        Given.here(issuers, "issuers");
        Given.here(clock, CLOCK);
        Map<String, Object> named = Collections.singletonMap("issuers", new ArrayList<>(issuers));
        return verified(headers, jwks, audience, email, named, clock);
    }

    private static Verified verified(
            Headers headers,
            Jwks jwks,
            String audience,
            String email,
            Map<String, Object> issuers,
            Clock clock) {
        Lent lent = new Lent();
        Map<String, @Nullable Object> request = new LinkedHashMap<>(issuers);
        request.put(HEADERS, headers.written(lent));
        request.put(JWKS, jwks.written());
        request.put(AUDIENCE, audience);
        request.put(EMAIL, email);
        request.put("now", Moments.written(clock.instant()));
        return PackageEngine.ENGINE.run(
                frame ->
                        Verified.made(
                                frame,
                                frame.call("lunarlight_webhook_verify_token")
                                        .json(request)
                                        .numbers(lent.handles(frame))));
    }

    /**
     * Refuses keys no token can be checked with, where they are read rather than where they are
     * used.
     *
     * @throws LunarlightException of kind {@code unusable_key}
     */
    public static void check(Jwks jwks) {
        Given.here(jwks, JWKS);
        PackageEngine.ENGINE.run(
                frame -> {
                    frame.call("lunarlight_webhook_check_jwks").text(jwks.text()).done();
                    return null;
                });
    }
}
