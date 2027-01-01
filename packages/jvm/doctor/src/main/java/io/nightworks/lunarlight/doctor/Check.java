package io.nightworks.lunarlight.doctor;

import io.nightworks.lunarlight.internal.Given;
import io.nightworks.lunarlight.internal.Word;
import io.nightworks.lunarlight.secret.Lent;
import io.nightworks.lunarlight.secret.SecretText;
import java.util.ArrayList;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;
import org.jspecify.annotations.Nullable;

/** A check, and what it found. Each setter answers a copy. */
public final class Check {
    private static final String STATUS = "status";

    private final Map<String, Object> written;
    private final List<Evidence> evidence;

    private Check(Map<String, Object> written, List<Evidence> evidence) {
        this.written = written;
        this.evidence = evidence;
    }

    /** The check {@code id} that came out as {@code status}, having found {@code what}. */
    public static Check of(String id, String title, Status status, String what) {
        Given.here(id, "id");
        Given.here(title, "title");
        Given.here(status, STATUS);
        Given.here(what, "what");
        Map<String, Object> written = new LinkedHashMap<>();
        written.put("id", id);
        written.put("title", title);
        written.put(STATUS, Word.of(status));
        written.put("what", what);
        return new Check(written, new ArrayList<>());
    }

    private Check with(String name, Object value) {
        Map<String, Object> changed = new LinkedHashMap<>(written);
        changed.put(name, value);
        return new Check(changed, evidence);
    }

    /** With what it means. */
    public Check means(String means) {
        Given.here(means, "means");
        return with("means", means);
    }

    /** With what to do about it. */
    public Check todo(String todo) {
        Given.here(todo, "todo");
        return with("todo", todo);
    }

    /**
     * With the messages its sentences are said by: the JSON text of an object with an {@code id}
     * and its {@code arguments} under {@code title}, {@code what}, {@code means} or {@code todo}.
     * The JSON of a report writes them, for a reader that has their catalog.
     */
    public Check said(String said) {
        Given.here(said, "said");
        return with("said", said);
    }

    /**
     * With where it points: a file, its line and its column, each counted from one. A line of 0 is
     * the file as a whole, and a column of 0 the whole line.
     */
    public Check at(String file, long line, long column) {
        Given.here(file, "file");
        Map<String, Object> location = new LinkedHashMap<>();
        location.put("file", file);
        location.put("line", line);
        location.put("column", column);
        return with("location", location);
    }

    /** With something it saw, whose value is redacted where it carries a secret, or none. */
    public Check evidence(String name, @Nullable SecretText value) {
        Given.here(name, "name");
        List<Evidence> more = new ArrayList<>(evidence);
        more.add(new Evidence(name, value));
        return new Check(written, more);
    }

    Map<String, Object> written(Lent lent) {
        List<Object> seen = new ArrayList<>();
        for (Evidence one : evidence) {
            Map<String, @Nullable Object> each = new LinkedHashMap<>();
            each.put("name", one.name);
            each.put("value", one.value == null ? null : lent.pieces(one.value));
            seen.add(each);
        }
        Map<String, Object> whole = new LinkedHashMap<>(written);
        whole.put("evidence", seen);
        return whole;
    }

    /** Its id and how it came out. */
    @Override
    public String toString() {
        return written.get("id") + ": " + written.get(STATUS);
    }

    private static final class Evidence {
        private final String name;
        private final @Nullable SecretText value;

        private Evidence(String name, @Nullable SecretText value) {
            this.name = name;
            this.value = value;
        }
    }
}
