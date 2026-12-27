package io.nightworks.lunarlight.internal;

import java.util.Map;
import java.util.Objects;
import org.jspecify.annotations.Nullable;

/**
 * What a public method does first with each parameter that may not be null. An annotation tells a
 * compiler alone, and a null in a request reads as something that is not asked for: a check whose
 * value went missing would be switched off, and nobody told.
 */
public final class Given {
    private Given() {}

    /**
     * Refuses a null, and one anywhere in the list, the array or the map {@code value} is.
     *
     * @throws NullPointerException which says {@code name}, the parameter's
     */
    public static void here(@Nullable Object value, String name) {
        itself(value, name);
        if (value instanceof Iterable) {
            for (Object item : (Iterable<?>) value) {
                here(item, name);
            }
        } else if (value instanceof Object[]) {
            for (Object item : (Object[]) value) {
                here(item, name);
            }
        } else if (value instanceof Map) {
            for (Map.Entry<?, ?> member : ((Map<?, ?>) value).entrySet()) {
                here(member.getKey(), name);
                here(member.getValue(), name);
            }
        }
    }

    /** The same of headers as a client of Java's hands them out: a status line has no name. */
    public static void headers(@Nullable Map<?, ?> value, String name) {
        itself(value, name);
        if (value != null) {
            for (Object values : value.values()) {
                here(values, name);
            }
        }
    }

    /** The same of what may hold a null, though it is none. */
    public static void itself(@Nullable Object value, String name) {
        Objects.requireNonNull(value, name);
    }
}
