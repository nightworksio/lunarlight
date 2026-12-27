package io.nightworks.lunarlight.cassette;

import io.nightworks.lunarlight.internal.Given;
import io.nightworks.lunarlight.secret.Lent;
import java.util.LinkedHashMap;
import java.util.Map;

/** What a {@link Recorder} records. Each setter answers a copy. */
public final class Recording {
    /** What ships. */
    public static final Recording STANDARD = new Recording(Scrub.STANDARD, false, false);

    private final Scrub scrub;
    private final boolean timing;
    private final boolean naming;

    private Recording(Scrub scrub, boolean timing, boolean naming) {
        this.scrub = scrub;
        this.timing = timing;
        this.naming = naming;
    }

    /** With what is taken out of it before it is handed over. */
    public Recording scrub(Scrub scrub) {
        Given.here(scrub, "scrub");
        return new Recording(scrub, timing, naming);
    }

    /** With how long each answer took, which is another time in every recording. */
    public Recording timing() {
        return new Recording(scrub, true, naming);
    }

    /** With the name of each secret in its place, so a replay tells one token from another. */
    public Recording naming() {
        return new Recording(scrub, timing, true);
    }

    Map<String, Object> written(Lent lent) {
        Map<String, Object> written = new LinkedHashMap<>();
        written.put("scrub", scrub.written(lent));
        written.put("timing", timing);
        written.put("naming", naming);
        return written;
    }
}
