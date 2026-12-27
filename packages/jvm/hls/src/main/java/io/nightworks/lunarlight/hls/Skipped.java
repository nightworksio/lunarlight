package io.nightworks.lunarlight.hls;


/** A line the reader passed over. */
public final class Skipped {
    private final int line;
    private final String reason;

    Skipped(int line, String reason) {
        this.line = line;
        this.reason = reason;
    }

    /** The line, counted from one. */
    public int line() {
        return line;
    }

    /** Why, in the word every language has for it, such as {@code unknown_tag}. */
    public String reason() {
        return reason;
    }

    @Override
    public String toString() {
        return reason + " at line " + line;
    }
}
