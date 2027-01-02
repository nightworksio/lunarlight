package io.nightworks.lunarlight.openid;

import io.nightworks.lunarlight.LunarlightException;
import io.nightworks.lunarlight.internal.Given;
import io.nightworks.lunarlight.internal.Json;
import org.jspecify.annotations.Nullable;

/** An issuer's keys, a JSON Web Key Set as it publishes them. */
public final class Jwks {
    private final String text;
    private final @Nullable Object read;

    private Jwks(String text, @Nullable Object read) {
        this.text = text;
        this.read = read;
    }

    /**
     * The keys {@code text} writes. Which of them can be used is for what a token is checked with
     * to say: keys that are no set are refused there as {@code unusable_key}.
     *
     * @throws LunarlightException of kind {@code request} where it is no JSON
     */
    public static Jwks read(String text) {
        Given.here(text, "text");
        try {
            return new Jwks(text, Json.parse(text));
        } catch (IllegalArgumentException refused) {
            throw new LunarlightException(
                    LunarlightException.REQUEST, "the issuer's keys are not JSON");
        }
    }

    /**
     * What is handed over is what was read, so no text of an issuer's writes more of a request.
     *
     * <p>It is public for the kit's own packages, and no part of what an application calls.
     */
    public @Nullable Object written() {
        return read;
    }

    /**
     * The text it was read from, for a call that reads the keys itself.
     *
     * <p>It is public for the kit's own packages, and no part of what an application calls.
     */
    public String text() {
        return text;
    }
}
