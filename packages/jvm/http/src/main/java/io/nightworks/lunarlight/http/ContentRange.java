package io.nightworks.lunarlight.http;

import io.nightworks.lunarlight.internal.Answer;
import org.jspecify.annotations.Nullable;

/**
 * What a {@code Content-Range} says: which part of a whole an answer holds. A number past {@link
 * Long#MAX_VALUE} is read without a sign, as a {@link ByteRange} reads one.
 */
public final class ContentRange {
    private final @Nullable Long first;
    private final @Nullable Long last;
    private final @Nullable Long complete;
    private final String written;

    ContentRange(Answer read) {
        first = read.orNone("first", Ranges::position);
        last = read.orNone("last", Ranges::position);
        complete = read.orNone("complete", Ranges::position);
        written = read.text("written");
    }

    /** The first byte of the part, or none in a {@code 416}, which holds none. */
    public @Nullable Long first() {
        return first;
    }

    /** The last byte of the part, or none in a {@code 416}. */
    public @Nullable Long last() {
        return last;
    }

    /** The length of the whole, where it is known. */
    public @Nullable Long complete() {
        return complete;
    }

    /** The value of the header, as every language writes it. */
    @Override
    public String toString() {
        return written;
    }

    @Override
    public boolean equals(@Nullable Object other) {
        return other instanceof ContentRange && written.equals(((ContentRange) other).written);
    }

    @Override
    public int hashCode() {
        return written.hashCode();
    }
}
