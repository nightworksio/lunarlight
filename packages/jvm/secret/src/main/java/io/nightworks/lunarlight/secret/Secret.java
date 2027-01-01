package io.nightworks.lunarlight.secret;

import io.nightworks.lunarlight.internal.Given;
import io.nightworks.lunarlight.internal.Unshown;
import java.nio.charset.StandardCharsets;
import java.security.MessageDigest;
import java.security.NoSuchAlgorithmException;
import java.time.Instant;
import java.util.Arrays;
import java.util.Comparator;
import java.util.List;
import java.util.Objects;
import java.util.function.Function;
import org.jspecify.annotations.Nullable;

/**
 * A credential. Whatever prints one, a log, a string template, a debugger's {@code toString} or an
 * exception's message, shows {@code [REDACTED]}, with its name where it has one. The value leaves
 * through {@link #expose()} alone.
 *
 * <p>It is not {@code Serializable}, so nothing writes one to a disk or a session as Java does. In
 * Kotlin it is a plain class and not a data class, so no generated {@code component1} reads it.
 */
public final class Secret {
    private static final String VALUE_NAME = "value";

    /** What is shown in place of the value of a secret without a name, in every language. */
    public static final String REDACTED = "[REDACTED]";

    /**
     * The value of a stand-in: plain enough for every rule a credential is held to, and plainly
     * none.
     */
    public static final String STAND_IN = "stand-in";

    /** Where no secret is being taken out. */
    private static final int NONE = -1;

    private final Unshown<byte[]> value;
    private final @Nullable String name;
    private final @Nullable Instant expires;
    private final @Nullable Bound bound;

    private Secret(
            Unshown<byte[]> value,
            @Nullable String name,
            @Nullable Instant expires,
            @Nullable Bound bound) {
        this.value = value;
        this.name = name;
        this.expires = expires;
        this.bound = bound;
    }

    /** The secret whose value is the text {@code value}. */
    public static Secret of(String value) {
        Given.here(value, VALUE_NAME);
        return new Secret(
                new Unshown<>(value.getBytes(StandardCharsets.UTF_8)), null, null, null);
    }

    /** The secret whose value is {@code value}, which is copied and is the caller's to wipe. */
    public static Secret of(byte[] value) {
        Given.here(value, VALUE_NAME);
        return holding(value.clone());
    }

    /** The secret that holds {@code value} itself, of which its caller keeps nothing. */
    static Secret holding(byte[] value) {
        return new Secret(new Unshown<>(value), null, null, null);
    }

    /**
     * The secret {@code name}, whose value is the text {@code value}: what a configuration calls it,
     * which is shown wherever its value would be.
     */
    public static Secret named(String name, String value) {
        Given.here(name, "name");
        return of(value).withName(name);
    }

    /** The same, of {@code value}, which is copied and is the caller's to wipe. */
    public static Secret named(String name, byte[] value) {
        Given.here(name, "name");
        return of(value).withName(name);
    }

    /**
     * A stand-in for the secret {@code name}, for what writes a request it never sends, such as a
     * preview: a header written from it is written as one from the secret itself would be.
     */
    public static Secret standIn(String name) {
        Given.here(name, "name");
        return named(name, STAND_IN);
    }

    /** How a secret named {@code name} is shown. */
    public static String redaction(String name) {
        Given.here(name, "name");
        return "[REDACTED:" + name + "]";
    }

    /**
     * The same secret, named {@code name}: what a configuration calls it, which is shown wherever
     * its value would be, so it is no part of the secret.
     */
    public Secret withName(String name) {
        Given.here(name, "name");
        return new Secret(value, Objects.requireNonNull(name), expires, bound);
    }

    /** The same secret, good until {@code at} and not from then on, as a token for an hour is. */
    public Secret withExpires(Instant at) {
        Given.here(at, "at");
        return new Secret(value, name, Objects.requireNonNull(at), bound);
    }

    /**
     * The same secret, sent only where {@code bound} lets it go, and where what it was bound to
     * before does too: nothing widens a binding or takes it off.
     */
    public Secret boundTo(Bound bound) {
        Given.here(bound, "bound");
        Bound narrowed = this.bound == null ? bound : this.bound.narrowed(bound);
        return new Secret(value, name, expires, Objects.requireNonNull(narrowed));
    }

    /**
     * The same secret, sent only to {@code hosts} over {@code https}.
     *
     * @throws io.nightworks.lunarlight.LunarlightException as {@link Bound#to} refuses a host
     */
    public Secret onlyTo(String... hosts) {
        Given.here(hosts, "hosts");
        return boundTo(Bound.to(hosts));
    }

    /**
     * A secret whose value is made of this one's, such as a signature: it has this one's name and
     * may go where this one may. When it expires is its own maker's to say.
     */
    public Secret derived(byte[] value) {
        Given.here(value, VALUE_NAME);
        return new Secret(new Unshown<>(value.clone()), name, null, bound);
    }

    /** The same of the text {@code value}. */
    public Secret derived(String value) {
        Given.here(value, VALUE_NAME);
        return derived(value.getBytes(StandardCharsets.UTF_8));
    }

    /** What a configuration calls it, or none. */
    public @Nullable String name() {
        return name;
    }

    /** When it stops being good, or none where it was issued for no time. */
    public @Nullable Instant expires() {
        return expires;
    }

    /** Whether it is no longer good at {@code now}: from the instant it expires, that included. */
    public boolean expiredAt(Instant now) {
        Given.here(now, "now");
        return expires != null && !now.isBefore(expires);
    }

