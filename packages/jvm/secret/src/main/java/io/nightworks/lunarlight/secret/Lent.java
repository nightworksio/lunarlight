package io.nightworks.lunarlight.secret;

import io.nightworks.lunarlight.internal.Answer;
import io.nightworks.lunarlight.internal.Frame;
import io.nightworks.lunarlight.internal.Given;
import io.nightworks.lunarlight.internal.Handle;
import io.nightworks.lunarlight.internal.Json;
import java.time.Instant;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.Collections;
import java.util.List;
import java.util.Map;
import java.util.function.Function;
import org.jspecify.annotations.Nullable;

/**
 * The secrets one call of the engine is lent. A request names each by its place here, and it
 * crosses as a handle the engine makes for the call and frees after it, and never as text of the
 * request.
 *
 * <p>It is public for the kit's own packages, and no part of what an application calls.
 */
public final class Lent {
    private static final String SECRET = "secret";
    private static final String FRAME = "frame";

    private static final String FREE = "lunarlight_secret_free";

    private final List<Secret> secrets = new ArrayList<>();

    /** The place of {@code secret} here, by which a request names it. */
    public int place(Secret secret) {
        Given.here(secret, SECRET);
        secrets.add(secret);
        return secrets.size() - 1;
    }

    /** {@code text} as the engine reads a text that may carry a credential. */
    public List<Object> pieces(SecretText text) {
        Given.here(text, "text");
        List<Object> written = new ArrayList<>();
        for (Object piece : text.pieces()) {
            Map<String, Object> named;
            if (piece instanceof Secret) {
                named = Collections.singletonMap(SECRET, place((Secret) piece));
            } else {
                named = Collections.singletonMap("plain", piece);
            }
            written.add(named);
        }
        return written;
    }

    /** The text the engine answered plain, or in pieces that name a secret by its place here. */
    public SecretText text(@Nullable Object said) {
        if (!(said instanceof List)) {
            return SecretText.of(Json.text(said));
        }
        SecretText text = SecretText.of("");
        for (Object item : Json.list(said)) {
            Answer piece = Answer.of(item);
            String plain = piece.omissible("plain", Json::text);
            text = plain == null ? text.and(lent(piece.count(SECRET))) : text.and(plain);
        }
        return text;
    }

    private Secret lent(int place) {
        if (place < 0 || place >= secrets.size()) {
            throw Json.unread();
        }
        return secrets.get(place);
    }

    /** The secrets as handles of {@code frame}, in the order they were named. */
    public int[] handles(Frame frame) {
        Given.here(frame, FRAME);
        int[] handles = new int[secrets.size()];
        for (int place = 0; place < handles.length; place++) {
            handles[place] = handle(frame, secrets.get(place));
        }
        return handles;
    }

    /** What {@code use} makes of the value of {@code secret}, a copy that is wiped after. */
    public static <T> T value(Secret secret, Function<byte[], T> use) {
        Given.here(secret, SECRET);
        Given.here(use, "use");
        return secret.lent(use);
    }

    /** The secret the engine hands back as {@code handle}, under its name and with its hosts. */
    public static Secret back(Frame frame, Handle handle) {
        Given.here(frame, FRAME);
        Given.here(handle, "handle");
        byte[] value = frame.call("lunarlight_secret_expose").handle(handle).answeredBytes();
        if (value == null) {
            throw Json.unread();
        }
        Secret secret = Secret.of(value);
        Arrays.fill(value, (byte) 0);
        String name = frame.call("lunarlight_secret_name").handle(handle).answeredOrNone();
        String bound = frame.call("lunarlight_secret_bound").handle(handle).answeredOrNone();
        secret = name == null ? secret : secret.withName(name);
        return bound == null ? secret : secret.boundTo(Bound.read(Answer.of(Json.read(bound))));
    }

    /**
     * The value of each secret of the list the engine hands back as {@code list}, in its order,
     * each a copy the caller holds as a secret and wipes: a credential the engine makes, such as
     * what a redactor takes out of a text or a value's spellings, crosses as a handle, never as
     * JSON.
     */
    public static List<byte[]> values(Frame frame, Handle list) {
        Given.here(frame, FRAME);
        Given.here(list, "list");
        int count = frame.call("lunarlight_secret_list_len").handle(list).counted();
        List<byte[]> values = new ArrayList<>(count);
        for (int place = 0; place < count; place++) {
            Handle one = frame.call("lunarlight_secret_list_secret").handle(list).number(place).made(FREE);
            try {
                byte[] value = frame.call("lunarlight_secret_expose").handle(one).answeredBytes();
                if (value == null) {
                    throw Json.unread();
                }
                values.add(value);
            } finally {
                one.close();
            }
        }
        return values;
    }

    /**
     * {@code secret} as a handle of {@code frame}, with the hosts it is bound to, so the engine
     * lets it go to no other, and with when it expires.
     */
    public static int handle(Frame frame, Secret secret) {
        Given.here(frame, FRAME);
        Given.here(secret, SECRET);
        int handle =
                secret.lent(
                        value ->
                                frame.owned(
                                        frame.call("lunarlight_secret_new")
                                                .bytes(value)
                                                .optional(secret.name()),
                                        FREE));
        Bound bound = secret.bound();
        if (bound != null) {
            handle =
                    frame.owned(
                            frame.call("lunarlight_secret_bound_to")
                                    .owned(handle)
                                    .json(bound.hosts())
                                    .flag(bound.takesPlain()),
                            FREE);
        }
        Instant expires = secret.expires();
        return expires == null
                ? handle
                : frame.owned(
                        frame.call("lunarlight_secret_with_expires")
                                .owned(handle)
                                .moment(expires),
                        FREE);
    }
}
