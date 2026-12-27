package io.nightworks.lunarlight.secret;

import io.nightworks.lunarlight.internal.Answer;
import io.nightworks.lunarlight.internal.Given;
import io.nightworks.lunarlight.internal.Json;
import io.nightworks.lunarlight.internal.PhoneEngine;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.Collections;
import java.util.List;
import org.jspecify.annotations.Nullable;

/**
 * The only hosts a secret may be sent to. A key and the URL it is sent to are read from one
 * configuration, so a change of the URL alone would send the key to whoever answers there. The code
 * that reads the secret knows the service it is for, and says so with one of these.
 *
 * <p>A host is matched exactly, without wildcards. One made of no hosts lets the secret go nowhere,
 * since a list that came out empty is a mistake.
 */
public final class Bound {
    private final List<String> hosts;
    private final boolean plain;

    private Bound(List<String> hosts, boolean plain) {
        this.hosts = hosts;
        this.plain = plain;
    }

    /**
     * The hosts {@code hosts}, each a name or an address, reached over {@code https} alone.
     *
     * @throws io.nightworks.lunarlight.LunarlightException of kind {@code not_a_host} where one is
     *     no host on its own, such as a URL, with its {@code place} from 1, the {@code reason} and
     *     the byte it is {@code at}, and nothing of the entry
     */
    public static Bound to(String... hosts) {
        Given.here(hosts, "hosts");
        List<String> given = Arrays.asList(hosts.clone());
        Object read =
                PhoneEngine.run(frame -> frame.call("lunarlight_secret_hosts").json(given).read());
        return new Bound(Json.texts(read), false);
    }

    /** The binding the engine writes, whose hosts are in their form already. */
    static Bound read(Answer read) {
        return new Bound(read.read("hosts", Json::texts), read.flag("plain"));
    }

    /**
     * The same hosts, reached over plain {@code http} too: for a service on a network that is
     * trusted, or one that stands in for it in a test.
     */
    public Bound overPlain() {
        return new Bound(hosts, true);
    }

    /** Every host in the form it is matched in, the names and then the addresses. */
    public List<String> hosts() {
        return hosts;
    }

    /** Whether the secret may go over plain {@code http}. */
    public boolean takesPlain() {
        return plain;
    }

    /** What both this and {@code other} let through: a binding is narrowed and never widened. */
    public Bound narrowed(Bound other) {
        Given.here(other, "other");
        List<String> both = new ArrayList<>(hosts);
        both.retainAll(other.hosts);
        return new Bound(Collections.unmodifiableList(both), plain && other.plain);
    }

    /**
     * Why the secret {@code secret} names may not be sent to {@code host}, or none where it may.
     * The host is judged before the scheme.
     */
    @Nullable Misdirected misdirected(
            @Nullable String secret, @Nullable String host, boolean secure) {
        String read =
                host == null
                        ? null
                        : PhoneEngine.run(
                                frame ->
                                        frame.call("lunarlight_secret_host")
                                                .text(host)
                                                .answeredOrNone());
        if (read == null) {
            return new Misdirected(Misdirected.Kind.HOSTLESS, secret, null);
        }
        if (!hosts.contains(read)) {
            return new Misdirected(Misdirected.Kind.UNLISTED, secret, read);
        }
        return secure || plain ? null : new Misdirected(Misdirected.Kind.PLAIN, secret, read);
    }

    @Override
    public boolean equals(@Nullable Object other) {
        return other instanceof Bound
                && plain == ((Bound) other).plain
                && hosts.equals(((Bound) other).hosts);
    }

    @Override
    public int hashCode() {
        return hosts.hashCode();
    }

    /** The hosts, which are no secret. */
    @Override
    public String toString() {
        return "bound to "
                + (hosts.isEmpty() ? "no host" : String.join(", ", hosts))
                + (plain ? ", over plain http too" : "");
    }
}
