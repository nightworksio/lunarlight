package io.nightworks.lunarlight.vectors;

import io.nightworks.lunarlight.LunarlightException;
import io.nightworks.lunarlight.internal.Json;
import io.nightworks.lunarlight.openid.IdToken;
import io.nightworks.lunarlight.openid.Jwks;
import io.nightworks.lunarlight.openid.Rules;
import io.nightworks.lunarlight.secret.Secret;
import java.time.Clock;
import java.time.Duration;
import java.time.OffsetDateTime;
import java.time.ZoneOffset;
import java.util.LinkedHashMap;
import java.util.Locale;
import java.util.Map;
import org.jspecify.annotations.Nullable;

/** What {@code openid} answers its vectors. */
final class Tokens {
    private Tokens() {}

    static int all(Vectors vectors) {
        return vectors.answer(
                "openid", "", one -> Vectors.told(Tokens::timed, () -> answer(one.input)));
    }

    /** Which time is not accepted, where a refusal is about one. */
    static Map<String, @Nullable Object> timed(LunarlightException refusal) {
        String timing = refusal.text("timing");
        return timing == null ? new LinkedHashMap<>() : Vectors.field("timing", timing);
    }

    private static Map<String, @Nullable Object> answer(Map<String, @Nullable Object> given) {
        try (IdToken token = checked(given, clock(given.get("now")))) {
            return Vectors.field("id", token.id());
        }
    }

    /** The clock stopped at the instant a vector writes, in either case of its letters. */
    static Clock clock(@Nullable Object now) {
        // RFC 3339 takes a moment in either case of its letters.
        String written = Json.text(now).toUpperCase(Locale.ROOT);
        return Clock.fixed(OffsetDateTime.parse(written).toInstant(), ZoneOffset.UTC);
    }

    /** The token a case writes, checked by its rules: screened first, where it says so. */
    static IdToken checked(Map<String, @Nullable Object> given, Clock clock) {
        Secret token = Secret.of(Json.text(given.get("token")));
        Rules rules = rules(given);
        if (Vectors.holds(given.get("screen"))) {
            IdToken.screen(token, rules, clock);
        }
        return IdToken.check(token, Jwks.read(Json.write(given.get("jwks"))), rules, clock);
    }

    private static Rules rules(Map<String, @Nullable Object> given) {
        Rules rules =
                Rules.of(Json.texts(given.get("issuers")), Json.texts(given.get("audiences")));
        for (Map.Entry<String, @Nullable Object> rule : given.entrySet()) {
            Object value = rule.getValue();
            if (value != null) {
                rules = with(rules, rule.getKey(), value);
            }
        }
        return rules;
    }

    private static Rules with(Rules rules, String name, Object value) {
        switch (name) {
            case "profile":
                return Json.text(value).equals("jwt") ? rules.bearer() : rules;
            case "party":
                return rules.party(Json.text(value));
            case "nonce":
                return rules.nonce(Secret.of(Json.text(value)));
            case "access_token":
                return rules.accessToken(Secret.of(Json.text(value)));
            case "code":
                return rules.code(Secret.of(Json.text(value)));
            case "require_hashes":
                return rules.requireHashes(Json.flag(value));
            case "algorithms":
                return rules.algorithms(Json.texts(value));
            case "leeway":
                return rules.leeway(Duration.ofSeconds(Json.whole(value)));
            case "max_age":
                return rules.maxAge(Duration.ofSeconds(Json.whole(value)));
            case "lifetime":
                return rules.lifetime(Duration.ofSeconds(Json.whole(value)));
            case "fewest_rsa_bits":
                return rules.fewestRsaBits(Json.whole(value));
            case "claims":
                Map<String, String> claims = new LinkedHashMap<>();
                Json.object(value).forEach((claim, held) -> claims.put(claim, Json.text(held)));
                return rules.claims(claims);
            default:
                return rules;
        }
    }
}
