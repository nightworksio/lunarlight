package io.nightworks.lunarlight.openid;

import io.nightworks.lunarlight.internal.Answer;
import io.nightworks.lunarlight.internal.Frame;
import io.nightworks.lunarlight.internal.Given;
import io.nightworks.lunarlight.internal.Handle;
import io.nightworks.lunarlight.internal.Json;
import io.nightworks.lunarlight.internal.Moments;
import io.nightworks.lunarlight.secret.Lent;
import io.nightworks.lunarlight.secret.Secret;
import java.time.Clock;
import java.time.Instant;
import java.util.LinkedHashMap;
import java.util.Map;
import org.jspecify.annotations.Nullable;

/**
 * A token that was checked: an OpenID Connect ID token, or another signed token that says who
 * presented it. It is printed as its issuer alone.
 */
public final class IdToken implements AutoCloseable {
    private static final String TOKEN = "token";
    private static final String CLOCK = "clock";
    private static final String RULES = "rules";
    private static final String NAME = "name";

    private final Handle handle;
    private final String issuer;
    private final @Nullable String subject;
    private final String id;
    private final Instant until;

    private IdToken(Handle handle, Answer read, String id, Instant until) {
        this.handle = handle;
        issuer = read.text("issuer");
        subject = read.textOrNone("subject");
        this.id = id;
        this.until = until;
    }

    /**
     * The token {@code token}, checked with the keys {@code jwks} against {@code rules}, at the
     * instant {@code clock} tells.
     *
     * @throws io.nightworks.lunarlight.LunarlightException where it is not accepted, of a kind such
     *     as {@code unknown_key} or {@code wrong_audience}
     */
    public static IdToken check(Secret token, Jwks jwks, Rules rules, Clock clock) {
        Given.here(token, TOKEN);
        Given.here(jwks, "jwks");
        Given.here(rules, RULES);
        Given.here(clock, CLOCK);
        Lent lent = new Lent();
        Map<String, @Nullable Object> request = presented(token, rules, clock, lent);
        request.put("jwks", jwks.written());
        String written = Json.write(request);
        return PackageEngine.ENGINE.run(
                frame ->
                        made(
                                frame,
                                frame.call("lunarlight_openid_check")
                                        .text(written)
                                        .numbers(lent.handles(frame))));
    }

    /**
     * The token held to {@code rules} with no key, for a caller that fetches the issuer's keys for
     * each: who issued it and the key it names. Nothing is proven until it is checked whole.
     *
     * @throws io.nightworks.lunarlight.LunarlightException as {@link #check} refuses
     */
    public static Screened screen(Secret token, Rules rules, Clock clock) {
        Given.here(token, TOKEN);
        Given.here(rules, RULES);
        Given.here(clock, CLOCK);
        Lent lent = new Lent();
        Map<String, @Nullable Object> request = presented(token, rules, clock, lent);
        return new Screened(
                Answer.of(
                        PackageEngine.ENGINE.run(
                                frame ->
                                        frame.call("lunarlight_openid_screen")
                                                .json(request)
                                                .numbers(lent.handles(frame))
                                                .read())));
    }

    private static Map<String, @Nullable Object> presented(
            Secret token, Rules rules, Clock clock, Lent lent) {
        Map<String, @Nullable Object> request = new LinkedHashMap<>(rules.written(lent));
        request.put(TOKEN, lent.place(token));
        request.put("now", Moments.written(clock.instant()));
        return request;
    }

    /**
     * The token {@code call} answers, with what it says, for a check of another component that
     * answers one, such as the Bot Framework's of {@code webhook}.
     *
     * <p>It is public for the kit's own packages, and no part of what an application calls.
     */
    public static IdToken made(Frame frame, Frame.Call call) {
        Given.here(frame, "frame");
        Given.here(call, "call");
        Handle handle = call.made("lunarlight_id_token_free");
        Object said = frame.call("lunarlight_id_token_said").handle(handle).read();
        String id = frame.call("lunarlight_id_token_id").handle(handle).answered();
        Instant until = frame.call("lunarlight_id_token_until").handle(handle).instant();
        return new IdToken(handle, Answer.of(said), id, until);
    }

    /** Whether a token is checked with the algorithm {@code name}, as JWS names it. */
    public static boolean isAlgorithm(String name) {
        Given.here(name, NAME);
        return PackageEngine.ENGINE.run(
                frame -> frame.call("lunarlight_openid_is_algorithm").text(name).holds());
    }

    /** Who issued it. */
    public String issuer() {
        return issuer;
    }

    /** Whom it is about, or none where a bearer token names none. */
    public @Nullable String subject() {
        return subject;
    }

    /**
     * Which token it is: {@code openid:} and the SHA-256 of its first two parts and the dot
     * between them, as they were presented, in lower-case hex. A caller that takes each token once
     * keeps it by this.
     */
    public String id() {
        return id;
    }

    /**
     * Until when it is accepted: its expiry and the leeway it was checked with, and the last
     * instant there is where that is past it. A caller that takes each token once keeps its id
     * until then.
     */
    public Instant until() {
        return until;
    }

    /** Its claim {@code name} as text, or none where it carries none a pattern reads. */
    public @Nullable String claim(String name) {
        Given.here(name, NAME);
        return PackageEngine.ENGINE.run(
                frame ->
                        frame.call("lunarlight_id_token_claim")
                                .handle(handle)
                                .text(name)
                                .answeredOrNone());
    }

    /**
     * What the engine holds of it, for a call of another component that takes a token, such as
     * {@code webhook}'s, which makes what it proved a delivery.
     *
     * <p>It is public for the kit's own packages, and no part of what an application calls.
     */
    public Handle held() {
        return handle;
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
