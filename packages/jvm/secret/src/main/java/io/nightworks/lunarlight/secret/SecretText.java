package io.nightworks.lunarlight.secret;

import io.nightworks.lunarlight.internal.Given;
import io.nightworks.lunarlight.internal.Unshown;
import java.util.ArrayList;
import java.util.Collections;
import java.util.List;
import java.util.function.Function;
import org.jspecify.annotations.Nullable;

/**
 * A text that may carry credentials, such as the address of a signed playlist. Printed, each secret
 * of it is redacted and the rest is there to read.
 */
public final class SecretText {
    /** Each piece is a {@link String} or a {@link Secret}. Shown nowhere, as a value is. */
    private final Unshown<List<Object>> pieces;

    private SecretText(List<Object> pieces) {
        this.pieces = new Unshown<>(Collections.unmodifiableList(pieces));
    }

    /** The text {@code text}, which carries no credential. */
    public static SecretText of(String text) {
        Given.here(text, "text");
        return new SecretText(new ArrayList<>(Collections.singletonList(text)));
    }

    /** A text that is a credential whole. */
    public static SecretText of(Secret secret) {
        Given.here(secret, "secret");
        return new SecretText(new ArrayList<>(Collections.singletonList(secret)));
    }

    /** This text and {@code text} after it. */
    public SecretText and(String text) {
        Given.here(text, "text");
        return followedBy(text);
    }

    /** This text and {@code secret} after it. */
    public SecretText and(Secret secret) {
        Given.here(secret, "secret");
        return followedBy(secret);
    }

    private SecretText followedBy(Object piece) {
        List<Object> longer = new ArrayList<>(pieces.get());
        longer.add(piece);
        return new SecretText(longer);
    }

    /** The text whole, its credentials in it. */
    public String expose() {
        return redactedWith(Secret::exposeText);
    }

    /** The text with what {@code standIn} answers for each secret in its place. */
    public String redactedWith(Function<Secret, String> standIn) {
        Given.here(standIn, "standIn");
        StringBuilder text = new StringBuilder();
        for (Object piece : pieces.get()) {
            text.append(piece instanceof Secret ? standIn.apply((Secret) piece) : piece);
        }
        return text.toString();
    }

    /** Its secrets, in their order. */
    public List<Secret> secrets() {
        List<Secret> secrets = new ArrayList<>();
        for (Object piece : pieces.get()) {
            if (piece instanceof Secret) {
                secrets.add((Secret) piece);
            }
        }
        return secrets;
    }

    /** Its bound secrets by their names and their hosts, for a request that writes it as bytes. */
    public List<Carried> carried() {
        List<Carried> all = new ArrayList<>();
        for (Secret secret : secrets()) {
            Carried carried = secret.carried();
            if (carried != null) {
                all.add(carried);
            }
        }
        return all;
    }

    /** Where the whole text may be sent, which every bound secret in it allows, or none. */
    public @Nullable Bound bound() {
        Bound bound = null;
        for (Carried carried : carried()) {
            bound = bound == null ? carried.bound() : bound.narrowed(carried.bound());
        }
        return bound;
    }

    /**
     * The whole text as one secret, for one no part of which may be shown, such as an address whose
     * path is a credential too. It is named and bound as {@link #derived} says.
     */
    public Secret whole() {
        return derived(expose());
    }

    /**
     * A secret whose value is made of the whole text, such as an address spelled again: it goes
     * where every bound secret of the text may. It has the name of the one that is bound, so a
     * refusal says which it is, or where none is, of the one there is. Of several it has none.
     */
    public Secret derived(String value) {
        Given.here(value, "value");
        Bound bound = bound();
        List<Secret> naming = secrets();
        if (bound != null) {
            naming.removeIf(secret -> secret.bound() == null);
        }
        Secret made = Secret.of(value);
        String name = naming.size() == 1 ? naming.get(0).name() : null;
        made = name == null ? made : made.withName(name);
        return bound == null ? made : made.boundTo(bound);
    }

    /**
     * The address this text is, as a log shows it: each secret is withheld without its name, and so
     * is every place a URL can carry a credential in, as {@link Withholder#withoutCredentials}
     * says, since an address may be written plain with its key in it. One without its scheme, or a
     * path alone, loses the same places.
     */
    public String withoutCredentials() {
        return Withholder.STANDARD.urlWithoutCredentials(redactedWith(secret -> Secret.REDACTED));
    }

    List<Object> pieces() {
        return pieces.get();
    }

    /** Whether the other is the same text. */
    @Override
    public boolean equals(@Nullable Object other) {
        return other instanceof SecretText
                && Secret.of(expose()).equals(Secret.of(((SecretText) other).expose()));
    }

    /** The same for every text, as a hash of one would tell something of its secrets. */
    @Override
    public int hashCode() {
        return SecretText.class.hashCode();
    }

    /** The text with each secret redacted, and the rest as it is. */
    @Override
    public String toString() {
        return redactedWith(Secret::toString);
    }
}
