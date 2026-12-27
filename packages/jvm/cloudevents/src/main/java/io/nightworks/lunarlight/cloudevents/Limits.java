package io.nightworks.lunarlight.cloudevents;

import java.util.Collections;
import java.util.LinkedHashMap;
import java.util.Map;

/**
 * How much of what somebody else sent is read: 1 MiB, 128 levels of JSON, 64 extensions of one
 * event and 1000 events, unless a limit of one's own is set. Each setter answers a copy.
 */
public final class Limits {
    /** The engine's own. */
    public static final Limits DEFAULT = new Limits(Collections.emptyMap());

    private final Map<String, Integer> written;

    private Limits(Map<String, Integer> written) {
        this.written = written;
    }

    private Limits with(String name, int most) {
        Map<String, Integer> changed = new LinkedHashMap<>(written);
        changed.put(name, most);
        return new Limits(changed);
    }

    /** With the most bytes of a document, or of a message with its attributes. */
    public Limits bytes(int most) {
        return with("bytes", most);
    }

    /** With how deep its JSON may nest. */
    public Limits depth(int most) {
        return with("depth", most);
    }

    /** With the most extensions of one event. */
    public Limits extensions(int most) {
        return with("extensions", most);
    }

    /** With the most events of a batch. */
    public Limits events(int most) {
        return with("events", most);
    }

    Map<String, Integer> written() {
        return written;
    }
}
