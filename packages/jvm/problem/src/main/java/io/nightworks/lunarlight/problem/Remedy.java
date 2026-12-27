package io.nightworks.lunarlight.problem;

import io.nightworks.lunarlight.internal.Given;
import java.util.LinkedHashMap;
import java.util.Map;

/**
 * One thing to do about a problem. It is shown without its texts, as they may say more than a log
 * is to hold.
 */
public final class Remedy {
    private final Map<String, Object> written;

    private Remedy(Map<String, Object> written) {
        this.written = written;
    }

    /** The remedy of doing {@code action}. */
    public static Remedy of(String action) {
        Given.here(action, "action");
        Map<String, Object> written = new LinkedHashMap<>();
        written.put("action", action);
        return new Remedy(written);
    }

    /**
     * The same, done at {@code place}: a command, a page or a setting for the reader to see. The
     * document withholds any credential in it.
     */
    public Remedy at(String place) {
        Given.here(place, "place");
        Map<String, Object> changed = new LinkedHashMap<>(written);
        changed.put("place", place);
        return new Remedy(changed);
    }

    Map<String, Object> written() {
        return written;
    }

    @Override
    public String toString() {
        return "Remedy";
    }
}
