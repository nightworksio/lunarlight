package io.nightworks.lunarlight.http;

import io.nightworks.lunarlight.internal.Answer;
import java.util.LinkedHashMap;
import java.util.Map;
import java.util.Objects;
import org.jspecify.annotations.Nullable;

/**
 * One range of bytes a {@code Range} asks for. A position is a {@code long} of 64 bits that is read
 * without a sign where it is past {@link Long#MAX_VALUE}, as {@link Long#toUnsignedString} reads
 * it.
 */
public final class ByteRange {
    private static final String FIRST_NAME = "first";

    private final @Nullable Long first;
    private final @Nullable Long last;
    private final @Nullable Long suffix;

    private ByteRange(@Nullable Long first, @Nullable Long last, @Nullable Long suffix) {
        this.first = first;
        this.last = last;
        this.suffix = suffix;
    }

    /** Every byte from {@code first} on: what a download that goes on asks for. */
    public static ByteRange from(long first) {
        return new ByteRange(first, null, null);
    }

    /** The bytes from {@code first} to {@code last}, both of them included. */
    public static ByteRange of(long first, long last) {
        return new ByteRange(first, last, null);
    }

    /** The last {@code length} bytes. */
    public static ByteRange last(long length) {
        return new ByteRange(null, null, length);
    }

    static ByteRange read(@Nullable Object item) {
        Answer read = Answer.of(item);
        return new ByteRange(
                read.orNone(FIRST_NAME, Ranges::position),
                read.orNone("last", Ranges::position),
                read.orNone("suffix", Ranges::position));
    }

    /** The part of the whole that is sent, which has both its ends. */
    static ByteRange part(@Nullable Object item) {
        Answer read = Answer.of(item);
        return of(read.read(FIRST_NAME, Ranges::position), read.read("last", Ranges::position));
    }

    Map<String, Object> written() {
        Map<String, Object> written = new LinkedHashMap<>();
        put(written, FIRST_NAME, first);
        put(written, "last", last);
        put(written, "suffix", suffix);
        return written;
    }

    private static void put(Map<String, Object> into, String name, @Nullable Long position) {
        if (position != null) {
            into.put(name, Long.toUnsignedString(position));
        }
    }

    /** The first byte, or none where it is the last bytes that are asked for. */
    public @Nullable Long first() {
        return first;
    }

    /** The last byte, or none where every byte from the first on is asked for. */
    public @Nullable Long last() {
        return last;
    }

    /** How many of the last bytes are asked for, or none. */
    public @Nullable Long suffixLength() {
        return suffix;
    }

    @Override
    public boolean equals(@Nullable Object other) {
        return other instanceof ByteRange && written().equals(((ByteRange) other).written());
    }

    @Override
    public int hashCode() {
        return Objects.hash(first, last, suffix);
    }

    @Override
    public String toString() {
        return "bytes " + written();
    }
}
