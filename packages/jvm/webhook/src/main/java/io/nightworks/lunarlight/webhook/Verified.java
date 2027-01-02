package io.nightworks.lunarlight.webhook;

import io.nightworks.lunarlight.LunarlightException;
import io.nightworks.lunarlight.internal.Answer;
import io.nightworks.lunarlight.internal.Frame;
import io.nightworks.lunarlight.internal.Given;
import io.nightworks.lunarlight.internal.Handle;
import io.nightworks.lunarlight.internal.Json;
import io.nightworks.lunarlight.internal.Moments;
import io.nightworks.lunarlight.openid.IdToken;
import java.time.Instant;
import java.util.Collections;
import java.util.function.Function;
import org.jspecify.annotations.Nullable;

/** A delivery that is its sender's, or a token that is its issuer's. */
public final class Verified implements AutoCloseable {
    private static final String UNTIL_NAME = "until";

    private final Handle handle;
    private final String scheme;
    private final Proof proof;
    private final @Nullable String id;
    private final @Nullable Instant until;
    private final @Nullable String key;
    private final @Nullable String digest;

    private Verified(Handle handle, Answer read) {
        this.handle = handle;
        scheme = read.text("scheme");
        proof = read.word("proof", Proof.values());
        id = read.textOrNone("id");
        until = read.orNone(UNTIL_NAME, Moments::read);
        key = read.textOrNone("key");
        digest = read.textOrNone("digest");
    }

    /**
     * What {@code token} proved, which {@link #once} accepts once: a delivery under the scheme
     * {@code openid}, {@link Proof#PRESENTED}, whose id is the token's and whose signed time is
     * accepted until the token is. It names no key and no digest, as a token covers no body. A
     * token is presented again and again until it expires, so a caller that takes each once
     * refuses it a second time.
     */
    public static Verified of(IdToken token) {
        Given.here(token, "token");
        return PackageEngine.ENGINE.run(
                frame ->
                        made(
                                frame,
                                frame.call("lunarlight_id_token_verified").handle(token.held())));
    }

    /** What {@code call} verified. */
    static Verified made(Frame frame, Frame.Call call) {
        Handle handle = call.made("lunarlight_verified_free");
        return new Verified(
                handle,
                Answer.of(frame.call("lunarlight_verified_proven").handle(handle).read()));
    }

    /**
     * The scheme it was checked under: a vendor's name, the header of a scheme of one's own, or
     * {@code openid}. A delivery that was {@link Proof#PRESENTED} names nothing else that tells one
     * sender's credential from another's.
     */
    public String scheme() {
        return scheme;
    }

    /** What proved it. */
    public Proof proof() {
        return proof;
    }

    /** Which delivery it is, where something signed says so, or none. */
    public @Nullable String id() {
        return id;
    }

    /** Until when its signed time is accepted, or none where none is signed. */
    public @Nullable Instant until() {
        return until;
    }

    /**
     * The id of the key that held, or none where it has none. An application that takes one
     * sender's deliveries for several of its accounts tells them apart by it.
     */
    public @Nullable String key() {
        return key;
    }

    /**
     * The SHA-256 of the body it was checked with, in lower-case hex, or none for a token, which
     * covers no body. A reader holds the bytes it reads to it, so that what it reads is what was
     * checked.
     */
    public @Nullable String digest() {
        return digest;
    }

    /**
     * The delivery, unless {@code seen} was told of it before. It is remembered until
     * {@code until}, and never for less long than its signed time is accepted. What is answered is
     * the same delivery: closing one closes both.
     *
     * @throws LunarlightException of kind {@code replayed}, of kind {@code unidentified} where
     *     nothing signed says which delivery it is, and of kind {@code unkept} where the store
     *     failed, with what it threw as its cause
     */
    public Verified once(Seen<?> seen, Instant until) {
        Given.here(seen, "seen");
        Given.here(until, UNTIL_NAME);
        String accepted =
                asked(
                        frame ->
                                frame.call("lunarlight_verified_once")
                                        .handle(handle)
                                        .until(until),
                        "insert",
                        question ->
                                seen.insert(
                                        question.text("id"),
                                        question.read(UNTIL_NAME, Moments::read)));
        return new Verified(handle, Answer.of(Json.read(accepted)));
    }

    /**
     * Forgets the delivery {@link #once} remembered, so that its sender's next attempt is accepted:
     * for one whose handling failed before anything it did was kept. One that names no id was never
     * remembered.
     *
     * @throws LunarlightException of kind {@code unkept} where the store failed, which may still
     *     remember it
     */
    public void release(Seen<?> seen) {
        Given.here(seen, "seen");
        asked(
                frame -> frame.call("lunarlight_verified_release").handle(handle),
                "release",
                question -> {
                    seen.release(question.text("id"));
                    return null;
                });
    }

    private interface Asks<X extends Exception> {
        @Nullable Object answer(Answer question) throws X;
    }

    private static String asked(
            Function<Frame, Frame.Call> call, String name, Asks<?> store) {
        Exception[] failed = new Exception[1];
        try {
            return PackageEngine.ENGINE.run(
                    frame ->
                            call.apply(frame)
                                    .asking(
                                            asked -> {
                                                Answer question = Answer.asked(asked, "seen", name);
                                                try {
                                                    Object answer = store.answer(question);
                                                    return Json.write(
                                                            Collections.singletonMap("ok", answer));
                                                } catch (Exception refused) {
                                                    failed[0] = refused;
                                                    return "{\"error\":\"unkept\"}";
                                                }
                                            }));
        } catch (LunarlightException refused) {
            if (failed[0] instanceof InterruptedException) {
                Thread.currentThread().interrupt();
            }
            if (failed[0] != null && refused.getCause() == null) {
                refused.initCause(failed[0]);
            }
            throw refused;
        }
    }

    /** Frees what the engine holds of it. */
    @Override
    public void close() {
        handle.close();
    }

    /** Its scheme and what proved it. */
    @Override
    public String toString() {
        return scheme + ", " + proof;
    }

    /** What proves a delivery. */
    public enum Proof {
        /** A signature over what it says. */
        SIGNED,
        /** A credential it presented, which says nothing of what it says. */
        PRESENTED
    }
}