    /** The hosts it may be sent to, or none where it may be sent anywhere. */
    public @Nullable Bound bound() {
        return bound;
    }

    /** Its name and its hosts without its value, or none where it is bound to none. */
    public @Nullable Carried carried() {
        return bound == null ? null : new Carried(name, bound);
    }

    /**
     * Why it may not be sent to {@code host}, the host of a request's URL as it is written, or none
     * where it may.
     *
     * @param host none for a URL without one, where a bound secret is not sent
     * @param secure whether the request goes over {@code https}
     */
    public @Nullable Misdirected misdirected(@Nullable String host, boolean secure) {
        return bound == null ? null : bound.misdirected(name, host, secure);
    }

    /** The value, a copy that is the caller's to wipe. */
    public byte[] expose() {
        return value.get().clone();
    }

    /** The value as text. */
    public String exposeText() {
        return new String(value.get(), StandardCharsets.UTF_8);
    }

    /**
     * Whether {@code presented} is the value. The SHA-256 of each is compared, so the time taken
     * tells neither where they differ nor how long the value is.
     */
    public boolean matches(byte[] presented) {
        Given.here(presented, "presented");
        return MessageDigest.isEqual(hashed(value.get()), hashed(presented));
    }

    private int length() {
        return value.get().length;
    }

    private static byte[] hashed(byte[] value) {
        return digest("SHA-256").digest(value);
    }

    /**
     * What hashes as {@code algorithm} says. Every Java and every Android has the one that is asked
     * for, and where a runtime had none, nothing would be compared.
     */
    static MessageDigest digest(String algorithm) {
        try {
            return MessageDigest.getInstance(algorithm);
        } catch (NoSuchAlgorithmException missing) {
            throw new IllegalStateException(missing);
        }
    }

    /** {@code text} without the value of each of {@code secrets}, as {@link #without} takes it. */
    public static String without(String text, List<Secret> secrets) {
        return without(text, secrets, secret -> REDACTED);
    }

    /**
     * {@code text} with what {@code standIn} answers for a secret in place of its value, wherever
     * that stands. A secret whose value is empty is passed over.
     *
     * <p>Where values overlap in the text, two secrets or one secret twice, the run they cover
     * together is taken out whole as one stand-in, so no end of either is left in clear. It is the
     * stand-in of the longest of them, counted in bytes of UTF-8, and of two as long the one handed
     * over first. Values that only touch are each taken out on their own. The text is read once, a
     * code point at a time, and a stand-in is never read again.
     */
    public static String without(
            String text, List<Secret> secrets, Function<Secret, String> standIn) {
        Given.here(text, "text");
        Given.here(secrets, "secrets");
        Given.here(standIn, "standIn");
        Secret[] held =
                secrets.stream().filter(secret -> secret.length() > 0).toArray(Secret[]::new);
        Arrays.sort(held, Comparator.comparingInt(Secret::length).reversed());
        String[] values = new String[held.length];
        for (int place = 0; place < held.length; place++) {
            values[place] = held[place].exposeText();
        }
        StringBuilder said = new StringBuilder(text.length());
        // The run being taken out: the place it ends before, or NONE, and the place in held of the
        // secret it is written as.
        int end = NONE;
        int rank = 0;
        for (int at = 0; at < text.length(); ) {
            if (end != NONE && at >= end) {
                said.append(standIn.apply(held[rank]));
                end = NONE;
            }
            int next = text.offsetByCodePoints(at, 1);
            // Sorted longest first, the first value that starts here reaches furthest and is the
            // one to name.
            int found = firstAt(values, text, at);
            if (found < 0) {
                if (end == NONE) {
                    said.append(text, at, next);
                }
            } else if (end == NONE) {
                end = at + values[found].length();
                rank = found;
            } else {
                end = Math.max(end, at + values[found].length());
                rank = Math.min(rank, found);
            }
            at = next;
        }
        if (end != NONE) {
            said.append(standIn.apply(held[rank]));
        }
        return said.toString();
    }

    /** The place of the first of {@code values} that starts at {@code at} in the text, or -1. */
    private static int firstAt(String[] values, String text, int at) {
        for (int place = 0; place < values.length; place++) {
            if (text.startsWith(values[place], at)) {
                return place;
            }
        }
        return -1;
    }

    /**
     * Whether {@code other} has the same name, expiry, hosts and value, the value compared as
     * {@link #matches} does: the name every language has for {@link #equals}.
     */
    public boolean sameAs(Secret other) {
        Given.here(other, "other");
        // Both are compared before either is asked, so how long it takes says nothing of the value.
        boolean sameValue = matches(other.value.get());
        boolean sameRest =
                Objects.equals(name, other.name)
                        && Objects.equals(expires, other.expires)
                        && Objects.equals(bound, other.bound);
        return sameValue && sameRest;
    }

    /** Whether the other is a secret {@link #sameAs} this one. */
    @Override
    public boolean equals(@Nullable Object other) {
        return other instanceof Secret && sameAs((Secret) other);
    }

    /** The same for every secret, as a hash of the value would tell something of it. */
    @Override
    public int hashCode() {
        return 0;
    }

    /** {@code [REDACTED]}, or {@code [REDACTED:NAME]}. */
    @Override
    public String toString() {
        return name == null ? REDACTED : redaction(name);
    }

    /** Runs {@code use} over a copy of the value, and wipes the copy. */
    <T extends @Nullable Object> T lent(Function<byte[], T> use) {
        byte[] copy = expose();
        try {
            return use.apply(copy);
        } finally {
            Arrays.fill(copy, (byte) 0);
        }
    }
}
