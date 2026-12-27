package io.nightworks.lunarlight.problem;

import io.nightworks.lunarlight.internal.Given;
import io.nightworks.lunarlight.internal.Word;
import java.util.LinkedHashMap;
import java.util.Map;

/** One step of the work a problem ended part-way. It is shown by what it came to alone. */
public final class Step {
    /** What a step came to. */
    public enum Came {
        /** It was done. */
        DONE,
        /** There was nothing to do. */
        SKIPPED,
        /** It failed. */
        FAILED,
        /** One before it kept it from being begun. */
        NOT_REACHED
    }

    private final Map<String, Object> written;

    private Step(Map<String, Object> written) {
        this.written = written;
    }

    /** The step {@code name}, which came to {@code came}. */
    public static Step of(String name, Came came) {
        Given.here(name, "name");
        Given.here(came, "came");
        Map<String, Object> written = new LinkedHashMap<>();
        written.put("name", name);
        written.put("came", Word.of(came));
        return new Step(written);
    }

    private Step with(String name, Object value) {
        Map<String, Object> changed = new LinkedHashMap<>(written);
        changed.put(name, value);
        return new Step(changed);
    }

    /** The same, for the reason {@code word}, one of the application's own. */
    public Step because(String word) {
        Given.here(word, "word");
        return with("because", word);
    }

    /** The same, which going back does not undo. */
    public Step lasting() {
        return with("lasting", true);
    }

    Map<String, Object> written() {
        return written;
    }

    @Override
    public String toString() {
        return "Step(" + written.get("came") + ")";
    }
}
