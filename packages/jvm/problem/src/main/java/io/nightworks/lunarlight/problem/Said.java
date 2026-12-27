package io.nightworks.lunarlight.problem;

import io.nightworks.lunarlight.internal.Answer;
import org.jspecify.annotations.Nullable;

/** A problem said once, however often it came. */
public final class Said {
    private final String code;
    private final String what;
    private final long times;
    private final @Nullable String often;

    Said(Answer read) {
        code = read.text("code");
        what = read.text("what");
        times = read.whole("times");
        often = read.textOrNone("said");
    }

    /** Its code. */
    public String code() {
        return code;
    }

    /** What happened. */
    public String what() {
        return what;
    }

    /** How many times it came. */
    public long times() {
        return times;
    }

    /** How often it came in words, or none where it came once. */
    public @Nullable String often() {
        return often;
    }

    @Override
    public String toString() {
        return code + ": " + what + (often == null ? "" : " " + often);
    }
}
