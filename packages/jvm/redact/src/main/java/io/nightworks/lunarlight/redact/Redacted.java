package io.nightworks.lunarlight.redact;

import io.nightworks.lunarlight.internal.Answer;
import io.nightworks.lunarlight.internal.Json;
import java.util.Collections;
import java.util.LinkedHashMap;
import java.util.Map;
import org.jspecify.annotations.Nullable;

/** A text or a JSON value without what the rules match, and what each of them took. */
public final class Redacted {
    private final String text;
    private final Map<String, Integer> report;

    Redacted(String text, Map<String, Integer> report) {
        this.text = text;
        this.report = report;
    }

    static Redacted read(@Nullable Object answer) {
        Answer read = Answer.of(answer);
        return new Redacted(read.text("text"), read.read("report", Redacted::report));
    }

    static Map<String, Integer> report(@Nullable Object written) {
        Map<String, Integer> report = new LinkedHashMap<>();
        Json.object(written).forEach((rule, count) -> report.put(rule, Json.count(count)));
        return Collections.unmodifiableMap(report);
    }

    /** The text, or the JSON of the value. */
    public String text() {
        return text;
    }

    /** How many things each rule took out, by the rule's name, such as {@code shape:jwt}. */
    public Map<String, Integer> report() {
        return report;
    }

    /** The text. */
    @Override
    public String toString() {
        return text;
    }
}
