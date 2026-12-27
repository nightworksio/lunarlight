package io.nightworks.lunarlight.messageformat;

import io.nightworks.lunarlight.internal.Answer;
import io.nightworks.lunarlight.internal.Json;
import org.jspecify.annotations.Nullable;

/** What someone should look at in a message that is read, such as a plural category it lacks. */
public final class Finding {
    private final String kind;
    private final String name;
    private final int start;
    private final int end;
    private final @Nullable String meant;

    private Finding(Answer read) {
        kind = read.text("kind");
        name = read.text("name");
        start = read.count("start");
        end = read.count("end");
        meant = read.omissible("meant", Json::text);
    }

    static Finding read(@Nullable Object item) {
        return new Finding(Answer.of(item));
    }

    /** What it is. */
    public String kind() {
        return kind;
    }

    /** What it is about, such as an argument's name. */
    public String name() {
        return name;
    }

    /** The first byte of its place, in UTF-8. */
    public int start() {
        return start;
    }

    /** The first byte after it. */
    public int end() {
        return end;
    }

    /** The plural category a slip of a key most likely meant, or none. */
    public @Nullable String meant() {
        return meant;
    }

    @Override
    public String toString() {
        return kind + " of " + name + " at " + start;
    }
}
