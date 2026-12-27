package io.nightworks.lunarlight.trace;

import io.nightworks.lunarlight.internal.Given;
import java.util.Collections;
import org.jspecify.annotations.Nullable;

/** How the work of a span went. */
public final class Status {
    /** Nothing is said of it. */
    public static final Status UNSET = new Status("unset", null);

    /** It went well. */
    public static final Status OK = new Status("ok", null);

    private final String code;
    private final @Nullable String words;

    private Status(String code, @Nullable String words) {
        this.code = code;
        this.words = words;
    }

    /** It failed, for the reason {@code words} give, which pass through the redactor. */
    public static Status error(String words) {
        Given.here(words, "words");
        return new Status("error", words);
    }

    Object written() {
        return words == null ? code : Collections.singletonMap(code, words);
    }

    /** Its code alone: the words of an error may say what the redactor takes out. */
    @Override
    public String toString() {
        return code;
    }
}
