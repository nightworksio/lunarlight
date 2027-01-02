package io.nightworks.lunarlight.webhook;

import io.nightworks.lunarlight.LunarlightException;
import io.nightworks.lunarlight.internal.Answer;
import io.nightworks.lunarlight.internal.Given;
import io.nightworks.lunarlight.internal.Json;
import io.nightworks.lunarlight.internal.Moments;
import io.nightworks.lunarlight.internal.Word;
import io.nightworks.lunarlight.openid.IdToken;
import io.nightworks.lunarlight.openid.Jwks;
import io.nightworks.lunarlight.secret.Lent;
import java.time.Clock;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;
import org.jspecify.annotations.Nullable;

/**
 * Microsoft's Bot Framework, whose token comes with what a channel posts to a bot, checked under
 * the rules of {@code openid} and the framework's own.
 */
public final class BotFramework {
    private static final String CHANNEL = "channel";

    private BotFramework() {}

    /**
     * The token the Bot Framework sent with what a channel posted to the bot {@code appId}.
     *
     * <p>Its claim {@code serviceurl} names the service the activity is answered through, which the
     * caller holds the activity's own to. One token comes with every activity for about an hour, so
     * a replay is told by the activity's id and not by this. {@link Verified#of} makes what it
     * proved a delivery.
     *
     * @param channel the channel, such as {@code msteams}, its key must be endorsed for
     * @throws LunarlightException where it is not accepted, of a kind such as {@code unknown_key}
     *     or {@code wrong_audience}
     */
    public static IdToken check(
            Headers headers, Jwks jwks, String appId, String channel, Cloud cloud, Clock clock) {
        Given.here(headers, "headers");
        Given.here(jwks, "jwks");
        Given.here(appId, "appId");
        Given.here(channel, CHANNEL);
        Given.here(cloud, "cloud");
        Given.here(clock, "clock");
        Lent lent = new Lent();
        Map<String, @Nullable Object> request = new LinkedHashMap<>();
        request.put("headers", headers.written(lent));
        request.put("jwks", jwks.written());
        request.put("app_id", appId);
        request.put(CHANNEL, channel);
        request.put("cloud", Word.of(cloud));
        request.put("now", Moments.written(clock.instant()));
        String written = Json.write(request);
        return PackageEngine.ENGINE.run(
                frame ->
                        IdToken.made(
                                frame,
                                frame.call("lunarlight_webhook_check_bot_framework")
                                        .text(written)
                                        .numbers(lent.handles(frame))));
    }

    /**
     * Which of the keys of the framework's set {@code jwks} are endorsed for {@code channel}, such
     * as {@code msteams}.
     *
     * @throws LunarlightException of kind {@code unusable_key} where they are no set
     */
    public static Endorsement endorsement(Jwks jwks, String channel) {
        Given.here(jwks, "jwks");
        Given.here(channel, CHANNEL);
        return new Endorsement(
                PackageEngine.ENGINE.run(
                        frame ->
                                frame.call("lunarlight_webhook_bot_framework_endorsement")
                                        .text(jwks.text())
                                        .text(channel)
                                        .read()));
    }

    /** A cloud of the Bot Framework. */
    public enum Cloud {
        /** The one of everybody. */
        PUBLIC,
        /** The one of the government of the United States. */
        US_GOVERNMENT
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
