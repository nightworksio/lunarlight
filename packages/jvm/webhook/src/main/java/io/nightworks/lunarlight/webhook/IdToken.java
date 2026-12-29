package io.nightworks.lunarlight.webhook;

import io.nightworks.lunarlight.internal.Answer;
import io.nightworks.lunarlight.internal.Frame;
import io.nightworks.lunarlight.internal.Given;
import io.nightworks.lunarlight.internal.Handle;
import io.nightworks.lunarlight.internal.Json;
import io.nightworks.lunarlight.internal.Word;
import io.nightworks.lunarlight.secret.Lent;
import io.nightworks.lunarlight.secret.Secret;
import java.time.Clock;
import java.util.ArrayList;
import java.util.Collection;
import java.util.Collections;
import java.util.LinkedHashMap;
import java.util.Map;
import org.jspecify.annotations.Nullable;

/** An ID token that was checked. It is printed as its issuer alone. */
public final class IdToken implements AutoCloseable {
    private static final String TOKEN = "token";
    private static final String CLOCK = "clock";
    private static final String HEADERS = "headers";
    private static final String AUDIENCE = "audience";
    private static final String EMAIL = "email";

    private final Handle handle;
    private final String issuer;
    private final @Nullable String subject;

    private IdToken(Handle handle, Answer read) {
        this.handle = handle;
        issuer = read.text("issuer");
        subject = read.textOrNone("subject");
    }

    /**
     * The token {@code token}, checked with the keys {@code jwks} against {@code rules}, at the
     * instant {@code clock} tells.
     *
     * @throws io.nightworks.lunarlight.LunarlightException where it is not accepted, of a kind such
     *     as {@code unknown_key} or {@code wrong_audience}
     */
    public static IdToken check(Secret token, Jwks jwks, IdTokenRules rules, Clock clock) {
        Given.here(token, TOKEN);
        Given.here(jwks, "jwks");
        Given.here(rules, "rules");
        Given.here(clock, CLOCK);
        Lent lent = new Lent();
        Map<String, @Nullable Object> request = presented(token, rules, clock, lent);
        request.put("jwks", jwks.written());
        return checked("lunarlight_webhook_check_id_token", request, lent);
    }

    /**
     * The token held to {@code rules} with no key, for a caller that fetches the issuer's keys for
     * each: who issued it and the key it names. Nothing is proven until it is checked whole.
     *
     * @throws io.nightworks.lunarlight.LunarlightException as {@link #check} refuses
     */
    public static Screened screen(Secret token, IdTokenRules rules, Clock clock) {
        Given.here(token, TOKEN);
        Given.here(rules, "rules");
        Given.here(clock, CLOCK);
        Lent lent = new Lent();
        Map<String, @Nullable Object> request = presented(token, rules, clock, lent);
        return new Screened(
                Answer.of(
                        PackageEngine.ENGINE.run(
                                frame ->
                                        frame.call("lunarlight_webhook_screen_id_token")
                                                .json(request)
                                                .pointers(lent.handles(frame))
                                                .read())));
    }

    /**
     * The token pushed to the application in the {@code Authorization} of {@code headers}, as
     * Google's Pub/Sub pushes one.
     *
     * @param audience whom it must be for
     * @param email the account it must be issued to
     * @throws io.nightworks.lunarlight.LunarlightException as {@link #check} refuses
     */
    public static Verified pushed(
            Headers headers,
            Jwks jwks,
            String audience,
            String email,
            Clock clock) {
        Given.here(headers, HEADERS);
        Given.here(jwks, "jwks");
        Given.here(audience, AUDIENCE);
        Given.here(email, EMAIL);
        Given.here(clock, CLOCK);
        return verified(headers, jwks, audience, email, Collections.emptyMap(), clock);
    }

    /** The same, of an issuer that calls itself one of {@code issuers} and not as Google does. */
    public static Verified pushed(
            Headers headers,
            Jwks jwks,
            String audience,
            String email,
            Collection<String> issuers,
            Clock clock) {
        Given.here(headers, HEADERS);
        Given.here(jwks, "jwks");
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
        request.put("jwks", jwks.written());
        request.put(AUDIENCE, audience);
        request.put(EMAIL, email);
        request.put("now", clock.instant().toString());
        return PackageEngine.ENGINE.run(
                frame ->
                        Verified.made(
                                frame,
                                frame.call("lunarlight_webhook_verify_token")
                                        .json(request)
                                        .pointers(lent.handles(frame))));
    }

