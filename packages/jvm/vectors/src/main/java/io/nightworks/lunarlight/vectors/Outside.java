package io.nightworks.lunarlight.vectors;

import io.nightworks.lunarlight.LunarlightException;
import io.nightworks.lunarlight.egress.Dial;
import io.nightworks.lunarlight.egress.Egress;
import io.nightworks.lunarlight.egress.Handshake;
import io.nightworks.lunarlight.egress.Opened;
import io.nightworks.lunarlight.egress.Passed;
import io.nightworks.lunarlight.egress.Policy;
import io.nightworks.lunarlight.egress.Resolver;
import io.nightworks.lunarlight.internal.Json;
import io.nightworks.lunarlight.internal.Word;
import io.nightworks.lunarlight.secret.Misdirected;
import io.nightworks.lunarlight.secret.Secret;
import io.nightworks.lunarlight.secret.SecretText;
import io.nightworks.lunarlight.vectors.Vectors.Case;
import java.io.IOException;
import java.util.Collections;
import java.util.Locale;
import java.util.Map;
import java.util.Objects;
import org.jspecify.annotations.Nullable;

/**
 * What {@code egress} answers its vectors: the dials, the handshakes and the internal ranges. A
 * proxy and a list of pins are for a host that speaks to one itself, and are marked as the bridge's
 * to pass over; a tunnel and a request through the policy are marked as the crate's alone.
 */
final class Outside {
    private Outside() {}

    static int all(Vectors vectors) {
        return vectors.answer("egress", "", Outside::answered);
    }

    /** What the package answers {@code one}, by its kind. */
    private static Object answered(Case one) {
        switch (one.part(0)) {
            case "dial":
            case "handshake":
                return judged(one);
            case "ranges":
                return Vectors.field("ok", Egress.internalRanges());
            default:
                throw new IllegalArgumentException("no such kind of case");
        }
    }

    private static Object judged(Case one) {
        return Vectors.told(
                refused -> misdirected(one, refused),
                () -> {
                    try (Egress egress = new Egress(policy(one))) {
                        return one.part(0).equals("dial")
                                ? dialed(one, egress)
                                : opened(one, egress);
                    }
                });
    }

    /** Why a secret is not sent, beside the kind, which names the secret the vector binds. */
    private static Map<String, @Nullable Object> misdirected(
            Case one, LunarlightException refused) {
        Misdirected why = Misdirected.of(refused);
        if (why == null) {
            return Collections.emptyMap();
        }
        Object name = Json.object(one.input.get("bound")).get("name");
        if (!Objects.equals(name, why.secret())) {
            throw new IllegalStateException("the refusal names another secret");
        }
        return Vectors.field("reason", Word.of(why.kind()));
    }

    private static Policy policy(Case one) {
        Map<String, @Nullable Object> given = Json.object(one.input.get("policy"));
        Policy policy = Policy.STANDARD;
        if (given.get("outward") != null) {
            String outward = Json.text(given.get("outward")).toUpperCase(Locale.ROOT);
            policy = policy.outward(Policy.Outward.valueOf(outward));
        }
        if (given.get("hosts") != null) {
            policy = policy.hosts(Json.texts(given.get("hosts")));
        }
        if (given.get("special_use") != null) {
            String use = Json.text(given.get("special_use")).toUpperCase(Locale.ROOT);
            policy = policy.specialUse(Policy.SpecialUse.valueOf(use));
        }
        if (given.get("one_label") != null) {
            policy = policy.oneLabel(Json.texts(given.get("one_label")));
        }
        if (given.get("own") != null) {
            policy = policy.own(Json.texts(given.get("own")));
        }
        return policy;
    }

    /** The names of a case: the addresses one stands for, or a text where it cannot be asked. */
    private static Resolver names(Case one) {
        Object names = one.input.get("names");
        return host -> {
            if (names != null) {
                for (Map.Entry<String, @Nullable Object> name : Json.object(names).entrySet()) {
                    if (name.getKey().equalsIgnoreCase(host)) {
                        if (name.getValue() instanceof String) {
                            throw new IOException(Json.text(name.getValue()));
                        }
                        return Json.texts(name.getValue());
                    }
                }
            }
            return Collections.emptyList();
        };
    }

    private static Object dialed(Case one, Egress egress) {
        Dial dial = Dial.of(one.text("host"), Json.count(one.input.get("port")));
        if (Vectors.holds(one.input.get("tls"))) {
            dial = dial.tls();
        }
        if (Vectors.holds(one.input.get("cleartext"))) {
            dial = dial.cleartext();
        }
        if (one.input.get("bound") != null) {
            dial = dial.writes(Vectors.bound("hunter2", one.input.get("bound")));
        }
        if (one.input.get("held") != null) {
            dial = dial.held(Json.texts(one.input.get("held")));
        }
        Passed passed = egress.dialing(dial, names(one));
        Map<String, @Nullable Object> shown = Vectors.field("host", passed.host());
        shown.put("addresses", passed.addresses());
        return shown;
    }

    private static Object opened(Case one, Egress egress) {
        Handshake handshake = Handshake.of(SecretText.of(one.text("url")));
        if (Vectors.holds(one.input.get("signed"))) {
            Secret signature = Vectors.bound("hunter2", one.input.get("bound"));
            handshake = handshake.header("authorization", SecretText.of(signature));
        }
        if (Vectors.holds(one.input.get("cleartext"))) {
            handshake = handshake.cleartext();
        }
        if (one.input.get("held") != null) {
            handshake = handshake.held(Json.texts(one.input.get("held")));
        }
        Opened opened = egress.opening(handshake, names(one));
        Map<String, @Nullable Object> shown = Vectors.field("url", opened.url().expose());
        shown.put("addresses", opened.addresses());
        return shown;
    }
}
