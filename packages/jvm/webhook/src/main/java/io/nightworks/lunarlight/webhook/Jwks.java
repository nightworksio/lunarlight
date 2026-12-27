package io.nightworks.lunarlight.webhook;

import io.nightworks.lunarlight.LunarlightException;
import io.nightworks.lunarlight.internal.Answer;
import io.nightworks.lunarlight.internal.FullEngine;
import io.nightworks.lunarlight.internal.Given;
import io.nightworks.lunarlight.internal.Json;
import java.util.List;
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
     * The keys {@code text} writes. Which of them can be used is for {@link #check()} to say, and
     * for what a token is checked with.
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
     * Refuses keys no token can be checked with, where they are read rather than where they are
     * used.
     *
     * @throws LunarlightException of kind {@code unusable_key}
     */
    public void check() {
        FullEngine.run(
                frame -> {
                    frame.call("lunarlight_webhook_check_jwks").text(text).done();
                    return null;
                });
    }

    /**
     * Which of the Bot Framework's keys are endorsed for {@code channel}, such as {@code msteams}.
     *
     * @throws LunarlightException of kind {@code unusable_key} where they are no set
     */
    public Endorsement endorsement(String channel) {
        Given.here(channel, "channel");
        return new Endorsement(
                FullEngine.run(
                        frame ->
                                frame.call("lunarlight_webhook_bot_framework_endorsement")
                                        .text(text)
                                        .text(channel)
                                        .read()));
    }

    /** What is handed over is what was read, so no text of an issuer's writes more of a request. */
    @Nullable Object written() {
        return read;
    }

    /** The keys of the Bot Framework's set, sorted by a channel. */
    public static final class Endorsement {
        private final List<@Nullable String> endorsed;
        private final List<String> passedOver;

        private Endorsement(@Nullable Object answer) {
            Answer read = Answer.of(answer);
            endorsed = read.each("endorsed", id -> id == null ? null : Json.text(id));
            passedOver = read.read("passed_over", Json::texts);
        }

        /** The ids of the keys endorsed for the channel, null for one that names none. */
        public List<@Nullable String> endorsed() {
            return endorsed;
        }

        /**
         * The ids of the keys published for other channels alone. A token that names one, as {@link
         * IdToken.Screened#keyId()} has it, is no sign to fetch the set again.
         */
        public List<String> passedOver() {
            return passedOver;
        }
    }
}
