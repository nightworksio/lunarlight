package io.nightworks.lunarlight.redact;

import io.nightworks.lunarlight.internal.Given;
import io.nightworks.lunarlight.secret.Lent;
import io.nightworks.lunarlight.secret.Secret;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.Collection;
import java.util.Collections;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;
import org.jspecify.annotations.Nullable;

/**
 * What a redactor takes out. Anything left unsaid is what ships, since forgetting a rule must not
 * be how a token is logged. Each setter answers a copy.
 */
public final class Rules {
    /**
     * What ships: the marker {@code [REDACTED]}, the keys of {@link Keys#CREDENTIALS} and {@link
     * Keys#PRIVATE_CONTENT}, and the shapes of {@link Shape#standard()}.
     */
    public static final Rules STANDARD =
            new Rules(Collections.emptyMap(), new ArrayList<>(), new ArrayList<>(), null);

    private final Map<String, Object> written;
    private final List<Secret> known;
    private final List<Secret> handed;
    private final @Nullable Secret markerKey;

    private Rules(
            Map<String, Object> written,
            List<Secret> known,
            List<Secret> handed,
            @Nullable Secret markerKey) {
        this.written = written;
        this.known = known;
        this.handed = handed;
        this.markerKey = markerKey;
    }

    private Rules with(String name, Object value) {
        Map<String, Object> changed = new LinkedHashMap<>(written);
        changed.put(name, value);
        return new Rules(changed, known, handed, markerKey);
    }

    private static List<Secret> longer(List<Secret> secrets, Secret... more) {
        List<Secret> all = new ArrayList<>(secrets);
        all.addAll(Arrays.asList(more));
        return all;
    }

    /** With what stands in place of what is taken out. */
    public Rules marker(String marker) {
        Given.here(marker, "marker");
        return with("marker", marker);
    }

    /**
     * With each known value that has a name written as {@code [REDACTED:NAME]}, so a log says which
     * secret was withheld. A name that is not 1 to 64 ASCII letters, digits, {@code -}, {@code .}
     * and {@code _} is not shown.
     */
    public Rules namingKnown() {
        return with("named_known", true);
    }

    /** With the keys whose values are taken out, in place of those that ship. */
    public Rules keys(Keys keys) {
        Given.here(keys, "keys");
        return with("keys", keys.written());
    }

    /** With the shapes whose matches are taken out, in place of those that ship. */
    public Rules shapes(Collection<Shape> shapes) {
        Given.here(shapes, "shapes");
        List<Object> all = new ArrayList<>();
        for (Shape shape : shapes) {
            all.add(shape.written());
        }
        return with("shapes", all);
    }

    /** With values to take out wherever they stand, beside those before them. */
    public Rules known(Secret... secrets) {
        Given.here(secrets, "secrets");
        return new Rules(written, longer(known, secrets), handed, markerKey);
    }

    /**
     * With the keys under which the name of a secret, such as {@code SERVER_TOKEN}, and a marker
     * that names one are left. A name is told by its form alone, as {@link Redactor#isReference}
     * tells it, so name only the keys whose value is a name in what is redacted: a password in
     * capitals would be left as one.
     */
    public Rules references(Keys keys) {
        Given.here(keys, "keys");
        return with("references", keys.written());
    }

    /**
     * With values a person is shown on purpose, such as a token made for them, each left where it
     * stands alone. Where one is glued to more, it goes as that goes. {@link Learned} refuses
     * them.
     */
    public Rules handed(Secret... secrets) {
        Given.here(secrets, "secrets");
        return new Rules(written, known, longer(handed, secrets), markerKey);
    }

    /**
     * With each marker drawn from the value it stands for, as {@code [REDACTED:~1f0c9ae2]}, so a
     * reader sees that two places held one secret. It is an HMAC under {@code key} cut to 32 bits:
     * whoever holds the key can try guesses against it, and nobody else. The key is 32 random
     * bytes or more, or it is refused as {@code marker_key}.
     */
    public Rules markerKey(Secret key) {
        Given.here(key, "key");
        return new Rules(written, known, handed, key);
    }

    /** The rules as the engine reads them, their secrets lent through {@code lent}. */
    Map<String, Object> written(Lent lent) {
        Map<String, Object> whole = new LinkedHashMap<>(written);
        whole.put("known", places(known, lent));
        if (!handed.isEmpty()) {
            whole.put("handed", places(handed, lent));
        }
        if (markerKey != null) {
            whole.put("marker_key", lent.place(markerKey));
        }
        return whole;
    }

    private static List<Object> places(List<Secret> secrets, Lent lent) {
        List<Object> places = new ArrayList<>();
        for (Secret secret : secrets) {
            places.add(lent.place(secret));
        }
        return places;
    }
}
