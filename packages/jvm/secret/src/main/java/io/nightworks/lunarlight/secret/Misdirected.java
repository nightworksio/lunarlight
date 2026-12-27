package io.nightworks.lunarlight.secret;

import org.jspecify.annotations.Nullable;

/**
 * Why a request is not sent: it would take a bound secret to a host it is not bound to, or in the
 * clear. It holds the secret's name and not its value, so it can be shown.
 */
public final class Misdirected {
    private final Kind kind;
    private final @Nullable String secret;
    private final @Nullable String host;

    Misdirected(Kind kind, @Nullable String secret, @Nullable String host) {
        this.kind = kind;
        this.secret = secret;
        this.host = host;
    }

    /** Why. */
    public Kind kind() {
        return kind;
    }

    /** The secret's name, or none where it has none. */
    public @Nullable String secret() {
        return secret;
    }

    /** The host in the form it is matched in, or none where the URL has none that can be read. */
    public @Nullable String host() {
        return host;
    }

    @Override
    public String toString() {
        String named = secret == null ? "" : ", in the secret " + secret;
        switch (kind) {
            case HOSTLESS:
                return "a secret bound to hosts goes to no URL without a host that is a name or an"
                        + " address every reader finds"
                        + named;
            case UNLISTED:
                return "a secret bound to hosts goes to no other, and "
                        + host
                        + " is not one of them"
                        + named;
            default:
                return "a secret bound to hosts goes over https alone, and the request to "
                        + host
                        + " is plain http"
                        + named;
        }
    }

    /** Why a secret is not sent. */
    public enum Kind {
        /** The URL has no host that every reader of it finds. */
        HOSTLESS,
        /** The host is not one the secret is bound to. */
        UNLISTED,
        /** The host is one, and the request is plain {@code http}. */
        PLAIN
    }
}
