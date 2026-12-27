package io.nightworks.lunarlight.secret;

import io.nightworks.lunarlight.internal.Given;
import org.jspecify.annotations.Nullable;

/**
 * An address that carries a login in front of its host, such as {@code postgres://app:…@db/app}. It
 * is printed with its login withheld, and the login leaves through {@link #exposeLogin()} alone.
 */
public final class Login {
    private static final String AFTER_SCHEME = "://";

    private static final int NONE = Logins.NONE;

    private final String scheme;
    private final Secret credentials;
    private final String rest;

    private Login(String scheme, Secret credentials, String rest) {
        this.scheme = scheme;
        this.credentials = credentials;
        this.rest = rest;
    }

    /**
     * The login {@code address} carries, or none. It is read out of the authority alone, so an
     * {@code @} in a path or a query is not mistaken for one, and at the last {@code @} in it,
     * which is the one every client splits on.
     */
    public static @Nullable Login in(String address) {
        Given.here(address, "address");
        int at = address.indexOf(AFTER_SCHEME);
        if (at < 0) {
            return null;
        }
        String rest = address.substring(at + AFTER_SCHEME.length());
        int end = new Logins(rest).ends(0);
        return end < 0
                ? null
                : new Login(
                        address.substring(0, at),
                        Secret.of(rest.substring(0, end)),
                        rest.substring(end));
    }

    /**
     * Where the login ends in {@code rest}, what follows an address's {@code ://}, or below zero:
     * as it is written first, since a {@code /} that is percent-encoded is a part of a login, and
     * then as it is read, where its {@code @} is percent-encoded.
     */
    private static int written(String rest) {
        Logins written = new Logins(rest);
        int plain = written.ends(0);
        int read = plain < 0 ? new Logins(Escaped.read(rest)).ends(0) : NONE;
        if (read < 0) {
            return plain;
        }
        int at = Escaped.writtenAt(rest, read, 0);
        return isGiven(rest.substring(0, written.path(at)), at) ? NONE : at;
    }

    /**
     * Whether {@code at} is within the parameters of the last segment of {@code address}, which are
     * withheld as such: a percent-encoded {@code @} there closes no login.
     */
    static boolean isGiven(String address, int at) {
        int starts = address.lastIndexOf('/', at - 1) + 1;
        return at >= starts + Segment.given(address.substring(starts));
    }

    /**
     * Where the login of a URL written without its scheme ends, or below zero. A text that opens
     * with a {@code /} is a path, whose {@code @} is its own, and so is an {@code @} past the first
     * one. A version after it makes a package of what stands in front, {@code name@1.2.3}, unless
     * that holds a {@code :}.
     */
    static int withoutScheme(String url) {
        int at = written(url);
        if (at < 0) {
            // A scheme with a slash too few, as in https:/<login>@host.
            int cut = cutScheme(url);
            int closes = cut < 0 ? NONE : written(url.substring(cut));
            at = closes < 0 ? NONE : cut + closes;
        }
        if (at <= 0) {
            return NONE;
        }
        String login = Escaped.read(url.substring(0, at));
        String rest = Escaped.read(url.substring(at));
        if (!rest.startsWith("@") || login.startsWith("/")) {
            return NONE;
        }
        String host = rest.substring(1);
        host = host.substring(0, Characters.indexOr(host, Logins::opensPath));
        return login.contains(":") || !isVersion(host) ? at : NONE;
    }

    /** Whether {@code text} is written as a scheme is. */
    static boolean isScheme(String text) {
        return !text.isEmpty()
                && Characters.isAsciiAlphanumeric(text.charAt(0))
                && !Characters.isAsciiDigit(text.charAt(0))
                && text.chars()
                        .allMatch(
                                one ->
                                        Characters.isAsciiAlphanumeric(one)
                                                || one == '+'
                                                || one == '-'
                                                || one == '.');
    }

    /** Where the scheme {@code url} opens with ends, with the slashes after it, or below zero. */
    private static int cutScheme(String url) {
        int colon = url.indexOf(':');
        if (colon < 0 || !isScheme(url.substring(0, colon))) {
            return NONE;
        }
        int at = colon + 1;
        while (at < url.length() && (url.charAt(at) == '/' || url.charAt(at) == '\\')) {
            at++;
        }
        return at > colon + 1 ? at : NONE;
    }

    /** Whether {@code host} is a version, {@code 1.2.3-rc.1}, and no address of a machine. */
    private static boolean isVersion(String host) {
        boolean named = host.startsWith("v");
        String[] labels = (named ? host.substring(1) : host).split("\\.", -1);
        boolean address = !named && labels.length == 4;
        for (int place = 0; place < labels.length; place++) {
            String label = labels[place];
            boolean number = !label.isEmpty() && label.chars().allMatch(Characters::isAsciiDigit);
            boolean part =
                    !label.isEmpty()
                            && label.chars()
                                    .allMatch(
                                            one ->
                                                    Characters.isAsciiAlphanumeric(one)
                                                            || one == '+'
                                                            || one == '-');
            if (place == 0 ? !number : !part) {
                return false;
            }
            address &= number;
        }
        return !address;
    }

    /** What stands before {@code ://}. */
    public String scheme() {
        return scheme;
    }

    /** The login, up to the {@code @} that closes it. */
    public String exposeLogin() {
        return credentials.exposeText();
    }

    /** The rest of the address, from that {@code @} on. */
    public String rest() {
        return rest;
    }

    /** The address with its login withheld, and what else of it a URL carries a credential in. */
    @Override
    public String toString() {
        return Withholder.STANDARD.withoutCredentials(
                scheme + AFTER_SCHEME + Secret.REDACTED + rest);
    }
}
