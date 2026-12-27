package io.nightworks.lunarlight.hls;

import org.jspecify.annotations.Nullable;

/**
 * An address of a playlist. A signed one is here with its signature, so {@link #toString()} says
 * where it stands and not what it is.
 */
public final class Address {
    private final int line;
    private final Role role;
    private final @Nullable String tag;
    private final @Nullable String attribute;
    private final String written;
    private final String reference;
    private final @Nullable String resolved;

    Address(
            int line,
            Role role,
            @Nullable String tag,
            @Nullable String attribute,
            String written,
            String reference,
            @Nullable String resolved) {
        this.line = line;
        this.role = role;
        this.tag = tag;
        this.attribute = attribute;
        this.written = written;
        this.reference = reference;
        this.resolved = resolved;
    }

    /** Its line, counted from one. */
    public int line() {
        return line;
    }

    /** What it is the address of. */
    public Role role() {
        return role;
    }

    /** The tag it is in, where it is in one. */
    public @Nullable String tag() {
        return tag;
    }

    /** The attribute it is the value of, where it is one. */
    public @Nullable String attribute() {
        return attribute;
    }

    /** The address as it is written, which a rewrite replaces. */
    public String written() {
        return written;
    }

    /** The same, with its variables replaced. */
    public String reference() {
        return reference;
    }

    /** What it stands for, where there is an address to resolve it against. */
    public @Nullable String resolved() {
        return resolved;
    }

    /** Its line and its role. */
    @Override
    public String toString() {
        return role + " at line " + line;
    }

    /** What an address is of. */
    public enum Role {
        /** A segment of a media playlist. */
        SEGMENT,
        /** The playlist of a variant. */
        VARIANT,
        /** What an attribute names, such as a key or a map. */
        ATTRIBUTE
    }
}
