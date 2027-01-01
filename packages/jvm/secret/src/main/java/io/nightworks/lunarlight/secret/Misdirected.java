package io.nightworks.lunarlight.secret;

import io.nightworks.lunarlight.LunarlightException;
import io.nightworks.lunarlight.internal.Given;
import io.nightworks.lunarlight.internal.Word;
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

    /**
     * Which secret {@code refused} would take where it may not go, or none where it was refused for
     * anything else: what the engine says beside a refusal of kind {@code misdirected}, such as a
     * dial's or a collector's. An exception that was serialised says it no more.
     */
    public static @Nullable Misdirected of(LunarlightException refused) {
        Given.here(refused, "refused");
        String reason = refused.text("reason");
        return reason == null || !refused.kind().equals("misdirected")
                ? null
                : new Misdirected(
                        Word.read(Kind.values(), reason),
                        refused.text("secret"),
                        refused.text("host"));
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

    /** Why, in the words of the crate's catalog, with the secret's name where it has one. */
    @Override
    public String toString() {
        String said = said(host == null ? "" : host);
        return secret == null ? said : Messages.misdirectedNamed(said, secret);
    }

    private String said(String host) {
        switch (kind) {
            case HOSTLESS:
                return Messages.MISDIRECTED_HOSTLESS;
            case UNLISTED:
                return Messages.misdirectedUnlisted(host);
            default:
                return Messages.misdirectedPlain(host);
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
