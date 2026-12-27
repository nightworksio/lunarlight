package io.nightworks.lunarlight.webhook;

import io.nightworks.lunarlight.internal.Given;
import io.nightworks.lunarlight.internal.Unshown;
import io.nightworks.lunarlight.secret.Lent;
import io.nightworks.lunarlight.secret.Secret;
import io.nightworks.lunarlight.secret.SecretText;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.Collections;
import java.util.List;
import java.util.Map;
import org.jspecify.annotations.Nullable;

/**
 * The headers a delivery arrived with, in their order, one of them more than once where it came so.
 * The value of an {@code Authorization} is lent as a credential, and none is printed.
 */
public final class Headers {
    /** None yet. */
    public static final Headers NONE = new Headers(Collections.emptyList());

    private final Unshown<List<List<String>>> pairs;

    private Headers(List<List<String>> pairs) {
        this.pairs = new Unshown<>(pairs);
    }

    /**
     * Those of {@code headers}, as {@code HttpHeaders.map()} and most servers hand them out. A
     * status line under no name is passed over.
     */
    public static Headers of(Map<@Nullable String, List<String>> headers) {
        Given.headers(headers, "headers");
        List<List<String>> pairs = new ArrayList<>();
        for (Map.Entry<@Nullable String, List<String>> header : headers.entrySet()) {
            String name = header.getKey();
            if (name != null) {
                for (String value : header.getValue()) {
                    pairs.add(Arrays.asList(name, value));
                }
            }
        }
        return new Headers(pairs);
    }

    /** With one more after those before it. */
    public Headers and(String name, String value) {
        Given.here(name, "name");
        Given.here(value, "value");
        List<List<String>> more = new ArrayList<>(pairs.get());
        more.add(Arrays.asList(name, value));
        return new Headers(more);
    }

    List<Object> written(Lent lent) {
        List<Object> written = new ArrayList<>();
        for (List<String> pair : pairs.get()) {
            String name = pair.get(0);
            Object value = pair.get(1);
            if (name.equalsIgnoreCase("authorization")) {
                value = lent.pieces(SecretText.of(Secret.of(pair.get(1))));
            }
            written.add(Arrays.asList(name, value));
        }
        return written;
    }

    /** Their names. */
    @Override
    public String toString() {
        List<String> names = new ArrayList<>();
        for (List<String> pair : pairs.get()) {
            names.add(pair.get(0));
        }
        return names.toString();
    }
}
