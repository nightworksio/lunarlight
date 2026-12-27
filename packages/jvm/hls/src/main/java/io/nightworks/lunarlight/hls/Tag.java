package io.nightworks.lunarlight.hls;

import java.util.Map;
import org.jspecify.annotations.Nullable;

/** A tag of a playlist. */
public final class Tag {
    private final int line;
    private final String name;
    private final @Nullable String value;
    private final Map<String, String> attributes;

    Tag(int line, String name, @Nullable String value, Map<String, String> attributes) {
        this.line = line;
        this.name = name;
        this.value = value;
        this.attributes = attributes;
    }

    /** Its line, counted from one. */
    public int line() {
        return line;
    }

    /** Its name, such as {@code EXTINF}. */
    public String name() {
        return name;
    }

    /** Its value as it is written, where it has one. */
    public @Nullable String value() {
        return value;
    }

    /** Its attributes in their order, their variables replaced and their quotes kept. */
    public Map<String, String> attributes() {
        return attributes;
    }

    /** Its line and its name, as a value may hold a signed address. */
    @Override
    public String toString() {
        return name + " at line " + line;
    }
}