    /**
     * The token the Bot Framework sent with what a channel posted to the bot {@code appId}.
     *
     * <p>Its claim {@code serviceurl} names the service the activity is answered through, which the
     * caller holds the activity's own to. One token comes with every activity for about an hour, so
     * a replay is told by the activity's id and not by this.
     *
     * @param channel the channel, such as {@code msteams}, its key must be endorsed for
     * @throws io.nightworks.lunarlight.LunarlightException as {@link #check} refuses
     */
    public static IdToken botFramework(
            Headers headers, Jwks jwks, String appId, String channel, Cloud cloud, Clock clock) {
        Given.here(headers, HEADERS);
        Given.here(jwks, "jwks");
        Given.here(appId, "appId");
        Given.here(channel, "channel");
        Given.here(cloud, "cloud");
        Given.here(clock, CLOCK);
        Lent lent = new Lent();
        Map<String, @Nullable Object> request = new LinkedHashMap<>();
        request.put(HEADERS, headers.written(lent));
        request.put("jwks", jwks.written());
        request.put("app_id", appId);
        request.put("channel", channel);
        request.put("cloud", Word.of(cloud));
        request.put("now", clock.instant().toString());
        return checked("lunarlight_webhook_check_bot_framework", request, lent);
    }

    private static Map<String, @Nullable Object> presented(
            Secret token, IdTokenRules rules, Clock clock, Lent lent) {
        Map<String, @Nullable Object> request = new LinkedHashMap<>(rules.written(lent));
        request.put(TOKEN, lent.place(token));
        request.put("now", clock.instant().toString());
        return request;
    }

    private static IdToken checked(
            String function, Map<String, @Nullable Object> request, Lent lent) {
        String written = Json.write(request);
        return PackageEngine.ENGINE.run(
                frame -> {
                    Handle handle =
                            frame.call(function)
                                    .text(written)
                                    .pointers(lent.handles(frame))
                                    .made("lunarlight_id_token_free");
                    Object said = call(frame, "lunarlight_id_token_said", handle).read();
                    return new IdToken(handle, Answer.of(said));
                });
    }

    private static Frame.Call call(Frame frame, String function, Handle handle) {
        return frame.call(function).handle(handle);
    }

    /** Whether a token is checked with the algorithm {@code name}, as JWS names it. */
    public static boolean isAlgorithm(String name) {
        Given.here(name, "name");
        return PackageEngine.ENGINE.run(
                frame -> frame.call("lunarlight_webhook_is_token_algorithm").text(name).holds());
    }

    /** Who issued it. */
    public String issuer() {
        return issuer;
    }

    /** Whom it is about, or none where a bearer token names none. */
    public @Nullable String subject() {
        return subject;
    }

    /** Its claim {@code name} as text, or none where it carries none a pattern reads. */
    public @Nullable String claim(String name) {
        Given.here(name, "name");
        return PackageEngine.ENGINE.run(
                frame ->
                        call(frame, "lunarlight_id_token_claim", handle)
                                .text(name)
                                .answeredOrNone());
    }

    /** What was proven, which {@link Verified#once} accepts once. */
    public Verified verified() {
        return PackageEngine.ENGINE.run(
                frame ->
                        Verified.made(
                                frame, call(frame, "lunarlight_id_token_verified", handle)));
    }

    /** Frees what the engine holds of it. */
    @Override
    public void close() {
        handle.close();
    }

    /** Its issuer. */
    @Override
    public String toString() {
        return "IdToken(" + issuer + ")";
    }

    /** A cloud of the Bot Framework. */
    public enum Cloud {
        /** The one of everybody. */
        PUBLIC,
        /** The one of the government of the United States. */
        US_GOVERNMENT
    }

    /** What a token that was not checked says of itself. */
    public static final class Screened {
        private final String issuer;
        private final @Nullable String keyId;

        private Screened(Answer read) {
            issuer = read.text("issuer");
            keyId = read.textOrNone("key_id");
        }

        /** Who it says issued it. */
        public String issuer() {
            return issuer;
        }

        /** The key it names, or none. */
        public @Nullable String keyId() {
            return keyId;
        }
    }
}
