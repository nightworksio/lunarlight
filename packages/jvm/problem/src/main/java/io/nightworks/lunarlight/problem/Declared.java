package io.nightworks.lunarlight.problem;

import io.nightworks.lunarlight.internal.FullEngine;
import io.nightworks.lunarlight.internal.Given;
import io.nightworks.lunarlight.internal.Word;
import java.util.LinkedHashMap;
import java.util.Map;

/**
 * A code as a registry declares it: the HTTP status it answers with, its title and the text that
 * says what to do. Each setter answers a copy.
 */
public final class Declared {
    private final Map<String, Object> written;

    private Declared(Map<String, Object> written) {
        this.written = written;
    }

    /** The code {@code code}, an error whose process exits with 1. */
    public static Declared of(String code, int status, String title, String docs) {
        Given.here(code, "code");
        Given.here(title, "title");
        Given.here(docs, "docs");
        Map<String, Object> written = new LinkedHashMap<>();
        written.put("code", code);
        written.put("status", status);
        written.put("title", title);
        written.put("docs", docs);
        return new Declared(written);
    }

    private Declared with(String name, Object value) {
        Map<String, Object> changed = new LinkedHashMap<>(written);
        changed.put(name, value);
        return new Declared(changed);
    }

    /** With the URL of the index it is in, which a document needs. */
    public Declared index(String index) {
        Given.here(index, "index");
        return with("index", index);
    }

    /** With how bad it is. */
    public Declared severity(Severity severity) {
        Given.here(severity, "severity");
        return with("severity", Word.of(severity));
    }

    /** With what a process that ends on it exits with. */
    public Declared exit(int exit) {
        return with("exit", exit);
    }

    /** With what the code means, whatever happened. */
    public Declared means(String means) {
        Given.here(means, "means");
        return with("means", means);
    }

    /**
     * Whether what is declared explains the code, and its exit is a failure's.
     *
     * @throws io.nightworks.lunarlight.LunarlightException of kind {@code request} where it names
     *     an index
     */
    public boolean explained() {
        return FullEngine.run(
                frame -> frame.call("lunarlight_problem_explained").json(written).holds());
    }

    Map<String, Object> written() {
        return written;
    }

    /** Its code. */
    @Override
    public String toString() {
        return String.valueOf(written.get("code"));
    }
}
