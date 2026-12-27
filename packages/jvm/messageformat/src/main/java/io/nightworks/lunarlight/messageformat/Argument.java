package io.nightworks.lunarlight.messageformat;

import io.nightworks.lunarlight.internal.Answer;
import io.nightworks.lunarlight.internal.Json;
import java.util.List;
import org.jspecify.annotations.Nullable;

/** An argument of a message: what it is taken for, and the first place it stands. */
public final class Argument {
    private final List<String> kinds;
    private final int start;
    private final int end;

    Argument(@Nullable Object item) {
        Answer read = Answer.of(item);
        kinds = read.read("kinds", Json::texts);
        start = read.count("start");
        end = read.count("end");
    }

    /** The kinds of value it is taken for, such as {@code number}. */
    public List<String> kinds() {
        return kinds;
    }

    /** The first byte of its place, in UTF-8. */
    public int start() {
        return start;
    }

    /** The first byte after it. */
    public int end() {
        return end;
    }

    @Override
    public String toString() {
        return kinds.toString();
    }
}
