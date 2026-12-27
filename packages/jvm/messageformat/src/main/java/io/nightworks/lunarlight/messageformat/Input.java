package io.nightworks.lunarlight.messageformat;

import io.nightworks.lunarlight.LunarlightException;
import io.nightworks.lunarlight.internal.Answer;
import io.nightworks.lunarlight.internal.Given;
import io.nightworks.lunarlight.internal.Json;
import java.util.ArrayList;
import java.util.Collection;
import java.util.Collections;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;
import org.jspecify.annotations.Nullable;

/**
 * A value of a message, with the options the function that resolved it hands on: a text, a list of
 * texts or a {@link MessageNumber}.
 */
public final class Input {
    private static final String VALUE_NAME = "value";

    private final Object value;
    private final Map<String, Input> options;

    private Input(Object value, Map<String, Input> options) {
        this.value = value;
        this.options = options;
    }

    /**
     * The value {@code value}: a {@code String}, a collection of them, a {@link MessageNumber}, or
     * a number of Java's as it writes itself.
     *
     * @throws LunarlightException of kind {@code request} where it is none of those
     */
    public static Input of(Object value) {
        Given.here(value, VALUE_NAME);
        written(value);
        return new Input(value, Collections.emptyMap());
    }

    /** With an option, by its name. */
    public Input option(String name, Input option) {
        Given.here(name, "name");
        Given.here(option, "option");
        Map<String, Input> more = new LinkedHashMap<>(options);
        more.put(name, option);
        return new Input(value, more);
    }

    static Input read(@Nullable Object item) {
        Answer read = Answer.of(item);
        return new Input(read.read(VALUE_NAME, Input::value), read.read("options", Input::options));
    }

    static Map<String, Input> options(@Nullable Object read) {
        Map<String, Input> options = new LinkedHashMap<>();
        Json.object(read).forEach((name, option) -> options.put(name, read(option)));
        return Collections.unmodifiableMap(options);
    }

    private static Object value(Object read) {
        if (read instanceof Map) {
            return new MessageNumber(Answer.of(read).text("number"));
        }
        return read instanceof List ? Json.texts(read) : Json.text(read);
    }

    /** A value as the engine reads one. */
    static Object written(@Nullable Object value) {
        if (value instanceof MessageNumber) {
            return Collections.singletonMap("number", value.toString());
        }
        if (value instanceof String) {
            return value;
        }
        if (value instanceof Number) {
            boolean finite =
                    !(value instanceof Double || value instanceof Float)
                            || Double.isFinite(((Number) value).doubleValue());
            if (!finite) {
                throw refused("a number that is not finite");
            }
            return value;
        }
        if (value instanceof Collection) {
            List<Object> texts = new ArrayList<>();
            for (Object text : (Collection<?>) value) {
                if (!(text instanceof String)) {
                    throw refused("a list of anything else");
                }
                texts.add(text);
            }
            return texts;
        }
        throw refused(value == null ? "nothing" : value.getClass().getName());
    }

    private static LunarlightException refused(String what) {
        return new LunarlightException(
                LunarlightException.REQUEST,
                "a message takes a text, a list of texts or a number, and not " + what);
    }

    static Map<String, Object> written(Map<String, Input> options) {
        Map<String, Object> written = new LinkedHashMap<>();
        options.forEach(
                (name, option) -> {
                    Map<String, Object> each = new LinkedHashMap<>();
                    each.put(VALUE_NAME, written(option.value));
                    each.put("options", written(option.options));
                    written.put(name, each);
                });
        return written;
    }

    /** The value: a {@code String}, a {@code List} of them or a {@link MessageNumber}. */
    public Object value() {
        return value;
    }

    /** The options, by name. */
    public Map<String, Input> options() {
        return options;
    }

    @Override
    public String toString() {
        return value.toString();
    }
}
