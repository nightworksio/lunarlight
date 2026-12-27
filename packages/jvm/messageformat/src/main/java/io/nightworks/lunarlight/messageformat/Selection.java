package io.nightworks.lunarlight.messageformat;

import io.nightworks.lunarlight.internal.Given;
import java.util.ArrayList;
import java.util.Collection;
import java.util.Collections;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;

/** Which of the variants' keys match a value. */
public final class Selection {
    private final List<String> matches;
    private final List<String> bad;

    private Selection(List<String> matches, List<String> bad) {
        this.matches = matches;
        this.bad = bad;
    }

    /** The keys that match, the best first. */
    public static Selection of(Collection<String> matches) {
        Given.here(matches, "matches");
        return new Selection(new ArrayList<>(matches), Collections.emptyList());
    }

    /** With the keys that are none it matches, each a problem at every variant that has it. */
    public Selection bad(Collection<String> keys) {
        Given.here(keys, "keys");
        return new Selection(matches, new ArrayList<>(keys));
    }

    Object written() {
        Map<String, Object> written = new LinkedHashMap<>();
        written.put("matches", matches);
        written.put("bad", bad);
        return written;
    }
}
