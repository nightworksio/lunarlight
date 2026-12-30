package io.nightworks.lunarlight.vectors;

import io.nightworks.lunarlight.internal.Json;
import io.nightworks.lunarlight.internal.Word;
import io.nightworks.lunarlight.openid.IdToken;
import io.nightworks.lunarlight.openid.Jwks;
import io.nightworks.lunarlight.secret.Secret;
import io.nightworks.lunarlight.vectors.Vectors.Case;
import io.nightworks.lunarlight.webhook.BotFramework;
import io.nightworks.lunarlight.webhook.Delivery;
import io.nightworks.lunarlight.webhook.Headers;
import io.nightworks.lunarlight.webhook.Key;
import io.nightworks.lunarlight.webhook.PushedToken;
import io.nightworks.lunarlight.webhook.Scheme;
import io.nightworks.lunarlight.webhook.Seen;
import io.nightworks.lunarlight.webhook.Signing;
import io.nightworks.lunarlight.webhook.Verified;
import java.math.BigDecimal;
import java.math.BigInteger;
import java.time.Clock;
import java.time.Duration;
import java.time.Instant;
import java.time.OffsetDateTime;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.HashSet;
import java.util.List;
import java.util.Locale;
import java.util.Map;
import java.util.Set;
import org.jspecify.annotations.Nullable;

/** What {@code webhook} answers its vectors. */
final class Webhooks {
    private Webhooks() {}

    static int all(Vectors vectors) {
        return vectors.answer(
                "webhook", "", one -> Vectors.told(Tokens::timed, () -> answer(one)));
    }

    private static Object answer(Case one) {
        Map<String, @Nullable Object> given = one.input;
        if (given.containsKey("endorsement")) {
            Map<String, @Nullable Object> asked = Json.object(given.get("endorsement"));
            BotFramework.Endorsement sorted =
                    BotFramework.endorsement(jwks(asked), text(asked, "channel"));
            Map<String, @Nullable Object> shown = Vectors.field("endorsed", sorted.endorsed());
            shown.put("passed_over", sorted.passedOver());
            return shown;
        }
        if (given.containsKey("sign")) {
            List<Object> headers = new ArrayList<>();
            signing(Json.object(given.get("sign")))
                    .headers()
                    .forEach((name, value) -> headers.add(Arrays.asList(name, value)));
            return headers;
        }
        try (Verified verified = delivered(one)) {
            Verified accepted = verified;
            if (given.containsKey("seen")) {
                Instant now = moment(given.get("now"));
                accepted = verified.once(new Store(Json.texts(given.get("seen"))), now);
            }
            if (!accepted.scheme().equals(scheme(given))) {
                throw new IllegalStateException("checked under " + accepted.scheme());
            }
            Map<String, @Nullable Object> shown =
                    Vectors.field("proof", Word.of(accepted.proof()));
            shown.put("id", accepted.id());
            shown.put("key", accepted.key());
            shown.put("digest", accepted.digest());
            return shown;
        }
    }

    /** The name of the scheme a case is checked under. */
    private static String scheme(Map<String, @Nullable Object> given) {
        if (given.get("vendor") != null) {
            return text(given, "vendor");
        }
        Object own = given.get("scheme");
        return own == null ? "openid" : text(Json.object(own), "header");
    }

    private static String text(Map<String, @Nullable Object> given, String name) {
        return Json.text(given.get(name));
    }

    private static Instant moment(@Nullable Object written) {
        // RFC 3339 takes a moment in either case of its letters.
        return OffsetDateTime.parse(Json.text(written).toUpperCase(Locale.ROOT)).toInstant();
    }

    private static Clock clock(Case one) {
        return Tokens.clock(one.input.get("now"));
    }

    private static Jwks jwks(Map<String, @Nullable Object> given) {
        return Jwks.read(Json.write(given.get("jwks")));
    }

    private static Headers headers(Case one) {
        Headers headers = Headers.NONE;
        for (Object item : Json.list(one.input.get("headers"))) {
            List<String> pair = Json.pair(item);
            headers = headers.and(pair.get(0), pair.get(1));
        }
        return headers;
    }

