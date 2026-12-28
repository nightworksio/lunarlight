package io.nightworks.lunarlight.messageformat;

/** A part of a text that {@link Pseudo#keeping} keeps, by its bytes in UTF-8. */
public final class Range {
    private final long start;
    private final long end;

    private Range(long start, long end) {
        this.start = start;
        this.end = end;
    }

    /**
     * The bytes from {@code start} up to {@code end}, held to the text where it is written.
     *
     * @param start the first byte
     * @param end the first byte after it
     */
    public static Range of(long start, long end) {
        return new Range(start, end);
    }

    /** The first byte. */
    public long start() {
        return start;
    }

    /** The first byte after it. */
    public long end() {
        return end;
    }

    @Override
    public String toString() {
        return start + " to " + end;
    }
}
