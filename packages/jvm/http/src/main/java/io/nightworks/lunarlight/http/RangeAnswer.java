package io.nightworks.lunarlight.http;

import org.jspecify.annotations.Nullable;

/** How a server answers a range: its status, its {@code Content-Range} and the part it sends. */
public final class RangeAnswer {
    private final int status;
    private final @Nullable String contentRange;
    private final @Nullable ByteRange part;

    RangeAnswer(int status, @Nullable String contentRange, @Nullable ByteRange part) {
        this.status = status;
        this.contentRange = contentRange;
        this.part = part;
    }

    /** {@code 200}, {@code 206} or {@code 416}. */
    public int status() {
        return status;
    }

    /** The {@code Content-Range} to send, or none. */
    public @Nullable String contentRange() {
        return contentRange;
    }

    /** The bytes to send, or none where the whole is sent or nothing is. */
    public @Nullable ByteRange part() {
        return part;
    }
}
