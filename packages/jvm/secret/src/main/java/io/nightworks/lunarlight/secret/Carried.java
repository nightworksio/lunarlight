package io.nightworks.lunarlight.secret;

import org.jspecify.annotations.Nullable;

/**
 * A bound secret something carries, by its name and its hosts alone: what a request keeps of a
 * secret written into bytes, such as a body. It holds no value, so it can be shown.
 */
public final class Carried {
    private final @Nullable String name;
    private final Bound bound;

    Carried(@Nullable String name, Bound bound) {
        this.name = name;
        this.bound = bound;
    }

    /** The secret's name, or none where it has none. */
    public @Nullable String name() {
        return name;
    }

    /** Where it may be sent. */
    public Bound bound() {
        return bound;
    }

    /** Why it may not be sent there, as {@link Secret#misdirected} says of the secret. */
    public @Nullable Misdirected misdirected(@Nullable String host, boolean secure) {
        return bound.misdirected(name, host, secure);
    }

    @Override
    public String toString() {
        return (name == null ? "a secret " : name + ", ") + bound;
    }
}
