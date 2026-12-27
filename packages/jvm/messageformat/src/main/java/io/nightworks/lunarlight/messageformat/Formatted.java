package io.nightworks.lunarlight.messageformat;

import io.nightworks.lunarlight.internal.Answer;
import java.util.List;
import org.jspecify.annotations.Nullable;

/** A message as it was written. */
public final class Formatted {
    private final String text;
    private final List<@Nullable Object> parts;
    private final List<Problem> problems;

    Formatted(Answer read) {
        text = read.text("text");
        parts = read.each("parts", part -> part);
        problems = read.each("errors", Problem::read);
    }

    /** The text. */
    public String text() {
        return text;
    }

    /**
     * Its parts: a text is itself, and every other a map with one of {@code value},
     * {@code isolate}, {@code fallback}, {@code open}, {@code close} and {@code standalone}, for
     * markup that is drawn and not written.
     */
    public List<@Nullable Object> parts() {
        return parts;
    }

    /** What went wrong while it was written. */
    public List<Problem> problems() {
        return problems;
    }

    /** The text. */
    @Override
    public String toString() {
        return text;
    }
}
