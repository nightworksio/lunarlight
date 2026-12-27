package io.nightworks.lunarlight.messageformat;

import io.nightworks.lunarlight.internal.Given;
import io.nightworks.lunarlight.internal.Word;
import java.util.ArrayList;
import java.util.Collections;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;
import org.jspecify.annotations.Nullable;

/** What a function resolves a call to. Each setter answers a copy. */
public final class Resolved {
    private static final String VALUE_NAME = "value";

    private final @Nullable Input value;
    private final Object text;
    private final Map<String, Object> besides;

    private Resolved(@Nullable Input value, Object text, Map<String, Object> besides) {
        this.value = value;
        this.text = text;
        this.besides = besides;
    }

    /** The text {@code text}, which is written as itself and selects nothing. */
    public static Resolved text(String text) {
        Given.here(text, "text");
        return new Resolved(null, text, Collections.emptyMap());
    }

    /**
     * The value another function is handed, with the options it is handed with it, written as
     * {@code text}.
     */
    public static Resolved of(Input value, String text) {
        Given.here(value, VALUE_NAME);
        Given.here(text, "text");
        return new Resolved(value, text, Collections.emptyMap());
    }

    /** The value another function is handed, which cannot be written. */
    public static Resolved unwritten(Input value, FunctionException.Kind why) {
        Given.here(value, VALUE_NAME);
        Given.here(why, "why");
        Object error = Collections.singletonMap("error", Word.of(why));
        return new Resolved(value, error, Collections.emptyMap());
    }

    private Resolved with(String name, Object said) {
        Map<String, Object> more = new LinkedHashMap<>(besides);
        more.put(name, said);
        return new Resolved(value, text, more);
    }

    /** With which way it is written. */
    public Resolved direction(Direction direction) {
        Given.here(direction, "direction");
        return with("direction", Word.of(direction));
    }

    /** The same, by which a variant is chosen. */
    public Resolved selecting() {
        return with("selects", true);
    }

    /** With what is wrong with it though it is an answer. */
    public Resolved errors(List<FunctionException.Kind> errors) {
        Given.here(errors, "errors");
        List<Object> written = new ArrayList<>();
        for (FunctionException.Kind error : errors) {
            written.add(Word.of(error));
        }
        return with("errors", written);
    }

    Object written() {
        if (value == null) {
            return text;
        }
        Map<String, Object> written = new LinkedHashMap<>(besides);
        written.put(VALUE_NAME, Input.written(value.value()));
        written.put("text", text);
        written.put("options", Input.written(value.options()));
        return written;
    }

    /** Which way a value is written. */
    public enum Direction {
        /** From left to right. */
        LTR,
        /** From right to left. */
        RTL
    }
}
