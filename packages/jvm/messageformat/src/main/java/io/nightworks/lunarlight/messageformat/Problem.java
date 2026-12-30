package io.nightworks.lunarlight.messageformat;

import io.nightworks.lunarlight.LunarlightException;
import io.nightworks.lunarlight.internal.Answer;
import io.nightworks.lunarlight.internal.Given;
import io.nightworks.lunarlight.internal.Json;
import java.util.Collections;
import java.util.List;
import org.jspecify.annotations.Nullable;

/**
 * Something wrong with a message, by its kind, the line it starts on and the bytes of the text in
 * UTF-8 it stands at. A message's lines end at {@code \n}, {@code \r\n} and a lone {@code \r}, and
 * a {@code Plural-Forms} header's at {@code \n} and {@code \r\n}, as gettext splits it.
 */
public final class Problem {
    private final String kind;
    private final int line;
    private final int start;
    private final int end;

    private Problem(Answer read) {
        kind = read.text("kind");
        line = read.count("line");
        start = read.count("start");
        end = read.count("end");
    }

    static Problem read(@Nullable Object item) {
        return new Problem(Answer.of(item));
    }

    /** Every problem of a text that {@code refusal} refuses to read, in their order. */
    public static List<Problem> of(LunarlightException refusal) {
        Given.here(refusal, "refusal");
        Object listed = refusal.detail().get("errors");
        return listed == null ? Collections.emptyList() : Json.each(listed, Problem::read);
    }

    /** What is wrong. */
    public String kind() {
        return kind;
    }

    /** The line its first byte is on, from 1. */
    public int line() {
        return line;
    }

    /** The first byte of what is wrong. */
    public int start() {
        return start;
    }

    /** The first byte after it. */
    public int end() {
        return end;
    }

    @Override
    public String toString() {
        return kind + " at line " + line + ", byte " + start;
    }
}
