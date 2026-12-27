package io.nightworks.lunarlight.egress;

import io.nightworks.lunarlight.internal.Given;
import io.nightworks.lunarlight.internal.Word;
import java.util.ArrayList;
import java.util.Collection;
import java.util.Collections;
import java.util.LinkedHashMap;
import java.util.Map;

/** Where a connection may be made. Each setter answers a copy. */
public final class Policy {
    private static final String HOSTS = "hosts";

    /**
     * The one for a place anybody else may choose: no connection leads to an internal address, and
     * a special-use name is refused unasked.
     */
    public static final Policy STANDARD = new Policy(Collections.emptyMap());

    private final Map<String, Object> written;

    private Policy(Map<String, Object> written) {
        this.written = written;
    }

    private Policy with(String name, Object value) {
        Map<String, Object> changed = new LinkedHashMap<>(written);
        changed.put(name, value);
        return new Policy(changed);
    }

    /** With where a connection may lead. */
    public Policy outward(Outward outward) {
        Given.here(outward, "outward");
        return with("outward", Word.of(outward));
    }

    /** With the only hosts a connection may lead to. */
    public Policy hosts(Collection<String> hosts) {
        Given.here(hosts, HOSTS);
        return with(HOSTS, new ArrayList<>(hosts));
    }

    /** With what becomes of a special-use name, such as {@code printer.local}. */
    public Policy specialUse(SpecialUse specialUse) {
        Given.here(specialUse, "specialUse");
        return with("special_use", Word.of(specialUse));
    }

    /**
     * With the hosts of one label, such as {@code db}, a connection may lead to wherever they are.
     * Each other one is refused unasked.
     */
    public Policy oneLabel(Collection<String> hosts) {
        Given.here(hosts, HOSTS);
        return with("one_label", new ArrayList<>(hosts));
    }

    /** With this host's own addresses, which no connection leads back to. */
    public Policy own(Collection<String> addresses) {
        Given.here(addresses, "addresses");
        return with("own", new ArrayList<>(addresses));
    }

    Map<String, Object> written() {
        return written;
    }

    /** Where a connection may lead. */
    public enum Outward {
        /** To no internal address, whatever name stands for it. */
        ONLY,
        /**
         * To no host written as an internal address. A name is not looked up, for a host that does
         * so itself, so one that leads inward is not caught.
         */
        NAMES_UNCHECKED,
        /**
         * Anywhere, for a stack that calls its own services. A place anybody else may choose must
         * not be judged by it.
         */
        INTERNAL_ALLOWED
    }

    /** What becomes of a special-use name. */
    public enum SpecialUse {
        /** It is refused before anyone is asked what it stands for. */
        REFUSED,
        /** It is looked up as any other name is, and judged by what it stands for. */
        LOOKED_UP
    }
}
