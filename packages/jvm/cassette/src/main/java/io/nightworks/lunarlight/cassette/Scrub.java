package io.nightworks.lunarlight.cassette;

import io.nightworks.lunarlight.internal.Given;
import io.nightworks.lunarlight.redact.Keys;
import io.nightworks.lunarlight.redact.Shape;
import io.nightworks.lunarlight.secret.Lent;
import io.nightworks.lunarlight.secret.Secret;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.Collection;
import java.util.Collections;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;

/** What is taken out of a recording before it is handed over. Each setter answers a copy. */
public final class Scrub {
    /** What ships. */
    public static final Scrub STANDARD =
            new Scrub(
                    Collections.emptyMap(),
                    Collections.emptyMap(),
                    Collections.emptyList(),
                    Collections.emptyList());

    private final Map<String, Object> rules;
    private final Map<String, Object> besides;
    private final List<Secret> knowing;
    private final List<Replaced> replacing;

    private Scrub(
            Map<String, Object> rules,
            Map<String, Object> besides,
            List<Secret> knowing,
            List<Replaced> replacing) {
        this.rules = rules;
        this.besides = besides;
        this.knowing = knowing;
        this.replacing = replacing;
    }

    private static final class Replaced {
        private final Secret secret;
        private final String with;

        private Replaced(Secret secret, String with) {
            this.secret = secret;
            this.with = with;
        }
    }

    private Scrub rule(String name, Object value) {
        Map<String, Object> more = new LinkedHashMap<>(rules);
        more.put(name, value);
        return new Scrub(more, besides, knowing, replacing);
    }

    private Scrub with(String name, Object value) {
        Map<String, Object> more = new LinkedHashMap<>(besides);
        more.put(name, value);
        return new Scrub(rules, more, knowing, replacing);
    }

    /** With the keys whose values are credentials, in the place of those that ship. */
    public Scrub keys(Keys keys) {
        Given.here(keys, "keys");
        return rule("keys", keys.written());
    }

    /** With the shapes of a credential, in the place of {@link Shape#standard}. */
    public Scrub shapes(Collection<Shape> shapes) {
        Given.here(shapes, "shapes");
        List<Object> written = new ArrayList<>();
        for (Shape shape : shapes) {
            written.add(shape.written());
        }
        return rule("shapes", written);
    }

    /** With secrets that are taken out wherever they stand, however they are spelled. */
    public Scrub knowing(Secret... secrets) {
        Given.here(secrets, "secrets");
        List<Secret> more = new ArrayList<>(knowing);
        more.addAll(Arrays.asList(secrets));
        return new Scrub(rules, besides, more, replacing);
    }

    /** With {@code secret}, such as the number of an account, written as {@code with}. */
    public Scrub replacing(Secret secret, String with) {
        Given.here(secret, "secret");
        Given.here(with, "with");
        List<Replaced> more = new ArrayList<>(replacing);
        more.add(new Replaced(secret, with));
        return new Scrub(rules, besides, knowing, more);
    }

    /** With each id of {@code fewest} to {@code most} digits numbered again, from {@code first}. */
    public Scrub renumbering(int fewest, int most, long first) {
        Map<String, Object> renumbering = new LinkedHashMap<>();
        renumbering.put("digits", Arrays.asList(fewest, most));
        renumbering.put("first", first);
        return with("renumbering", renumbering);
    }

    /** With headers of a response that are kept beside those that ship. */
    public Scrub keeping(String... headers) {
        Given.here(headers, "headers");
        return with("keeping", new ArrayList<>(Arrays.asList(headers)));
    }

    /**
     * With headers whose values are kept as they are, though their names say they carry a
     * credential: a webhook's signature a replay checks.
     */
    public Scrub showing(String... headers) {
        Given.here(headers, "headers");
        return with("showing", new ArrayList<>(Arrays.asList(headers)));
    }

    /** With the longest body that is kept, in bytes. */
    public Scrub longestBody(int bytes) {
        return with("at_most", bytes);
    }

    Map<String, Object> written(Lent lent) {
        List<Object> known = new ArrayList<>();
        for (Secret secret : knowing) {
            known.add(lent.place(secret));
        }
        List<Object> replaced = new ArrayList<>();
        for (Replaced each : replacing) {
            replaced.add(Arrays.asList(lent.place(each.secret), each.with));
        }
        Map<String, Object> written = new LinkedHashMap<>(besides);
        written.put("rules", rules);
        written.put("knowing", known);
        written.put("replacing", replaced);
        return written;
    }
}