    private static Scheme read(Map<String, @Nullable Object> given) {
        if (given.get("vendor") != null) {
            return Scheme.of(text(given, "vendor"));
        }
        Map<String, @Nullable Object> own = Json.object(given.get("scheme"));
        String header = text(own, "header");
        switch (text(own, "kind")) {
            case "body":
                return Scheme.body(
                        header, text(own, "prefix"), text(own, "hash"), text(own, "encoding"));
            case "stamped":
                return Scheme.stamped(header, Vectors.textOrNone(own.get("label")));
            default:
                return Scheme.token(header);
        }
    }

    private static Key key(@Nullable Object written) {
        Map<String, @Nullable Object> given = Json.object(written);
        Key key =
                given.get("pem") == null
                        ? Key.of(Secret.of(text(given, "secret")))
                        : Key.ofPrivate(Secret.of(text(given, "pem")));
        return given.get("id") == null ? key : key.id(text(given, "id"));
    }

    private static Verified delivered(Case one) {
        Map<String, @Nullable Object> given = one.input;
        if (given.containsKey("openid")) {
            Map<String, @Nullable Object> held = Json.object(given.get("openid"));
            return PushedToken.verify(
                    headers(one),
                    jwks(held),
                    text(held, "audience"),
                    text(held, "email"),
                    clock(one));
        }
        if (given.containsKey("id_token")) {
            Map<String, @Nullable Object> held = Json.object(given.get("id_token"));
            try (IdToken checked = Tokens.checked(held, clock(one))) {
                return Verified.of(checked);
            }
        }
        if (given.containsKey("bot_framework")) {
            Map<String, @Nullable Object> held = Json.object(given.get("bot_framework"));
            String cloud = Vectors.textOrNone(held.get("cloud"));
            try (IdToken checked =
                    BotFramework.check(
                            headers(one),
                            jwks(held),
                            text(held, "app_id"),
                            text(held, "channel"),
                            cloud == null
                                    ? BotFramework.Cloud.PUBLIC
                                    : BotFramework.Cloud.valueOf(cloud.toUpperCase(Locale.ROOT)),
                            clock(one))) {
                return Verified.of(checked);
            }
        }
        Delivery delivery =
                Delivery.of(read(given), headers(one), one.body("body")).clock(clock(one));
        for (Object key : Json.list(given.get("keys"))) {
            delivery.key(key(key));
        }
        if (given.get("url") != null) {
            String method = Vectors.textOrNone(given.get("method"));
            delivery.sentTo(method == null ? "POST" : method, text(given, "url"));
        }
        if (given.get("tolerance") != null) {
            delivery.tolerance(Duration.ofSeconds(within(given.get("tolerance"), Long.MAX_VALUE)));
        }
        if (given.get("most_signatures") != null) {
            long most = within(given.get("most_signatures"), Integer.MAX_VALUE);
            delivery.mostSignatures((int) most);
        }
        return delivery.verify();
    }

    /** The number a case writes without its fraction, or {@code most} to either side. */
    private static long within(@Nullable Object written, long most) {
        BigInteger whole = new BigDecimal(String.valueOf(written)).toBigInteger();
        BigInteger bound = BigInteger.valueOf(most);
        return whole.min(bound).max(bound.negate()).longValue();
    }

    private static Signing signing(Map<String, @Nullable Object> given) {
        Signing signing =
                Signing.of(
                        read(given),
                        key(given.get("key")),
                        Vectors.body(given, "body"),
                        moment(given.get("at")));
        if (given.get("id") != null) {
            signing.id(text(given, "id"));
        }
        if (given.get("url") != null) {
            String method = Vectors.textOrNone(given.get("method"));
            signing.sentTo(method == null ? "POST" : method, text(given, "url"));
        }
        return signing;
    }

    /** A store of what was seen, in memory. */
    private static final class Store implements Seen<RuntimeException> {
        private final Set<String> held;

        private Store(List<String> ids) {
            held = new HashSet<>(ids);
        }

        @Override
        public boolean insert(String id, Instant until) {
            return held.add(id);
        }

        @Override
        public void release(String id) {
            held.remove(id);
        }
    }
}
