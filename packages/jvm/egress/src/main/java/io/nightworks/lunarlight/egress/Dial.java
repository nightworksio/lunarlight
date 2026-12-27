package io.nightworks.lunarlight.egress;

import io.nightworks.lunarlight.internal.Given;
import io.nightworks.lunarlight.secret.Lent;
import io.nightworks.lunarlight.secret.Secret;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.Collection;
import java.util.Collections;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;

/** A connection that is asked for. Each setter answers a copy. */
public final class Dial {
    private final Map<String, Object> written;
    private final List<Secret> writes;

    private Dial(Map<String, Object> written, List<Secret> writes) {
        this.written = written;
        this.writes = writes;
    }

    /** A connection to {@code host} at {@code port}, in the clear. */
    public static Dial of(String host, int port) {
        Given.here(host, "host");
        Map<String, Object> written = new LinkedHashMap<>();
        written.put("host", host);
        written.put("port", port);
        written.put("tls", false);
        return new Dial(written, Collections.emptyList());
    }

    private Dial with(String name, Object value) {
        Map<String, Object> changed = new LinkedHashMap<>(written);
        changed.put(name, value);
        return new Dial(changed, writes);
    }

    /** The same over TLS. */
    public Dial tls() {
        return with("tls", true);
    }

    /**
     * With the secrets that are written over it once it is open, such as a password, each held to
     * the hosts it is bound to. A connection that opens in the clear writes them once it is
     * secured, unless {@link #cleartext} says it does before: one that does and does not say so is
     * not caught.
     */
    public Dial writes(Secret... secrets) {
        Given.here(secrets, "secrets");
        List<Secret> more = new ArrayList<>(writes);
        more.addAll(Arrays.asList(secrets));
        return new Dial(written, more);
    }

    /** The same, whose secrets are written before it is secured. */
    public Dial cleartext() {
        return with("cleartext", true);
    }

    /** The same held to {@code addresses}, as one that was judged before is. */
    public Dial held(Collection<String> addresses) {
        Given.here(addresses, "addresses");
        return with("held", new ArrayList<>(addresses));
    }

    Map<String, Object> written() {
        return written;
    }

    /** The secrets it writes, lent for a call. */
    Lent lent() {
        Lent lent = new Lent();
        for (Secret secret : writes) {
            lent.place(secret);
        }
        return lent;
    }

    /** Its host and its port. */
    @Override
    public String toString() {
        return written.get("host") + ":" + written.get("port");
    }
}
